import { create } from "zustand";

import {
  clockEdge,
  compileChip,
  loadState,
  openChip,
  readCells,
  readState,
  resetChip,
  saveState,
  setInputs,
  settle,
  stepGate,
  tick,
  truthTable,
  viewInstance,
} from "../requests/core";
import { type Runner, startRunner } from "../requests/runner";
import { screenCells } from "../requests/screens";
import type { CompileReport, Device, MemInfo, Num, OpenedChip, Result, Schematic, SimState, TableRow } from "../requests/types";
import type { Base } from "./numbers";

/** Takte pro Sekunde in der Zeitlupe. */
export const SPEEDS = [1, 4, 20, 100, 1000] as const;

/** Mehr Zellen zeigt die Speicheransicht nicht auf einmal. */
export const MEMORY_PAGE = 128;

/** Immer dieselbe leere Liste, sonst zeichnet React bei jedem Zugriff neu. */
export const NONE: never[] = [];

export type LabState = {
  chip: { file: string; name: string } | null;
  opened: OpenedChip | null;
  schematic: Schematic | null;
  inst: number;
  sim: SimState | null;
  /** still: von Hand. slow: Zeitlupe läuft. fast: Volldampf, dann gibt es keine Leitungen zu sehen. */
  mode: "still" | "slow" | "starting" | "fast";
  speed: number;
  /** Zeigt, wie der Strom von Gatter zu Gatter wandert. */
  gateByGate: boolean;
  optimized: boolean;
  report: CompileReport | null;
  perSecond: number;
  screens: Record<number, Uint32Array>;
  table: TableRow[] | null;
  memory: { mem: number; start: number; cells: Uint32Array } | null;
  base: Base;
  error: string | null;

  show(file: string, name: string): Promise<boolean>;
  /** Nach jeder Änderung am Code: Chip neu aufbauen, Eingänge behalten. */
  reload(): Promise<boolean>;
  close(): void;
  enter(inst: number): Promise<boolean>;
  setInput(index: number, value: Num): Promise<boolean>;
  press(index: number, down: boolean): Promise<boolean>;
  step(): Promise<boolean>;
  play(): void;
  setSpeed(speed: number): void;
  toggleGateByGate(): Promise<boolean>;
  setOptimized(optimized: boolean): void;
  runFast(): Promise<boolean>;
  stop(): Promise<boolean>;
  reset(): Promise<boolean>;
  pressKey(code: number): Promise<boolean>;
  releaseKey(): Promise<boolean>;
  moveMouse(x: number, y: number, down: boolean): Promise<boolean>;
  showMemory(mem: number, start: number): Promise<boolean>;
  setBase(base: Base): void;
};

const closed = {
  chip: null,
  opened: null,
  schematic: null,
  inst: 0,
  sim: null,
  mode: "still" as const,
  report: null,
  perSecond: 0,
  screens: {},
  table: null,
  memory: null,
  error: null,
};

