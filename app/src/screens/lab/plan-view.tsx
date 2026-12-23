import { Maximize, Search, ZoomIn, ZoomOut } from "lucide-react";
import { type CSSProperties, type ReactNode, useCallback, useEffect, useRef, useState } from "react";

import type { Block, Num, Schematic as Plan } from "../../requests/types";
import { NONE, useLabStore } from "../../store/lab-store";
import { formatNumber, groupDigits } from "../../store/numbers";
import { useUiStore } from "../../store/ui-store";
import { Button, IconButton } from "../../ui/button";
import { cx } from "../../ui/cx";
import { Schematic } from "../../ui/schematic";

/** Die Anschlüsse der Bauteile liegen im Schaltplan in diesem Abstand. Ein Kästchen im Raster ist genauso groß. */
const CELL = 20;

const isPart = (block: Block) => block.kind !== "input" && block.kind !== "output" && block.kind !== "bundle";

/** Das Raster wächst mit der Zeichnung und beginnt an ihrer Ecke. Sehr klein gezoomt bleiben nur die kräftigen Linien. */
function gridFor(plan: Plan, zoom: number): CSSProperties {
  const cell = CELL * zoom * (zoom < 0.4 ? 5 : 1);
  return {
    "--cell": `${cell}px`,
    "--grid-x": `${(-plan.width * zoom) / 2}px`,
    "--grid-y": `${(-plan.height * zoom) / 2}px`,
  } as CSSProperties;
}

/** Schaltplan mit lebenden Leitungen, zum Hineinschauen in jeden Chip. */
export function PlanView() {
  const plan = useLabStore((s) => s.schematic);
  const values = useLabStore((s) => s.sim?.wires ?? null);
  const inst = useLabStore((s) => s.inst);
  const base = useLabStore((s) => s.base);
  const mode = useLabStore((s) => s.mode);
  const problem = useLabStore((s) => s.opened?.problem);
  const zoom = useUiStore((s) => s.zoom);
  const { enter, setInput } = useLabStore.getState();
  const { setZoom, jumpTo } = useUiStore.getState();
  const box = useRef<HTMLDivElement>(null);
  const [selected, setSelected] = useState<{ plan: typeof plan; block: number } | null>(null);
  const chosen = selected?.plan === plan ? (selected?.block ?? null) : null;

  const fit = useCallback(() => {
    if (!box.current || !plan || plan.width === 0) return;
    const { clientWidth, clientHeight } = box.current;
    setZoom(Math.min(1.6, (clientWidth - 24) / plan.width, (clientHeight - 24) / plan.height));
  }, [plan, setZoom]);

  // Jeder neue Plan ist zuerst ganz zu sehen. Beim Tippen am selben Chip bleibt der Ausschnitt stehen.
  // Ist das Labor gerade verdeckt, wird erst eingepasst, wenn es Platz bekommt.
  const seen = useRef("");
  const covered = mode === "fast" || mode === "starting";
  useEffect(() => {
    const target = box.current;
    if (!target || !plan) return;
    const key = plan.path.map((step) => step.chip + step.name).join("/");
    const fitOnce = () => {
      if (key === seen.current || target.clientWidth === 0) return;
      seen.current = key;
      fit();
    };
    fitOnce();
    const observer = new ResizeObserver(fitOnce);
    observer.observe(target);
    return () => observer.disconnect();
  }, [plan, fit, covered]);

  const format = useCallback((value: Num, width: number) => formatNumber(value, width, base), [base]);

  const open = useCallback(
    (index: number) => {
      const { schematic, opened, sim } = useLabStore.getState();
      const block = schematic?.blocks[index];
      if (!block) return;
      if (block.inst !== null) return void enter(block.inst);
      setSelected({ plan: schematic, block: index });
      const input = opened?.inputs.findIndex((port) => port.name === block.label) ?? -1;
      if (useLabStore.getState().inst === 0 && input >= 0 && opened?.inputs[input]?.width === 1)
        void setInput(input, sim?.inputs[input] ? 0 : 1);
    },
    [enter, setInput],
  );

  const select = useCallback(
    (index: number) => {
      const { schematic } = useLabStore.getState();
      setSelected({ plan: schematic, block: index });
      const span = schematic?.blocks[index]?.span;
      if (span) jumpTo(span);
    },
    [jumpTo],
  );

  if (covered) return <FastCover />;
  if (!plan) return <div className="flex-1" />;
  const block = chosen === null ? undefined : plan.blocks[chosen];

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex min-h-10 shrink-0 items-center gap-1 px-3">
        <nav aria-label="Weg durch die Chips" className="flex min-w-0 flex-1 items-center gap-1 overflow-x-auto text-sm text-board-muted">
          {plan.path.map((step, index) => (
            <span key={step.inst} className="flex items-center gap-1 whitespace-nowrap">
              {index > 0 && <span aria-hidden>›</span>}
              <button
                type="button"
                disabled={step.inst === inst}
                onClick={() => void enter(step.inst)}
                className="min-h-11 rounded-md px-2 underline-offset-4 enabled:hover:underline disabled:font-semibold disabled:text-board-print pointer-fine:min-h-8"
              >
                {step.name ? `${step.name}: ${step.chip}` : step.chip}
              </button>
            </span>
          ))}
        </nav>
        {block?.inst != null && (
          <Button
            variant="board"
            icon={Search}
            onClick={() => block.inst !== null && void enter(block.inst)}
            className="border border-board-off"
          >
            Hineinschauen
          </Button>
        )}
      </div>
      <div
        ref={box}
        className="mx-3 min-h-0 flex-1 overflow-auto border border-board-off"
        onWheel={(event) => event.ctrlKey && setZoom(zoom * Math.exp(-event.deltaY / 200))}
      >
        <div style={gridFor(plan, zoom)} className="drawing-grid flex min-h-full w-max min-w-full p-3">
          {plan.tooBig ? (
            <p className="m-auto max-w-sm bg-board p-3 text-center">
              Dieser Chip hat zu viele Bauteile für ein Bild. Teile ihn in kleinere Chips auf, dann kannst du in jeden hineinschauen.
            </p>
          ) : (
            <Schematic plan={plan} values={values} zoom={zoom} selected={chosen} format={format} onSelect={select} onOpen={open} />
          )}
        </div>
      </div>
      {problem && (
        <p className="mx-3 shrink-0 border border-t-0 border-board-off px-3 py-2 text-sm">
          Der Plan zeigt, was schon stimmt. Strom fließt, sobald der Fehler behoben ist.
        </p>
      )}
      <div className="@container mx-3 mb-3 flex shrink-0 justify-end border border-t-0 border-board-off">
        <TitleCell label="Bauteile" value={String(plan.blocks.filter(isPart).length)} />
        <TitleCell label="Leitungen" value={String(plan.wires.length)} className="@max-sm:hidden" />
        <TitleCell label="Maßstab" value={`${Math.round(zoom * 100)} %`}>
          <IconButton variant="board" icon={ZoomOut} label="Kleiner" onClick={() => setZoom(zoom / 1.25)} />
          <IconButton variant="board" icon={ZoomIn} label="Größer" onClick={() => setZoom(zoom * 1.25)} />
          <IconButton variant="board" icon={Maximize} label="Alles zeigen" onClick={fit} />
        </TitleCell>
      </div>
    </div>
  );
}

