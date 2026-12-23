import { ArrowRight, Trash2 } from "lucide-react";

import { type ProjectRef, storage } from "../requests/storage";
import { type Question, useConfirmStore } from "../store/confirm-store";
import { LESSON_PROJECT, useLessonStore } from "../store/lesson-store";
import { useProjectStore } from "../store/project-store";
import { useUiStore } from "../store/ui-store";
import { Button, IconButton } from "../ui/button";
import { PlanView } from "./lab/plan-view";

/** Erster Eindruck: eine Schaltung, die man sofort anfassen kann, daneben die Wege hinein. */
export function StartScreen() {
  const examples = useProjectStore((s) => s.examples);
  const projects = useProjectStore((s) => s.projects);
  const lessons = useLessonStore((s) => s.lessons);
  const { openExample } = useProjectStore.getState();
  const { setSheet, setSide } = useUiStore.getState();
  const started = projects.some((project) => project.name === LESSON_PROJECT);

  const learn = async () => {
    const first = lessons[0];
    if (!first) return;
    // Erst das Projekt öffnen, dann ist bekannt, was schon gelöst wurde.
    await useLessonStore.getState().open(first.id);
    const { solved, lessons: all, open } = useLessonStore.getState();
    const next = all.find((lesson) => !solved.includes(lesson.id));
    if (next && next.id !== first.id) await open(next.id);
    useUiStore.getState().setSideWidth(360);
    setSide("learn");
  };

  return (
    <main className="flex min-h-0 flex-1 flex-col overflow-y-auto lg:flex-row lg:overflow-hidden">
      <section
        aria-label="Zum Ausprobieren"
        className="on-board flex min-h-[34rem] flex-col bg-board text-board-print lg:min-h-0 lg:flex-1"
      >
        <div className="flex flex-col gap-2 px-5 pt-8 lg:pt-12">
          <h1 className="max-w-xl text-2xl font-bold text-balance">Baue deinen eigenen Computer, Gatter für Gatter</h1>
          <p className="max-w-md text-lg text-board-muted">
            Tippe auf a und b. Gelbe Leitungen führen Strom, und die Schaltung rechnet a + b.
          </p>
        </div>
        <PlanView />
      </section>
      <section aria-label="Loslegen" className="flex flex-col gap-8 px-6 py-8 lg:w-[30rem] lg:overflow-y-auto lg:px-10 lg:py-14">
        <div className="flex flex-col items-start gap-3">
          <h2 className="text-xl font-semibold">Lernpfad</h2>
          <p className="text-base text-muted">
            {lessons.length} Aufgaben, von zwei Schaltern in Klasse 6 bis zu Prozessor und Grafikkarte.
          </p>
          <Button
            variant="primary"
            icon={ArrowRight}
            disabled={lessons.length === 0}
            onClick={() => void learn()}
            className="px-5 text-base pointer-fine:min-h-11"
          >
            {started ? "Weiter lernen" : "Mit der ersten Aufgabe anfangen"}
          </Button>
        </div>
        <div className="flex flex-col gap-1">
          <div className="flex items-center justify-between gap-2 pb-1">
            <h2 className="text-xl font-semibold">Eigene Projekte</h2>
            <Button onClick={() => setSheet("new-project")}>Neues Projekt</Button>
          </div>
          {projects.length === 0 ? <p className="text-muted">Hier stehen später deine Projekte.</p> : <ProjectList limit={4} />}
        </div>
        <div className="flex flex-col gap-1">
          <h2 className="pb-1 text-xl font-semibold">Beispiele</h2>
          {examples.map((example) => (
            <button
              key={example.id}
              type="button"
              onClick={() => void openExample(example.id)}
              className="-mx-3 flex flex-col gap-0.5 rounded-md px-3 py-2 text-left hover:bg-surface-strong"
            >
              <span className="flex items-baseline justify-between gap-3">
                <strong className="text-base">{example.name}</strong>
                <span className="shrink-0 text-xs text-muted">{example.level}</span>
              </span>
              <span className="text-muted">{example.description}</span>
            </button>
          ))}
        </div>
      </section>
    </main>
  );
}

const ago = new Intl.DateTimeFormat("de-DE", { dateStyle: "medium", timeStyle: "short" });

function removeQuestion(project: ProjectRef): Question {
  if (project.linked) {
    return {
      title: `„${project.name}“ aus der Liste nehmen?`,
      description: "Der Ordner und alle Dateien bleiben auf dem Rechner.",
      confirmLabel: "Aus der Liste nehmen",
      tone: "normal",
    };
  }
  const isDisk = storage().kind === "disk";
  return {
    title: `„${project.name}“ löschen?`,
    description: isDisk
      ? "Der Projektordner kommt mit allen Dateien in den Papierkorb."
      : "Das ganze Projekt mit allen Dateien wird endgültig gelöscht.",
    confirmLabel: "Löschen",
    tone: "danger",
  };
}

/** Eigene Projekte, das zuletzt geänderte oben. */
export function ProjectList({ limit, onOpened }: { limit?: number; onOpened?: () => void }) {
  const projects = useProjectStore((s) => s.projects);
  const { openProject, removeProject } = useProjectStore.getState();
  return (
    <ul className="flex flex-col">
      {projects.slice(0, limit).map((project) => (
        <li key={project.id} className="-mx-3 flex items-center rounded-md pr-1 hover:bg-surface-strong">
          <button
            type="button"
            title={project.place}
            onClick={async () => {
              if (await openProject(project)) onOpened?.();
            }}
            className="flex min-h-11 min-w-0 flex-1 items-center justify-between gap-3 px-3 text-left"
          >
            <strong className="truncate text-base">{project.name}</strong>
            <span className="shrink-0 text-xs text-muted">{ago.format(project.changedAt)}</span>
          </button>
          <IconButton
            icon={Trash2}
            label={project.linked ? `${project.name} aus der Liste nehmen` : `${project.name} löschen`}
            onClick={async () => {
              const sure = await useConfirmStore.getState().confirm(removeQuestion(project));
              if (sure) await removeProject(project);
            }}
          />
        </li>
      ))}
    </ul>
  );
}
