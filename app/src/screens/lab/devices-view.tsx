import { ArrowDown, ArrowLeft, ArrowRight, ArrowUp, CornerDownLeft } from "lucide-react";

import type { Device } from "../../requests/types";
import { NONE, useLabStore } from "../../store/lab-store";
import { formatNumber } from "../../store/numbers";
import { IconButton } from "../../ui/button";
import { cx } from "../../ui/cx";
import { Signal } from "../../ui/signal";
import { Monitor } from "../../ui/web/monitor";
import { keyCode } from "./key-codes";

type Screen = Extract<Device, { kind: "screen" | "textScreen" }>;

/** Was außen am Rechner hängt: Bildschirme, Tasten, Schalter, Lampen und Anzeigen. */
export function DevicesView() {
  const devices = useLabStore((s) => s.opened?.devices ?? NONE);
  const problem = useLabStore((s) => s.opened?.problem);
  const mode = useLabStore((s) => s.mode);
  const { pressKey, releaseKey } = useLabStore.getState();
  const hasKeyboard = devices.some((device) => device.kind === "keyboard");
  const screens = devices.flatMap((device, index) => (device.kind === "screen" || device.kind === "textScreen" ? [{ device, index }] : []));
  const panel = devices.flatMap((device, index) => (isPanel(device) ? [{ device, index }] : []));

  return (
    <div
      tabIndex={hasKeyboard ? 0 : undefined}
      role="group"
      aria-label={hasKeyboard ? "Geräte. Tasten gehen an die Schaltung." : "Geräte"}
      onKeyDown={(event) => {
        // Mit Tab kommt man immer wieder heraus. Schalter und Knöpfe behalten ihre eigenen Tasten.
        if (!hasKeyboard || event.metaKey || event.ctrlKey || event.key === "Tab" || event.target !== event.currentTarget) return;
        const code = keyCode(event.key);
        if (code === null) return;
        event.preventDefault();
        void pressKey(code);
      }}
      onKeyUp={() => hasKeyboard && void releaseKey()}
      className="group focus-shown-inside drawing-grid flex min-h-0 flex-1 flex-col items-center justify-center gap-5 overflow-auto p-5"
    >
      {screens.map(({ device, index }) => (
        <ScreenFrame key={index} device={device} index={index} />
      ))}
      {panel.length > 0 && (
        <div className="flex flex-wrap items-center justify-center gap-x-8 gap-y-5 py-2">
          {panel.map(({ device, index }) => (
            <PanelDevice key={index} device={device} />
          ))}
        </div>
      )}
      {hasKeyboard && <TouchKeys />}
      {problem ? (
        <p className="text-center text-sm">Im Code ist noch ein Fehler: {problem.message}</p>
      ) : (
        <p className="text-center text-sm text-board-muted">
          {mode === "still"
            ? hasKeyboard
              ? "Starte mit Volldampf, dann auf den Bildschirm klicken und tippen."
              : "Starte mit Volldampf oder in Zeitlupe."
            : hasKeyboard && "Auf den Bildschirm klicken und tippen."}
        </p>
      )}
    </div>
  );
}

function ScreenFrame({ device, index }: { device: Screen; index: number }) {
  const cells = useLabStore((s) => s.screens[index] ?? null);
  const depth = useLabStore((s) => s.opened?.mems[device.mem]?.width ?? 1);
  const hasMouse = useLabStore((s) => s.opened?.devices.some((d) => d.kind === "mouse") ?? false);
  const moveMouse = useLabStore((s) => s.moveMouse);
  return (
    <div style={{ containerType: "size" }} className="flex min-h-40 w-full min-w-0 flex-1 items-center justify-center">
      <Monitor
        device={device}
        depth={depth}
        cells={cells}
        label="Bildschirm der Schaltung"
        onPointer={hasMouse ? (x, y, down) => void moveMouse(x, y, down) : undefined}
      />
    </div>
  );
}

const isPanel = (device: Device) => ["switch", "button", "lamp", "display"].includes(device.kind);

function PanelDevice({ device }: { device: Device }) {
  const input = useLabStore((s) => ("input" in device ? Boolean(s.sim?.inputs[device.input]) : false));
  const output = useLabStore((s) => ("output" in device ? (s.sim?.outputs[device.output] ?? 0) : 0));
  const base = useLabStore((s) => s.base);
  const { setInput, press } = useLabStore.getState();

  switch (device.kind) {
    case "switch":
      return (
        <button
          type="button"
          role="switch"
          aria-checked={input}
          onClick={() => void setInput(device.input, input ? 0 : 1)}
          className="flex min-h-11 flex-col items-center gap-2"
        >
          <span
            className={cx("flex h-14 w-9 rounded-md border-2 p-1", input ? "items-start border-board-on" : "items-end border-board-off")}
          >
            <span className={cx("h-6 w-full rounded-sm", input ? "bg-board-on" : "bg-board-off")} />
          </span>
          {device.label}
        </button>
      );
    case "button":
      return (
        <button
          type="button"
          onPointerDown={(event) => {
            event.currentTarget.setPointerCapture(event.pointerId);
            void press(device.input, true);
          }}
          onPointerUp={() => void press(device.input, false)}
          onPointerCancel={() => void press(device.input, false)}
          onKeyDown={(event) => (event.key === " " || event.key === "Enter") && !event.repeat && void press(device.input, true)}
          onKeyUp={(event) => (event.key === " " || event.key === "Enter") && void press(device.input, false)}
          className="flex min-h-11 flex-col items-center gap-2"
        >
          <span className={cx("size-14 rounded-full border-4 border-board-print", input ? "scale-95 bg-board-on" : "bg-board-part")} />
          {device.label}
        </button>
      );
    case "lamp":
      return (
        <span className="flex flex-col items-center gap-2">
          <Signal on={Boolean(output)} label={device.label} />
          {device.label}
        </span>
      );
    case "display":
      return (
        <span className="flex flex-col items-center gap-2">
          <output className="rounded-sm border-2 border-board-off bg-board-part px-3 py-1 font-mono text-xl text-board-on tabular-nums">
            {formatNumber(output, device.width, base)}
          </output>
          {device.label}
        </span>
      );
    default:
      return null;
  }
}

const ARROWS = [
  { icon: ArrowLeft, label: "Pfeil links", code: 17 },
  { icon: ArrowUp, label: "Pfeil hoch", code: 18 },
  { icon: ArrowDown, label: "Pfeil runter", code: 20 },
  { icon: ArrowRight, label: "Pfeil rechts", code: 19 },
  { icon: CornerDownLeft, label: "Eingabe", code: 10 },
];

/** Ohne Tastatur, also auf Tablet und Handy. */
function TouchKeys() {
  const { pressKey, releaseKey } = useLabStore.getState();
  return (
    <div className="flex flex-wrap items-center justify-center gap-2 pointer-fine:hidden">
      <input
        aria-label="Hier tippen"
        placeholder="Hier tippen"
        autoCapitalize="none"
        autoComplete="off"
        onInput={(event) => {
          for (const letter of event.currentTarget.value) {
            const code = keyCode(letter);
            if (code !== null) void pressKey(code);
          }
          event.currentTarget.value = "";
        }}
        className="min-h-11 w-36 rounded-sm border border-board-off bg-board-part px-3 text-base placeholder:text-board-muted"
      />
      {ARROWS.map(({ icon, label, code }) => (
        <IconButton
          key={code}
          variant="board"
          icon={icon}
          label={label}
          onPointerDown={() => void pressKey(code)}
          onPointerUp={() => void releaseKey()}
        />
      ))}
    </div>
  );
}
