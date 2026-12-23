import { Machine } from "./machine";
import type { RunnerCommand, RunnerMessage } from "./runner";

/** Lässt die übersetzte Schaltung so schnell laufen, wie es geht, und schickt etwa 60 Bilder je Sekunde. */
const FRAME_MS = 16;

let machine: Machine | null = null;
let started = 0;
let lastFrame = 0;
let rateFrom = { time: 0, ticks: 0 };
let perSecond = 0;

const send = (message: RunnerMessage, transfer: Transferable[] = []) => self.postMessage(message, { transfer });

// Eine Nachricht an sich selbst lässt Tasten und Befehle dazwischen, ohne die Wartezeit von setTimeout.
const turn = new MessageChannel();
turn.port1.onmessage = () => {
  if (!machine) return;
  const now = performance.now();
  machine.setTime(now - started);
  machine.runBatch(() => performance.now());
  if (now - lastFrame >= FRAME_MS) {
    lastFrame = now;
    if (now - rateFrom.time > 400) {
      perSecond = ((machine.ticks - rateFrom.ticks) / (now - rateFrom.time)) * 1000;
      rateFrom = { time: now, ticks: machine.ticks };
    }
    send(machine.frame(perSecond));
  }
  turn.port2.postMessage(null);
};

self.onmessage = async ({ data }: MessageEvent<RunnerCommand>) => {
  switch (data.type) {
    case "start":
      try {
        machine = await Machine.start(data);
      } catch {
        send({ type: "failed", message: "Der Browser konnte die übersetzte Schaltung nicht laden." });
        return;
      }
      started = performance.now() - data.elapsed;
      rateFrom = { time: performance.now(), ticks: machine.ticks };
      turn.port2.postMessage(null);
      return;
    case "inputs":
      for (const [index, value] of data.values) machine?.setInput(index, value);
      return;
    case "key":
      machine?.pressKey(data.code);
      return;
    case "keyUp":
      machine?.releaseKey();
      return;
    case "stop": {
      if (!machine) return;
      const stopped = machine.stop(performance.now() - started);
      machine = null;
      send(stopped, [stopped.memory.buffer]);
    }
  }
};
