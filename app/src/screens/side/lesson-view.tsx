import { ArrowLeft, ArrowRight, CircleCheck, RotateCcw } from "lucide-react";

import type { TestResult } from "../../requests/types";
import { useConfirmStore } from "../../store/confirm-store";
import { useLessonStore, type Verdict } from "../../store/lesson-store";
import { useUiStore } from "../../store/ui-store";
import { Button, IconButton } from "../../ui/button";
import { MarkdownText } from "../../ui/markdown-text";
import { Appear } from "../../ui/motion/appear";
import { Notice } from "../../ui/notice";

/** Eine Aufgabe: Text lesen, daneben bauen, prüfen lassen. */
export function LessonView() {
  const lessons = useLessonStore((s) => s.lessons);
  const current = useLessonStore((s) => s.current);
  const verdict = useLessonStore((s) => s.verdict);
  const judging = useLessonStore((s) => s.judging);
  const { open, leave, judge, showSolution, restart } = useLessonStore.getState();
  const index = lessons.findIndex((lesson) => lesson.id === current);
  const lesson = lessons[index];
  const next = lessons[index + 1];
  if (!lesson) return null;

  const ask = async (title: string, confirmLabel: string, action: () => boolean) => {
    const description = "Was du in dieser Datei geschrieben hast, wird ersetzt. Mit Rückgängig im Editor kommst du zurück.";
    if (await useConfirmStore.getState().confirm({ title, description, confirmLabel, tone: "normal" })) action();
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 items-center gap-1 border-b border-border p-1">
        <IconButton icon={ArrowLeft} label="Alle Aufgaben" onClick={leave} />
        <span className="min-w-0 flex-1 truncate text-sm text-muted">
          Aufgabe {index + 1} von {lessons.length}, {lesson.chapter}
        </span>
        <IconButton icon={RotateCcw} label="Aufgabe neu beginnen" onClick={() => void ask("Neu beginnen?", "Neu beginnen", restart)} />
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto p-4" key={lesson.id}>
        <MarkdownText text={lesson.text} />
      </div>
      <div className="flex max-h-[55%] shrink-0 flex-col gap-3 overflow-y-auto border-t border-border p-3">
        {verdict && (
          <Appear key={JSON.stringify(verdict).length}>
            <VerdictView verdict={verdict} />
          </Appear>
        )}
        <div className="flex flex-wrap items-center justify-between gap-2">
          <Button variant="ghost" onClick={() => void ask("Lösung ansehen?", "Lösung zeigen", showSolution)}>
            Lösung ansehen
          </Button>
          {verdict?.passed && next ? (
            <Button variant="primary" icon={ArrowRight} onClick={() => void open(next.id)}>
              Nächste Aufgabe
            </Button>
          ) : (
            <Button variant="primary" icon={CircleCheck} disabled={judging} onClick={() => void judge()}>
              Prüfen
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}

const PART_NAMES: Record<string, string> = {
  nicht: "Nicht (~)",
  und: "Und (&)",
  oder: "Oder (|)",
  xor: "Entweder-oder (^)",
  nand: "nand",
  nor: "nor",
  rechnen: "Rechenzeichen (+ - *)",
  schieben: "Schieben (<< >>)",
  vergleichen: "Vergleiche (== <)",
  wahl: "Auswahl (? : oder match)",
  register: "Register (reg)",
  speicher: "Speicher (mem)",
};

function VerdictView({ verdict }: { verdict: Verdict }) {
  const jumpTo = useUiStore((s) => s.jumpTo);
  if (verdict.passed) return <Notice tone="success" title="Richtig! Alle Zeilen der Prüfung stimmen." />;
  const [problem] = verdict.diagnostics;
  if (problem) {
    const span = problem.span;
    return (
      <Notice
        tone="danger"
        title={problem.message}
        action={span && span.file !== "pruefung.chip" && <Button onClick={() => jumpTo(span)}>Zeigen</Button>}
      >
        {problem.hint && <p>{problem.hint}</p>}
      </Notice>
    );
  }
  if (verdict.forbidden.length > 0) {
    return (
      <Notice tone="warning" title="Fast! Diese Bauteile sind in der Aufgabe nicht erlaubt:">
        <p>{verdict.forbidden.map((part) => PART_NAMES[part] ?? part).join(", ")}</p>
      </Notice>
    );
  }
  const failed = verdict.tests.find((test) => !test.passed);
  return failed ? <FailedRow test={failed} /> : <Notice tone="warning" title="Die Prüfung enthält noch keine Zeilen." />;
}

/** Die erste falsche Zeile reicht: ein Fehler nach dem anderen. */
function FailedRow({ test }: { test: TestResult }) {
  if (test.problem)
    return (
      <Notice tone="danger" title={test.problem.message}>
        {test.problem.hint && <p>{test.problem.hint}</p>}
      </Notice>
    );
  const at = test.rows.findIndex((row) => !row.ok);
  const row = test.rows[at];
  if (!row) return null;
  const right = test.rows.filter((r) => r.ok).length;
  const given = test.inputs.map((name, index) => `${name} = ${row.inputs[index]}`).join(", ");
  return (
    <Notice tone="danger" title={`${right} von ${test.rows.length} Zeilen stimmen.`}>
      <p>{test.clocked ? `Im ${at + 1}. Takt${given ? ` mit ${given}` : ""}:` : `Bei ${given}:`}</p>
      <ul className="flex flex-col">
        {test.outputs.map((name, index) => {
          const expected = row.expected[index] ?? null;
          if (expected === null || expected === row.got[index]) return null;
          return (
            <li key={name}>
              <strong>{name}</strong> soll {expected} sein, ist aber {row.got[index]}.
            </li>
          );
        })}
      </ul>
    </Notice>
  );
}
