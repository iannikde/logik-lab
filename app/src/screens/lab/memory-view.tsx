import { ChevronDown, ChevronUp } from "lucide-react";

import { MEMORY_PAGE, NONE, useLabStore } from "../../store/lab-store";
import { parseNumber } from "../../store/numbers";
import { cx } from "../../ui/cx";
import { IconButton } from "../../ui/button";

const PER_ROW = 8;

/** Speicherinhalt als Hexadezimalzahlen, acht Zellen je Zeile. */
export function MemoryView() {
  const memory = useLabStore((s) => s.memory);
  const mems = useLabStore((s) => s.opened?.mems ?? NONE);
  const fast = useLabStore((s) => s.mode === "fast");
  const showMemory = useLabStore((s) => s.showMemory);
  const mem = memory && mems[memory.mem];
  if (!memory || !mem) return <div className="flex-1" />;
  if (fast) return <p className="m-auto max-w-sm p-6 text-center">Halte an, um in den Speicher zu schauen.</p>;

  const digits = Math.ceil(Math.min(32, mem.width) / 4);
  const hex = (value: number, length: number) => value.toString(16).toUpperCase().padStart(length, "0");
  const addressDigits = Math.max(2, (mem.depth - 1).toString(16).length);
  const rows = Array.from({ length: Math.ceil(memory.cells.length / PER_ROW) }, (_, row) => row * PER_ROW);
  const go = (start: number) => void showMemory(memory.mem, start);

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 flex-wrap items-center gap-2 px-3 py-2">
        <select
          aria-label="Speicher"
          value={memory.mem}
          onChange={(event) => void showMemory(Number(event.target.value), 0)}
          className="min-h-11 rounded-md border border-board-off bg-board-part px-2 text-sm pointer-fine:min-h-8"
        >
          {mems.map(({ name, depth, width }, index) => (
            <option key={name} value={index}>
              {name} ({depth} × {width} Bit)
            </option>
          ))}
        </select>
        <label className="flex items-center gap-2 text-sm text-board-muted">
          ab Adresse
          <input
            key={memory.start}
            defaultValue={`0x${hex(memory.start, addressDigits)}`}
            autoComplete="off"
            onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()}
            onBlur={(event) => {
              const address = parseNumber(event.target.value, 32, "dec");
              if (address === null) event.target.value = `0x${hex(memory.start, addressDigits)}`;
              else go(Number(address));
            }}
            className="min-h-11 w-28 rounded-sm border border-board-off bg-board-part px-2 font-mono text-board-print pointer-fine:min-h-8"
          />
        </label>
        <IconButton
          variant="board"
          icon={ChevronUp}
          label="Seite zurück"
          disabled={memory.start === 0}
          onClick={() => go(memory.start - MEMORY_PAGE)}
        />
        <IconButton
          variant="board"
          icon={ChevronDown}
          label="Seite weiter"
          disabled={memory.start + MEMORY_PAGE >= mem.depth}
          onClick={() => go(memory.start + MEMORY_PAGE)}
        />
      </div>
      <div className="min-h-0 flex-1 overflow-auto px-3 pb-3">
        <table className="font-mono text-sm tabular-nums">
          <tbody>
            {rows.map((row) => (
              <tr key={row}>
                <th scope="row" className="py-0.5 pr-4 text-left font-normal text-board-muted">
                  {hex(memory.start + row, addressDigits)}
                </th>
                {Array.from(memory.cells.subarray(row, row + PER_ROW), (value, index) => (
                  <td key={index} className={cx("px-1.5 py-0.5", value === 0 ? "text-board-off" : "text-board-on")}>
                    {hex(value, digits)}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
