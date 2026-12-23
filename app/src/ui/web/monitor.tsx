import { useEffect, useRef } from "react";

import type { Device } from "../../requests/types";
import { paintPixels, paintText, textCanvasSize } from "./pixels";

type MonitorProps = {
  device: Extract<Device, { kind: "screen" | "textScreen" }>;
  /** Breite einer Speicherzelle, bestimmt die Farbtiefe. */
  depth: number;
  cells: Uint32Array | null;
  label: string;
  onPointer?: (x: number, y: number, down: boolean) => void;
};

/** Zeigt den Speicherausschnitt eines Bildschirms als Bild, so groß wie der umgebende Behälter es zulässt. */
export function Monitor({ device, depth, cells, label, onPointer }: MonitorProps) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const before = useRef<Uint32Array | null>(null);
  const isText = device.kind === "textScreen";
  const columns = isText ? device.columns : device.width;
  const rows = isText ? device.rows : device.height;
  const size = isText ? textCanvasSize(columns, rows) : { width: columns, height: rows };

  useEffect(() => {
    // Neue Größe heißt leere Zeichenfläche, dann muss alles neu gezeichnet werden.
    before.current = null;
    const redraw = () => (before.current = null);
    void document.fonts.load('16px "Atkinson Hyperlegible Mono Variable"').then(redraw);
  }, [columns, rows, isText]);

  useEffect(() => {
    if (!canvas.current || !cells) return;
    if (isText) paintText(canvas.current, cells, before.current, columns);
    else paintPixels(canvas.current, cells, columns, rows, depth);
    before.current = cells;
  }, [cells, columns, rows, depth, isText]);

  const point = (event: React.PointerEvent<HTMLCanvasElement>, down: boolean) => {
    const box = event.currentTarget.getBoundingClientRect();
    const along = (at: number, length: number, steps: number) => Math.min(steps - 1, Math.max(0, Math.floor((at / length) * steps)));
    onPointer?.(along(event.clientX - box.left, box.width, columns), along(event.clientY - box.top, box.height, rows), down);
  };

  return (
    <canvas
      ref={canvas}
      width={size.width}
      height={size.height}
      role="img"
      aria-label={label}
      onPointerMove={(event) => point(event, event.buttons > 0)}
      onPointerDown={(event) => point(event, true)}
      onPointerUp={(event) => point(event, false)}
      style={{
        aspectRatio: `${size.width} / ${size.height}`,
        width: `min(100cqw, ${(100 * size.width) / size.height}cqh)`,
        imageRendering: isText ? "auto" : "pixelated",
      }}
      className="shrink-0 outline-2 outline-offset-8 outline-board-off group-focus:outline-board-on"
    />
  );
}
