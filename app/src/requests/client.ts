import type { CoreReply } from "./core-module";
import type { CoreMessage } from "./core-worker";
import type { Result } from "./types";

export type CoreTransport = (request: object, bytes?: Uint8Array) => Promise<CoreReply>;

let transport: CoreTransport | null = null;

/** Einmal beim Start: womit der Kern erreicht wird. Tests rufen ihn direkt auf. */
export function configureCore(next: CoreTransport) {
  transport = next;
}

export function workerTransport(): CoreTransport {
  const worker = new Worker(new URL("./core-worker.ts", import.meta.url), { type: "module" });
  const waiting = new Map<number, (reply: CoreReply) => void>();
  let next = 0;
  worker.onmessage = ({ data }: MessageEvent<CoreReply & { id: number }>) => {
    waiting.get(data.id)?.(data);
    waiting.delete(data.id);
  };
  worker.onerror = () => {
    for (const resolve of waiting.values()) {
      resolve({ answer: [null, "Der Rechenkern konnte nicht starten. Lade die Seite neu."], bytes: new Uint8Array() });
    }
    waiting.clear();
  };
  return (request, bytes) =>
    new Promise((resolve) => {
      const id = next++;
      waiting.set(id, resolve);
      worker.postMessage({ id, request, bytes } satisfies CoreMessage);
    });
}

/** Auftrag, dessen Antwort aus Text besteht. */
export async function ask<T>(request: object, bytes?: Uint8Array): Promise<Result<T>> {
  if (!transport) return [null, "Der Rechenkern ist nicht eingerichtet."];
  const { answer } = await transport(request, bytes);
  return answer as Result<T>;
}

/** Auftrag, der zusätzlich rohe Bytes liefert. */
export async function askBytes<T>(request: object): Promise<Result<{ info: T; bytes: Uint8Array<ArrayBuffer> }>> {
  if (!transport) return [null, "Der Rechenkern ist nicht eingerichtet."];
  const { answer, bytes } = await transport(request);
  const [info, error] = answer;
  return error === null ? [{ info: info as T, bytes }, null] : [null, error];
}
