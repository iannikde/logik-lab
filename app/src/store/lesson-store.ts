import { create } from "zustand";

import { judgeTask } from "../requests/core";
import { type Lesson, loadLessons } from "../requests/library";
import type { Files, Judgement } from "../requests/types";
import { useProjectStore } from "./project-store";

/** Alle Lösungen liegen als normale Dateien in diesem Projekt und lassen sich teilen. */
export const LESSON_PROJECT = "Lernpfad";
const PROGRESS_FILE = "fortschritt.json";
const EXAM_FILE = "pruefung.chip";

export type Verdict = Judgement & { forbidden: string[] };

type LessonState = {
  lessons: Lesson[];
  current: string | null;
  solved: string[];
  verdict: Verdict | null;
  judging: boolean;
  error: string | null;
  load(): Promise<boolean>;
  open(id: string): Promise<boolean>;
  leave(): void;
  judge(): Promise<boolean>;
  showSolution(): boolean;
  restart(): boolean;
};

const chipFile = (lesson: Lesson) => `${lesson.file}.chip`;

export const readProgress = (files: Files): string[] => {
  try {
    const { geloest } = JSON.parse(files[PROGRESS_FILE] ?? "{}") as { geloest?: unknown };
    return Array.isArray(geloest) ? geloest.filter((id) => typeof id === "string") : [];
  } catch {
    return [];
  }
};

export const useLessonStore = create<LessonState>()((set, get) => {
  const find = (id: string | null) => get().lessons.find((lesson) => lesson.id === id);
  const project = useProjectStore.getState;

  /** Fehlt ein früherer Chip, springt die Musterlösung ein, damit niemand feststeckt. */
  const provide = async (lesson: Lesson): Promise<boolean> => {
    for (const id of lesson.needs) {
      const needed = get().lessons.find((l) => l.file === id);
      if (!needed) continue;
      if (!(await provide(needed))) return false;
      if (chipFile(needed) in project().files) continue;
      const text = `// Musterlösung aus „${needed.title}“. Du kannst sie jederzeit durch deine eigene ersetzen.\n${needed.solution}`;
      if (!(await project().createFile("", chipFile(needed), text))) return false;
    }
    return true;
  };

  return {
    lessons: [],
    current: null,
    solved: [],
    verdict: null,
    judging: false,
    error: null,

    load: async () => {
      set({ lessons: await loadLessons() });
      return true;
    },

    open: async (id) => {
      const lesson = find(id);
      if (!lesson) return false;
      if (
        project().project?.name !== LESSON_PROJECT &&
        !(await project().openNamed(LESSON_PROJECT, { [chipFile(lesson)]: lesson.start }))
      ) {
        set({ error: project().error });
        return false;
      }
      if (!(await provide(lesson))) return false;
      if (!(chipFile(lesson) in project().files) && !(await project().createFile("", chipFile(lesson), lesson.start))) return false;
      useProjectStore.setState({ tabs: [chipFile(lesson)], active: chipFile(lesson) });
      set({ current: id, verdict: null, error: null, solved: readProgress(project().files) });
      return true;
    },

    leave: () => set({ current: null, verdict: null }),

    judge: async () => {
      const lesson = find(get().current);
      if (!lesson) return false;
      const own = project().files;
      const files: Files = Object.fromEntries(Object.entries(own).filter(([path]) => path.endsWith(".chip")));
      set({ judging: true });
      const [judgement, error] = await judgeTask({ ...neededFiles(files, chipFile(lesson)), [EXAM_FILE]: lesson.exam }, EXAM_FILE);
      if (error !== null) {
        set({ judging: false, error });
        return false;
      }
      const forbidden = lesson.allowed.length > 0 ? judgement.parts.filter((part) => !lesson.allowed.includes(part)) : [];
      const passed = judgement.passed && forbidden.length === 0;
      set({ judging: false, error: null, verdict: { ...judgement, passed, forbidden } });
      if (passed && !get().solved.includes(lesson.id)) {
        const solved = [...get().solved, lesson.id];
        set({ solved });
        const text = `${JSON.stringify({ geloest: solved }, null, 2)}\n`;
        if (PROGRESS_FILE in own) {
          project().edit(PROGRESS_FILE, text);
        } else {
          const { tabs, active } = project();
          await project().createFile("", PROGRESS_FILE, text);
          useProjectStore.setState({ tabs, active });
        }
      }
      return passed;
    },

    showSolution: () => {
      const lesson = find(get().current);
      if (!lesson) return false;
      project().edit(chipFile(lesson), lesson.solution);
      set({ verdict: null });
      return true;
    },

    restart: () => {
      const lesson = find(get().current);
      if (!lesson) return false;
      project().edit(chipFile(lesson), lesson.start);
      set({ verdict: null });
      return true;
    },
  };
});

/** Nur die Aufgabe und was sie einbindet. Fehler in anderen Aufgaben sollen hier nicht stören. */
export function neededFiles(files: Files, start: string): Files {
  const needed: Files = {};
  const visit = (path: string) => {
    const text = files[path];
    if (text === undefined || path in needed) return;
    needed[path] = text;
    for (const found of text.matchAll(/^[ \t]*import[ \t]+"([^"\n]+)"/gm)) visit(`${(found[1] ?? "").replace(/\.chip$/, "")}.chip`);
  };
  visit(start);
  return needed;
}
