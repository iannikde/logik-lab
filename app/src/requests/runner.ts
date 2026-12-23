import type { Device, Layout, Num } from "./types";

/** Aufträge an den Volldampf-Worker. */
export type RunnerCommand =
  | { type: "start"; module: Uint8Array; layout: Layout; devices: Device[]; image: Uint8Array; ticks: number; elapsed: number }
  | { type: "inputs"; values: [number, Num][] }
  | { type: "key"; code: number }
  | { type: "keyUp" }
  | { type: "stop" };

/** Ein Bild je Anzeige: Speicherausschnitte der Bildschirme und die Ausgänge. */
export type RunnerFrame = { type: "frame"; screens: Record<number, Uint32Array>; outputs: Num[]; ticks: number; perSecond: number };
export type RunnerStopped = { type: "stopped"; memory: Uint8Array; ticks: number; elapsed: number };
export type RunnerMessage = RunnerFrame | RunnerStopped | { type: "failed"; message: string };

export type Runner = { send(command: RunnerCommand): void; close(): void };

export type RunnerFactory = (listen: (message: RunnerMessage) => void) => Runner;

let factory: RunnerFactory = (listen) => {
  const worker = new Worker(new URL("./run-worker.ts", import.meta.url), { type: "module" });
  worker.onmessage = ({ data }: MessageEvent<RunnerMessage>) => listen(data);
  worker.onerror = () => listen({ type: "failed", message: "Volldampf konnte nicht starten." });
  return { send: (command) => worker.postMessage(command), close: () => worker.terminate() };
};

export function configureRunner(next: RunnerFactory) {
  factory = next;
}

export const startRunner: RunnerFactory = (listen) => factory(listen);
