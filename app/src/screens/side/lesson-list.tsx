import { Check } from "lucide-react";

import type { Lesson } from "../../requests/library";
import { useLessonStore } from "../../store/lesson-store";
import { useUiStore } from "../../store/ui-store";
import { cx } from "../../ui/cx";
import { Icon } from "../../ui/icon";

/** Alle Aufgaben, nach Kapiteln geordnet. Jede ist jederzeit offen. */
export function LessonList() {
  const lessons = useLessonStore((s) => s.lessons);
  const solved = useLessonStore((s) => s.solved);
  const open = useLessonStore((s) => s.open);
  const { setSideWidth, sideWidth } = useUiStore.getState();
  const next = lessons.find((lesson) => !solved.includes(lesson.id))?.id;
  const chapters = new Map<string, Lesson[]>();
  for (const lesson of lessons) chapters.set(lesson.chapter, [...(chapters.get(lesson.chapter) ?? []), lesson]);

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-2 py-4">
      <p className="px-2 text-muted">
        {solved.length === 0 ? "Vom ersten Schalter bis zum eigenen Prozessor." : `${solved.length} von ${lessons.length} Aufgaben gelöst.`}
      </p>
      {[...chapters].map(([chapter, entries]) => (
        <section key={chapter} className="flex flex-col">
          <h3 className="flex items-baseline justify-between gap-2 px-2 pb-1 font-semibold">
            {chapter}
            <span className="text-xs font-normal text-muted">{entries[0]?.level}</span>
          </h3>
          {entries.map((lesson) => {
            const done = solved.includes(lesson.id);
            return (
              <button
                key={lesson.id}
                type="button"
                onClick={() => {
                  setSideWidth(Math.max(sideWidth, 360));
                  void open(lesson.id);
                }}
                className={cx(
                  "flex min-h-11 items-center gap-3 rounded-md px-2 text-left hover:bg-surface-muted pointer-fine:min-h-9",
                  lesson.id === next && "bg-surface-strong font-semibold",
                )}
              >
                <span
                  className={cx(
                    "flex size-5 shrink-0 items-center justify-center rounded-full border-2",
                    done ? "border-board-on bg-board-on text-board-on-foreground" : "border-border-control",
                  )}
                >
                  {done && <Icon icon={Check} size={12} />}
                </span>
                <span className="min-w-0 flex-1">{lesson.title}</span>
                {done && <span className="sr-only">gelöst</span>}
              </button>
            );
          })}
        </section>
      ))}
    </div>
  );
}
