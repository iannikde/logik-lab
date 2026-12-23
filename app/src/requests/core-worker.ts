import wasmUrl from "./generated/logik.wasm?url";
import { CoreModule } from "./core-module";

/** Führt den Kern neben der Oberfläche aus, damit Tippen nie hakt. */
const ready = WebAssembly.compileStreaming(fetch(wasmUrl)).then((module) => new CoreModule(module));

export type CoreMessage = { id: number; request: object; bytes?: Uint8Array };

let queue = Promise.resolve();

self.onmessage = ({ data }: MessageEvent<CoreMessage>) => {
  // Streng nacheinander: Jeder Auftrag baut auf dem vorigen auf.
  queue = queue.then(async () => {
    const reply = await (await ready).handle(data.request, data.bytes);
    self.postMessage({ id: data.id, ...reply }, { transfer: [reply.bytes.buffer] });
  });
};
