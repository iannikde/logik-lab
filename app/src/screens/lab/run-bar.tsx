import { ChevronsRight, Pause, Play, RotateCcw, StepForward, Zap } from "lucide-react";

import { useCheckStore } from "../../store/check-store";
import { SPEEDS, useLabStore } from "../../store/lab-store";
import { formatSpeed, groupDigits } from "../../store/numbers";
import { Button, IconButton } from "../../ui/button";
import { Notice } from "../../ui/notice";

const select =
  "min-h-11 min-w-0 rounded-md border border-board-off bg-board-part px-2 text-sm font-medium text-board-print pointer-fine:min-h-8";

/** Womit man den Chip laufen lässt: ein Takt, Zeitlupe oder Volldampf. */
export function RunBar() {
  const chips = useCheckStore((s) => s.chips);
  const chip = useLabStore((s) => s.chip);
  const mode = useLabStore((s) => s.mode);
  const speed = useLabStore((s) => s.speed);
  const gateByGate = useLabStore((s) => s.gateByGate);
  const clocked = useLabStore((s) => s.opened?.clocked ?? false);
  const loop = useLabStore((s) => s.opened?.loop);
  const ready = useLabStore((s) => s.sim !== null);
  const oscillates = useLabStore((s) => s.sim?.oscillates ?? false);
  const error = useLabStore((s) => s.error);
  const { show, step, play, stop, runFast, reset, setSpeed, toggleGateByGate } = useLabStore.getState();
  const running = mode !== "still";
  // Ohne Takt gibt es nichts zu starten: Die Schaltung antwortet sofort.
  const canRun = clocked || gateByGate;
  const fast = mode === "fast" || mode === "starting";

  return (
    <header className="flex shrink-0 flex-col gap-2 p-3">
      <div className="flex flex-wrap items-center gap-2">
        <select
          aria-label="Gezeigter Chip"
          className={`${select} max-w-52`}
          value={chip ? `${chip.file}#${chip.name}` : ""}
          onChange={(event) => {
            const [file = "", name = ""] = event.target.value.split("#");
            void show(file, name);
          }}
        >
          {chips.map(({ file, name }) => (
            <option key={`${file}#${name}`} value={`${file}#${name}`}>
              {name}
            </option>
          ))}
        </select>
        <div className="flex flex-1 flex-wrap items-center justify-end gap-1">
          {running ? (
            <Button
              variant="board"
              icon={Pause}
              onClick={() => void stop()}
              disabled={mode === "starting"}
              className="border border-board-on"
            >
              Anhalten
            </Button>
          ) : canRun ? (
            <>
              <Button variant="board" icon={gateByGate ? ChevronsRight : StepForward} disabled={!ready} onClick={() => void step()}>
                {gateByGate ? "Ein Gatter" : "Ein Takt"}
              </Button>
              <Button variant="board" icon={Play} disabled={!ready} onClick={play}>
                Zeitlupe
              </Button>
              {clocked && (
                <Button variant="live" icon={Zap} disabled={!ready} onClick={() => void runFast()}>
                  Volldampf
                </Button>
              )}
            </>
          ) : null}
          <IconButton variant="board" icon={RotateCcw} label="Zurück zum Anfang" disabled={!ready} onClick={() => void reset()} />
        </div>
      </div>
      <div className="flex min-h-8 flex-wrap items-center justify-between gap-x-4 gap-y-1 text-sm text-board-muted">
        {fast ? (
          <SpeedReport />
        ) : (
          <>
            <label className="flex min-h-11 items-center gap-2 pointer-fine:min-h-8">
              <input type="checkbox" checked={gateByGate} onChange={() => void toggleGateByGate()} className="size-4 accent-board-on" />
              Gatter für Gatter
            </label>
            {canRun && (
              <label className="flex items-center gap-2">
                Tempo
                <select
                  aria-label="Tempo der Zeitlupe"
                  className={select}
                  value={speed}
                  onChange={(event) => setSpeed(Number(event.target.value))}
                >
                  {SPEEDS.map((value) => (
                    <option key={value} value={value}>
                      {groupDigits(value)} pro Sekunde
                    </option>
                  ))}
                </select>
              </label>
            )}
            {clocked && <TickCount />}
          </>
        )}
      </div>
      {error && <Notice tone="danger" title={error} />}
      {oscillates && (
        <Notice tone="warning" title="Die Schaltung kommt nicht zur Ruhe.">
          <p>Eine Leitung führt auf sich selbst zurück und schaltet sich dabei immer wieder um.</p>
        </Notice>
      )}
      {loop && !oscillates && (
        <Notice tone="warning" title={loop.message}>
          {loop.hint && <p>{loop.hint}</p>}
        </Notice>
      )}
    </header>
  );
}

function TickCount() {
  const ticks = useLabStore((s) => s.sim?.ticks ?? 0);
  return <span className="font-mono tabular-nums">Takt {groupDigits(ticks)}</span>;
}

/** Was der Optimierer geschafft hat und wie schnell es gerade läuft. */
function SpeedReport() {
  const perSecond = useLabStore((s) => s.perSecond);
  const report = useLabStore((s) => s.report);
  return (
    <>
      <strong className="text-base font-semibold text-board-on tabular-nums">
        {perSecond > 0 ? formatSpeed(perSecond) : "Läuft an …"}
      </strong>
      {report && (
        <span>
          Aus {groupDigits(report.gatesBefore)} Bauteilen wurden {groupDigits(report.gatesAfter)}
        </span>
      )}
    </>
  );
}
