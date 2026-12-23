import type { Num, Port } from "../../requests/types";
import { useLabStore } from "../../store/lab-store";
import { formatNumber } from "../../store/numbers";
import { cx } from "../../ui/cx";

/** Alle Eingaben und was dabei herauskommt. Ein Klick stellt die Eingänge so ein. */
export function TableView() {
  const table = useLabStore((s) => s.table);
  const opened = useLabStore((s) => s.opened);
  const inputs = useLabStore((s) => s.sim?.inputs);
  const base = useLabStore((s) => s.base);
  const setInput = useLabStore((s) => s.setInput);
  if (!table || !opened) return <div className="flex-1" />;

  const apply = async (values: Num[]) => {
    for (const [index, value] of values.entries()) await setInput(index, value);
  };
  const cell = (port: Port | undefined, value: Num) => {
    const text = formatNumber(value, port?.width ?? 1, base);
    return <span className={cx("font-mono tabular-nums", value !== 0 && "font-bold text-board-on")}>{text}</span>;
  };

  return (
    <div className="flex min-h-0 flex-1 justify-center overflow-auto p-4">
      <table className="h-fit text-center text-base">
        <thead>
          <tr>
            {opened.inputs.map((port) => (
              <th key={port.name} scope="col" className="sticky top-0 bg-board px-5 py-2 font-semibold">
                {port.name}
              </th>
            ))}
            {opened.outputs.map((port, index) => (
              <th
                key={port.name}
                scope="col"
                className={cx("sticky top-0 bg-board px-5 py-2 font-semibold", index === 0 && "border-l-2 border-board-print")}
              >
                {port.name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {table.map((row, number) => {
            const now = row.inputs.every((value, index) => value === inputs?.[index]);
            return (
              <tr
                key={number}
                tabIndex={0}
                aria-current={now}
                aria-label="Diese Eingänge einstellen"
                onClick={() => void apply(row.inputs)}
                onKeyDown={(event) => event.key === "Enter" && void apply(row.inputs)}
                className={cx("cursor-pointer border-t border-board-grid-strong hover:bg-board-part", now && "bg-board-part")}
              >
                {row.inputs.map((value, index) => (
                  <td key={index} className="px-5 py-2">
                    {cell(opened.inputs[index], value)}
                  </td>
                ))}
                {row.outputs.map((value, index) => (
                  <td key={index} className={cx("px-5 py-2", index === 0 && "border-l-2 border-board-print")}>
                    {cell(opened.outputs[index], value)}
                  </td>
                ))}
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
