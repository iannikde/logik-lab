import { screenCells } from "./screens";
import type { RunnerCommand, RunnerFrame, RunnerStopped } from "./runner";
import type { Device, Layout, Num } from "./types";

type StartCommand = Extract<RunnerCommand, { type: "start" }>;
type ModuleExports = { memory: WebAssembly.Memory; run(ticks: number): void; peek(): void };

/** So lange rechnet ein Schub höchstens, damit Tasten und Bild flüssig bleiben. */
const BATCH_MS = 8;

/** Die übersetzte Schaltung mit ihren Geräten. Enthält keine Zeitsteuerung, damit sie sich prüfen lässt. */
export class Machine {
  private readonly view: DataView;
  private readonly keys: number[] = [];
  private batch = 1000;
  ticks: number;

  private constructor(
    private readonly code: ModuleExports,
    private readonly layout: Layout,
    private readonly devices: Device[],
    ticks: number,
  ) {
    this.view = new DataView(code.memory.buffer);
    this.ticks = ticks;
  }

  static async start(command: StartCommand): Promise<Machine> {
    const { instance } = await WebAssembly.instantiate(command.module as Uint8Array<ArrayBuffer>, {});
    const machine = new Machine(instance.exports as unknown as ModuleExports, command.layout, command.devices, command.ticks);
    machine.restore(command.image);
    return machine;
  }

  /** Übernimmt nur Register, Speicher und Eingänge, der Rest entsteht beim Rechnen. */
  private restore(image: Uint8Array) {
    const memory = new Uint8Array(this.code.memory.buffer);
    const copy = (offset: number, size: number) => memory.set(image.subarray(offset, offset + size), offset);
    for (const slot of [...this.layout.inputs, ...this.layout.regs]) copy(slot.offset, 8);
    for (const cells of this.layout.mems) copy(cells.offset, cells.depth * cells.cellBytes);
  }

  setInput(index: number, value: Num) {
    const slot = this.layout.inputs[index];
    if (slot) this.view.setBigUint64(slot.offset, BigInt(value) & ((1n << BigInt(slot.width)) - 1n), true);
  }

  pressKey(code: number) {
    if (this.keys.length < 64) this.keys.push(code);
  }

  releaseKey() {
    for (const device of this.devices) if (device.kind === "keyboard") this.setInput(device.down, 0);
  }

  setTime(elapsed: number) {
    for (const device of this.devices) {
      if (device.kind !== "clock") continue;
      this.setInput(device.ms, Math.floor(elapsed) % 65536);
      this.setInput(device.seconds, Math.floor(elapsed / 1000) % 65536);
    }
  }

  /** Rechnet einen Schub und passt dessen Größe an die Geschwindigkeit an. */
  runBatch(now: () => number) {
    this.deliverKey();
    const start = now();
    this.code.run(this.batch);
    this.ticks += this.batch;
    const took = now() - start;
    const factor = took <= 0 ? 4 : Math.min(4, Math.max(0.25, BATCH_MS / took));
    this.batch = Math.min(50_000_000, Math.max(1, Math.round(this.batch * factor)));
  }

  /** Höchstens eine Taste je Schub, sonst übersieht das Programm welche. */
  private deliverKey() {
    const code = this.keys.shift();
    if (code === undefined) return;
    for (const device of this.devices) {
      if (device.kind !== "keyboard") continue;
      const slot = this.layout.inputs[device.count];
      const count = slot ? Number(this.view.getBigUint64(slot.offset, true)) : 0;
      this.setInput(device.code, code);
      this.setInput(device.count, (count + 1) % 256);
      this.setInput(device.down, 1);
    }
  }

  frame(perSecond: number): RunnerFrame {
    this.code.peek();
    const outputs = this.layout.outputs.map((slot) => shrink(this.view.getBigUint64(slot.offset, true)));
    const screens: Record<number, Uint32Array> = {};
    this.devices.forEach((device, index) => {
      if (device.kind === "screen" || device.kind === "textScreen")
        screens[index] = this.cells(device.mem, device.start, screenCells(device));
    });
    return { type: "frame", screens, outputs, ticks: this.ticks, perSecond };
  }

  private cells(mem: number, start: number, count: number): Uint32Array {
    const cells = this.layout.mems[mem];
    if (!cells) return new Uint32Array();
    const { buffer } = this.code.memory;
    const from = cells.offset + start * cells.cellBytes;
    const length = Math.min(count, cells.depth - start);
    if (cells.cellBytes === 1) return Uint32Array.from(new Uint8Array(buffer, from, length));
    if (cells.cellBytes === 2) return Uint32Array.from(new Uint16Array(buffer, from, length));
    if (cells.cellBytes === 4) return new Uint32Array(buffer, from, length).slice();
    return Uint32Array.from({ length }, (_, i) => this.view.getUint32(from + i * 8, true));
  }

  stop(elapsed: number): RunnerStopped {
    return { type: "stopped", memory: new Uint8Array(this.code.memory.buffer).slice(), ticks: this.ticks, elapsed };
  }
}

function shrink(value: bigint): Num {
  return value <= BigInt(Number.MAX_SAFE_INTEGER) ? Number(value) : value.toString();
}