export const useLabStore = create<LabState>()((set, get) => {
  /** Verwirft Antworten, die zu einem früher gezeigten Chip gehören. */
  let session = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let runner: Runner | null = null;
  let onStopped: ((ok: boolean) => void) | null = null;
  /** Zeit, die für die Schaltung vergangen ist, für das Bauteil Uhr. */
  let elapsed = 0;

  const devices = (): Device[] => get().opened?.devices ?? [];

  const endRunner = () => {
    runner?.close();
    runner = null;
    onStopped?.(false);
    onStopped = null;
  };

  const halt = () => {
    clearTimeout(timer);
    endRunner();
  };

  /** Liest, was Bildschirme und Speicheransicht gerade zeigen. */
  const readScreens = async (mine: number) => {
    const { memory } = get();
    const screens: Record<number, Uint32Array> = {};
    await Promise.all(
      devices().map(async (device, index) => {
        if (device.kind === "screen" || device.kind === "textScreen") {
          screens[index] = await readCells(device.mem, device.start, screenCells(device));
        }
      }),
    );
    const cells = memory && (await readCells(memory.mem, memory.start, MEMORY_PAGE));
    if (mine !== session) return;
    set((s) => ({ screens, memory: s.memory && cells ? { ...s.memory, cells } : s.memory }));
  };

  const accept = async ([sim, error]: Result<SimState | null>, mine: number): Promise<boolean> => {
    if (mine !== session) return false;
    if (error !== null) {
      set({ error });
      return false;
    }
    set({ sim, error: null });
    await readScreens(mine);
    return true;
  };

  const update = async (values: [number, Num][]): Promise<boolean> => {
    const { mode, gateByGate, sim } = get();
    if (mode === "fast" || mode === "starting") {
      runner?.send({ type: "inputs", values });
      if (sim) set({ sim: { ...sim, inputs: sim.inputs.map((old, i) => values.find(([index]) => index === i)?.[1] ?? old) } });
      return true;
    }
    const mine = session;
    await setInputs(values);
    if (mine !== session) return false;
    // Gatter für Gatter: Der neue Eingang wartet, bis der nächste Schritt kommt.
    if (gateByGate && sim) {
      set({ sim: { ...sim, settled: false, inputs: sim.inputs.map((old, i) => values.find(([index]) => index === i)?.[1] ?? old) } });
      return true;
    }
    return accept(await settle(), mine);
  };

  const setClock = async () => {
    const values: [number, Num][] = [];
    for (const device of devices()) {
      if (device.kind === "clock")
        values.push([device.ms, Math.floor(elapsed) % 65536], [device.seconds, Math.floor(elapsed / 1000) % 65536]);
    }
    if (values.length > 0) await setInputs(values);
  };

  const loop = (mine: number, due: number) => {
    const started = performance.now();
    timer = setTimeout(
      async () => {
        const { speed, gateByGate } = get();
        const passed = performance.now() - started;
        elapsed += passed;
        await setClock();
        if (mine !== session) return;
        const wanted = due + (passed / 1000) * speed;
        const count = Math.min(Math.floor(wanted + 0.05), speed);
        const answer = gateByGate ? await stepOnce() : count > 0 ? await tick(count) : null;
        if (answer && !(await accept(answer, mine))) return;
        if (mine !== session || get().mode !== "slow") return;
        if (get().sim?.oscillates) return set({ mode: "still" });
        loop(mine, gateByGate ? 0 : wanted - count);
      },
      Math.max(16, (get().gateByGate ? 400 : 1000) / get().speed),
    );
  };

  /** Ein Gatter weiter. Ist alles zur Ruhe gekommen, folgt der nächste Takt. */
  const stepOnce = () => (get().sim?.settled ? clockEdge() : stepGate());

  const load = async (file: string, name: string, keep: Record<string, Num>): Promise<boolean> => {
    halt();
    const mine = ++session;
    elapsed = 0;
    const [opened, error] = await openChip(file, name);
    if (mine !== session) return false;
    if (error !== null) {
      set({ ...closed, chip: { file, name }, error });
      return false;
    }
    const inst = 0;
    const [schematic] = await viewInstance(inst);
    const values = opened.inputs.flatMap(({ name: input }, index): [number, Num][] => {
      const value = keep[input];
      return value === undefined || value === 0 ? [] : [[index, value]];
    });
    if (values.length > 0 && !opened.problem) await setInputs(values);
    const [sim] = opened.problem ? [null] : await settle();
    const [table] = opened.problem || opened.clocked ? [null] : await truthTable();
    if (mine !== session) return false;
    const memory = opened.mems.length > 0 ? { mem: 0, start: 0, cells: new Uint32Array() } : null;
    set({ chip: { file, name }, opened, schematic, inst, sim, table, memory, mode: "still", report: null, perSecond: 0, error: null });
    if (sim) await readScreens(mine);
    return true;
  };

  const keptInputs = (): Record<string, Num> => {
    const { opened, sim } = get();
    // Tasten und Uhren fangen neu an, nur Schalter und Eingänge bleiben stehen.
    const live = new Set(devices().flatMap((d) => (d.kind === "switch" ? [d.input] : [])));
    const all = devices().length === 0;
    return Object.fromEntries((opened?.inputs ?? []).flatMap(({ name }, i) => (all || live.has(i) ? [[name, sim?.inputs[i] ?? 0]] : [])));
  };

  const keyValues = (code: number): [number, Num][] =>
    devices().flatMap((device): [number, Num][] => {
      if (device.kind !== "keyboard") return [];
      const count = (Number(get().sim?.inputs[device.count] ?? 0) + 1) % 256;
      return [
        [device.code, code],
        [device.count, count],
        [device.down, 1],
      ];
    });

  return {
    ...closed,
    speed: 4,
    gateByGate: false,
    optimized: true,
    base: "dec",

    show: (file, name) => {
      const { chip } = get();
      return chip?.file === file && chip.name === name ? Promise.resolve(true) : load(file, name, {});
    },

    reload: async () => {
      const { chip } = get();
      return chip ? load(chip.file, chip.name, keptInputs()) : false;
    },

    close: () => {
      halt();
      session++;
      set(closed);
    },

    enter: async (inst) => {
      const mine = session;
      const [schematic, error] = await viewInstance(inst);
      if (mine !== session || error !== null) return false;
      set({ schematic, inst, sim: null });
      if (get().opened?.problem) return true;
      const [sim] = await readState();
      if (mine === session) set({ sim });
      return true;
    },

    setInput: (index, value) => update([[index, value]]),
    press: (index, down) => update([[index, down ? 1 : 0]]),

    step: async () => {
      const mine = session;
      if (get().mode !== "still") return false;
      elapsed += 1000 / get().speed;
      await setClock();
      return accept(get().gateByGate ? await stepOnce() : await tick(1), mine);
    },

    play: () => {
      if (get().mode !== "still" || !get().sim) return;
      set({ mode: "slow" });
      loop(session, 0);
    },

    setSpeed: (speed) => set({ speed }),

    toggleGateByGate: async () => {
      const gateByGate = !get().gateByGate;
      set({ gateByGate });
      return gateByGate || get().mode === "fast" ? true : accept(await settle(), session);
    },

    setOptimized: (optimized) => set({ optimized }),

    runFast: async () => {
      const { mode, optimized } = get();
      if (mode === "fast" || mode === "starting") return true;
      clearTimeout(timer);
      const mine = ++session;
      set({ mode: "starting", error: null });
      const [compiled, error] = await compileChip(optimized);
      const [saved] = await saveState();
      if (mine !== session) return false;
      const problem = error ?? (compiled && "problem" in compiled.info ? compiled.info.problem.message : null);
      if (problem !== null || !compiled || "problem" in compiled.info || !saved) {
        set({ mode: "still", error: problem ?? "Diese Schaltung lässt sich noch nicht starten." });
        return false;
      }
      const { layout, report } = compiled.info;
      runner = startRunner((message) => {
        if (mine !== session) return;
        if (message.type === "frame") {
          const { screens, outputs, ticks, perSecond } = message;
          set((s) => ({ screens, perSecond, sim: s.sim && { ...s.sim, outputs, ticks } }));
          return;
        }
        if (message.type === "failed") {
          endRunner();
          set({ mode: "still", error: message.message });
          return;
        }
        elapsed = message.elapsed;
        void loadState(message.memory, message.ticks).then(async (answer) => {
          const ok = await accept(answer, mine);
          if (mine === session) set({ mode: "still" });
          onStopped?.(ok);
          onStopped = null;
          endRunner();
        });
      });
      runner.send({
        type: "start",
        module: compiled.bytes,
        layout,
        devices: devices(),
        image: saved.bytes,
        ticks: saved.info.ticks,
        elapsed,
      });
      set({ mode: "fast", report });
      return true;
    },

    stop: async () => {
      const { mode } = get();
      clearTimeout(timer);
      if (mode === "slow") set({ mode: "still" });
      if (mode !== "fast" || !runner) return true;
      return new Promise((resolve) => {
        onStopped = resolve;
        runner?.send({ type: "stop" });
      });
    },

    reset: async () => {
      halt();
      const mine = ++session;
      elapsed = 0;
      const keep = keptInputs();
      set({ mode: "still", perSecond: 0 });
      const [, error] = await resetChip();
      if (error !== null || mine !== session) return false;
      const inputs = get().opened?.inputs ?? [];
      await setInputs(inputs.map(({ name }, index) => [index, keep[name] ?? 0]));
      return accept(await settle(), mine);
    },

    pressKey: async (code) => {
      if (get().mode !== "fast") return update(keyValues(code));
      runner?.send({ type: "key", code });
      return true;
    },

    releaseKey: async () => {
      if (get().mode === "fast") {
        runner?.send({ type: "keyUp" });
        return true;
      }
      const values = devices().flatMap((d): [number, Num][] => (d.kind === "keyboard" ? [[d.down, 0]] : []));
      return values.length === 0 || update(values);
    },

    moveMouse: async (x, y, down) => {
      const values = devices().flatMap((d): [number, Num][] =>
        d.kind === "mouse"
          ? [
              [d.x, x],
              [d.y, y],
              [d.down, down ? 1 : 0],
            ]
          : [],
      );
      return values.length === 0 || update(values);
    },

    showMemory: async (mem, start) => {
      const mine = session;
      const info: MemInfo | undefined = get().opened?.mems[mem];
      if (!info) return false;
      const from = Math.max(0, Math.min(start, info.depth - 1));
      const page = from - (from % 8);
      const cells = await readCells(mem, page, MEMORY_PAGE);
      if (mine === session) set({ memory: { mem, start: page, cells } });
      return true;
    },

    setBase: (base) => set({ base }),
  };
});
