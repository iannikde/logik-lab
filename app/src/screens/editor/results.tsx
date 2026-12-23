import { ChevronDown, ChevronUp, CircleCheck, CircleX, TriangleAlert } from "lucide-react";

import type { Diagnostic, TestResult } from "../../requests/types";
import { errorsOf, useCheckStore } from "../../store/check-store";
import { fileName } from "../../store/paths";
import { useProjectStore } from "../../store/project-store";
import { useUiStore } from "../../store/ui-store";
import { Button } from "../../ui/button";
import { cx } from "../../ui/cx";
import { Icon } from "../../ui/icon";

/** Meldungen und Wahrheitstabellen, laufend mitgeprüft. */
export function Results() {
  const diagnostics = useCheckStore((s) => s.diagnostics);
  const tests = useCheckStore((s) => s.tests);
  const checked = useCheckStore((s) => s.version > 0);
  const failure = useCheckStore((s) => s.error);
  const chosen = useUiStore((s) => s.resultsOpen);
  const setOpen = useUiStore((s) => s.setResultsOpen);
  const errors = errorsOf(diagnostics).length;
  const passed = tests.filter((test) => test.passed).length;
  const good = errors === 0 && passed === tests.length;
  const open = chosen ?? !good;
  const summary = failure ?? summarize(errors, diagnostics.length - errors, passed, tests.length);
  if (!checked && !failure) return null;

  return (
    <div className="flex max-h-[40%] shrink-0 flex-col border-t border-border">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="flex min-h-11 shrink-0 items-center gap-2 bg-surface-muted px-3 text-left text-sm font-medium pointer-fine:min-h-9"
      >
        <Icon icon={good && !failure ? CircleCheck : CircleX} className={good && !failure ? "text-success" : "text-danger"} />
        <span className="flex-1">{summary}</span>
        <Icon icon={open ? ChevronDown : ChevronUp} className="text-muted" />
      </button>
      {open && (diagnostics.length > 0 || tests.length > 0) && (
        <ul className="flex min-h-0 flex-col overflow-y-auto py-1">
          {diagnostics.map((diagnostic, index) => (
            <DiagnosticRow key={index} diagnostic={diagnostic} />
          ))}
          {tests.map((test, index) => (
            <TestRowView key={index} test={test} />
          ))}
        </ul>
      )}
    </div>
  );
}

function summarize(errors: number, warnings: number, passed: number, tests: number): string {
  const parts: string[] = [];
  if (errors > 0) parts.push(errors === 1 ? "1 Fehler" : `${errors} Fehler`);
  if (warnings > 0) parts.push(warnings === 1 ? "1 Hinweis" : `${warnings} Hinweise`);
  if (tests > 0)
    parts.push(
      passed === tests
        ? `${tests === 1 ? "Die Tabelle stimmt" : `Alle ${tests} Tabellen stimmen`}`
        : `${tests - passed} von ${tests} Tabellen stimmen nicht`,
    );
  return parts.join(", ") || "Keine Fehler";
}

const rowLook = "flex min-h-11 w-full items-start gap-2 px-3 py-1.5 text-left text-sm hover:bg-surface-muted pointer-fine:min-h-8";

function DiagnosticRow({ diagnostic }: { diagnostic: Diagnostic }) {
  const { span, severity, message, hint, fix } = diagnostic;
  const { show, edit } = useProjectStore.getState();
  const go = () => {
    if (!span) return;
    show(span.file);
    useUiStore.getState().jumpTo(span);
  };
  const repair = () => {
    if (span && fix) edit(span.file, fix.insertTop + (useProjectStore.getState().files[span.file] ?? ""));
  };
  return (
    <li className="flex items-center pr-2">
      <button type="button" onClick={go} className={cx(rowLook, "min-w-0 flex-1")}>
        <Icon
          icon={severity === "error" ? CircleX : TriangleAlert}
          className={cx("mt-0.5 shrink-0", severity === "error" ? "text-danger" : "text-warning")}
        />
        <span className="min-w-0 flex-1">
          {message} {hint && <span className="text-muted">{hint}</span>}
        </span>
        {span && <span className="shrink-0 text-muted">{fileName(span.file)}</span>}
      </button>
      {fix && <Button onClick={repair}>{fix.label}</Button>}
    </li>
  );
}

function TestRowView({ test }: { test: TestResult }) {
  const { show } = useProjectStore.getState();
  const wrong = test.rows.find((row) => !row.ok);
  const go = () => {
    const span = wrong?.span ?? test.span;
    if (!span) return;
    show(span.file);
    useUiStore.getState().jumpTo(span);
  };
  return (
    <li>
      <button type="button" onClick={go} className={rowLook}>
        <Icon icon={test.passed ? CircleCheck : CircleX} className={cx("mt-0.5 shrink-0", test.passed ? "text-success" : "text-danger")} />
        <span className="min-w-0 flex-1">
          <span className="font-medium">{test.chip}</span>{" "}
          {test.problem ? (
            test.problem.message
          ) : wrong ? (
            <WrongRow test={test} row={wrong} />
          ) : (
            <span className="text-muted">
              {test.rows.length} {test.rows.length === 1 ? "Zeile stimmt" : "Zeilen stimmen"}
            </span>
          )}
        </span>
      </button>
    </li>
  );
}

function WrongRow({ test, row }: { test: TestResult; row: TestResult["rows"][number] }) {
  const given = test.inputs.map((name, index) => `${name}=${row.inputs[index]}`).join(" ");
  const wrong = test.outputs.flatMap((name, index) => {
    const expected = row.expected[index] ?? null;
    return expected === null || expected === row.got[index] ? [] : [`${name} ist ${row.got[index]} statt ${expected}`];
  });
  return (
    <span className="font-mono">
      {given && `${given}: `}
      {wrong.join(", ")}
    </span>
  );
}
