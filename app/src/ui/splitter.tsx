type SplitterProps = { label: string; value: number; min: number; max: number; onMove: (delta: number) => void };

/** Trennlinie, die sich ziehen oder mit den Pfeiltasten bewegen lässt. */
export function Splitter({ label, value, min, max, onMove }: SplitterProps) {
  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      aria-valuenow={Math.round(value)}
      aria-valuemin={min}
      aria-valuemax={max}
      tabIndex={0}
      onPointerDown={(event) => event.currentTarget.setPointerCapture(event.pointerId)}
      onPointerMove={(event) => event.currentTarget.hasPointerCapture(event.pointerId) && onMove(event.movementX)}
      onKeyDown={(event) => {
        if (event.key === "ArrowLeft") onMove(-16);
        if (event.key === "ArrowRight") onMove(16);
      }}
      className="hidden w-1.5 shrink-0 cursor-col-resize touch-none bg-border transition-colors hover:bg-action lg:flex"
    />
  );
}
