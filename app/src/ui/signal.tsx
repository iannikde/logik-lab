import { cx } from "./cx";

type SignalProps = { on: boolean; label: string; onToggle?: () => void };

/** Eine einzelne Leitung: gelb heißt Strom. Der Wert steht immer auch als Ziffer da. */
export function Signal({ on, label, onToggle }: SignalProps) {
  const look = cx(
    "flex size-8 shrink-0 items-center justify-center rounded-full border-2 font-mono text-sm font-bold transition-colors",
    on ? "border-board-on bg-board-on text-board-on-foreground" : "border-board-off text-board-print",
  );
  if (!onToggle) {
    return (
      <span role="img" aria-label={`${label}: ${on ? 1 : 0}`} className={look}>
        {on ? 1 : 0}
      </span>
    );
  }
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      onClick={onToggle}
      className="flex size-11 shrink-0 items-center justify-center rounded-full pointer-fine:size-9"
    >
      <span className={cx(look, "hover:brightness-110")}>{on ? 1 : 0}</span>
    </button>
  );
}