type TitleCellProps = { label: string; value: string; className?: string; children?: ReactNode };

/** Ein Feld im Schriftfeld unten rechts, wie auf einer technischen Zeichnung. */
function TitleCell({ label, value, className, children }: TitleCellProps) {
  return (
    <div className={cx("flex items-center gap-1 border-l border-board-off py-1 pr-1 pl-3", className)}>
      <p className="min-w-14 pr-1 leading-tight">
        <span className="block text-xs text-board-muted">{label}</span>
        <span className="font-mono text-sm tabular-nums">{value}</span>
      </p>
      {children}
    </div>
  );
}

/** Im Volldampf gibt es die einzelnen Gatter nicht mehr, nur noch das übersetzte Ergebnis. */
function FastCover() {
  const report = useLabStore((s) => s.report);
  const ticks = useLabStore((s) => s.sim?.ticks ?? 0);
  const outputs = useLabStore((s) => s.opened?.outputs ?? NONE);
  const values = useLabStore((s) => s.sim?.outputs ?? NONE);
  const base = useLabStore((s) => s.base);
  return (
    <div className="flex min-h-0 flex-1 flex-col items-center justify-center gap-4 overflow-auto p-6 text-center">
      <p className="max-w-md text-lg font-semibold">
        Im Volldampf rechnet die Schaltung als Ganzes. Einzelne Leitungen siehst du wieder, wenn du anhältst.
      </p>
      <p className="font-mono text-xl text-board-on tabular-nums">Takt {groupDigits(ticks)}</p>
      {outputs.length > 0 && (
        <p className="flex flex-wrap justify-center gap-x-6 gap-y-1 font-mono">
          {outputs.map((port, index) => (
            <span key={port.name}>
              {port.name} = {formatNumber(values[index] ?? 0, port.width, base)}
            </span>
          ))}
        </p>
      )}
      {report && report.proven.length > 0 && (
        <div className="flex max-w-md flex-col gap-1 text-sm text-board-muted">
          <p>Diese Chips hat der Optimierer als bekannte Rechnung erkannt und ersetzt:</p>
          <p>{report.proven.map(([name, count]) => `${count}× ${name}`).join(", ")}</p>
        </div>
      )}
    </div>
  );
}
