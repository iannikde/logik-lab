import type { Result } from "./types";

type Exports = {
  memory: WebAssembly.Memory;
  reserve(size: number): number;
  call(text: number): void;
  text_start(): number;
  text_size(): number;
  bytes_start(): number;
  bytes_size(): number;
};

export type CoreReply = { answer: Result<unknown>; bytes: Uint8Array<ArrayBuffer> };

/** Der Rust-Kern hinter einer einzigen Funktion. Läuft im Worker und in Tests gleich. */
export class CoreModule {
  private exports: Exports | null = null;

  constructor(private readonly module: WebAssembly.Module) {}

  async handle(request: object, bytes?: Uint8Array): Promise<CoreReply> {
    try {
      this.exports ??= (await WebAssembly.instantiate(this.module, {})).exports as unknown as Exports;
      return this.call(this.exports, request, bytes);
    } catch {
      // Nach einem Abbruch ist der Speicher des Moduls nicht mehr verlässlich.
      this.exports = null;
      return {
        answer: [null, "Diese Schaltung ist zu tief verschachtelt oder zu groß. Teile sie in kleinere Chips auf."],
        bytes: new Uint8Array(),
      };
    }
  }

  private call(core: Exports, request: object, bytes: Uint8Array = new Uint8Array()): CoreReply {
    const text = new TextEncoder().encode(JSON.stringify(request));
    const start = core.reserve(text.length + bytes.length);
    const input = new Uint8Array(core.memory.buffer, start, text.length + bytes.length);
    input.set(text);
    input.set(bytes, text.length);
    core.call(text.length);
    const reply = new Uint8Array(core.memory.buffer, core.text_start(), core.text_size());
    const parsed = JSON.parse(new TextDecoder().decode(reply)) as { ok?: unknown; error?: string };
    // Kopie, weil der Speicher beim nächsten Aufruf überschrieben wird.
    const out = new Uint8Array(core.memory.buffer, core.bytes_start(), core.bytes_size()).slice();
    return { answer: parsed.error === undefined ? [parsed.ok, null] : [null, parsed.error], bytes: out };
  }
}
