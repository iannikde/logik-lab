import type { Num, Port } from "../../requests/types";
import { NONE, useLabStore } from "../../store/lab-store";
import { type Base, formatNumber, parseNumber } from "../../store/numbers";
import { Signal } from "../../ui/signal";

const BASES: { id: Base; label: string }[] = [
  { id: "dec", label: "Dezimal" },
  { id: "hex", label: "Hex" },
  { id: "bin", label: "Binär" },
];

/** Eingänge stellen, Ausgänge ablesen. */
export function PortsBar() {
  const inputs = useLabStore((s) => s.opened?.inputs ?? NONE);
  const outputs = useLabStore((s) => s.opened?.outputs ?? NONE);
  const sim = useLabStore((s) => s.sim);
  const base = useLabStore((s) => s.base);
  const { setInput, setBase } = useLabStore.getState();
  const hasBus = [...inputs, ...outputs].some((port) => port.width > 1);

  return (
    <div className="flex max-h-[40%] shrink-0 flex-col gap-3 overflow-y-auto bg-board-part p-3">
      <div className="flex flex-wrap gap-x-8 gap-y-3">
        <Group title="Eingänge" empty="keine">
          {inputs.map((port, index) => (
            <InputPort
              key={port.name}
              port={port}
              value={sim?.inputs[index] ?? 0}
              base={base}
              onChange={(value) => void setInput(index, value)}
            />
          ))}
        </Group>
        <Group title="Ausgänge" empty="keine">
          {outputs.map((port, index) => (
            <span key={port.name} className="flex min-h-9 items-center gap-2">
              {port.width === 1 ? (
                <Signal on={Boolean(sim?.outputs[index])} label={port.name} />
              ) : (
                <output className="rounded-sm border border-board-off px-2 py-1 font-mono text-board-on tabular-nums">
                  {sim ? formatNumber(sim.outputs[index] ?? 0, port.width, base) : "–"}
                </output>
              )}
              {port.name}
            </span>
          ))}
        </Group>
      </div>
      {hasBus && (
        <div role="group" aria-label="Schreibweise der Zahlen" className="flex gap-1">
          {BASES.map(({ id, label }) => (
            <button
              key={id}
              type="button"
              aria-pressed={base === id}
              onClick={() => setBase(id)}
              className="min-h-11 rounded-md px-3 text-sm text-board-muted hover:text-board-print aria-pressed:bg-board aria-pressed:text-board-print pointer-fine:min-h-8"
            >
              {label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

function Group({ title, empty, children }: { title: string; empty: string; children: React.ReactNode[] }) {
  return (
    <div className="flex flex-col gap-1">
      <h3 className="text-sm text-board-muted">{title}</h3>
      <div className="flex flex-wrap items-center gap-x-5 gap-y-1">{children.length > 0 ? children : <span>{empty}</span>}</div>
    </div>
  );
}

type InputPortProps = { port: Port; value: Num; base: Base; onChange: (value: Num) => void };

function InputPort({ port, value, base, onChange }: InputPortProps) {
  if (port.width === 1) {
    return (
      <span className="flex items-center gap-1">
        <Signal on={Boolean(value)} label={port.name} onToggle={() => onChange(value ? 0 : 1)} />
        {port.name}
      </span>
    );
  }
  const shown = formatNumber(value, port.width, base);
  return (
    <label className="flex items-center gap-2">
      <input
        // Neuer Wert von außen: Feld neu aufbauen, statt gegen die Eingabe anzukämpfen.
        key={shown}
        defaultValue={shown}
        inputMode={base === "hex" ? "text" : "numeric"}
        autoComplete="off"
        onFocus={(event) => event.target.select()}
        onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()}
        onBlur={(event) => {
          const next = parseNumber(event.target.value, port.width, base);
          if (next === null) event.target.value = shown;
          else if (next !== value) onChange(next);
        }}
        style={{ width: `${Math.max(5, shown.length + 3)}ch` }}
        className="min-h-11 rounded-sm border border-board-off bg-board px-2 font-mono text-board-on pointer-fine:min-h-8"
      />
      {port.name}
    </label>
  );
}
