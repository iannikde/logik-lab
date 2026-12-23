import type { LucideIcon } from "lucide-react";

import { cx } from "./cx";
import { Icon } from "./icon";

export type Tab<T extends string> = { id: T; label: string; icon?: LucideIcon; hidden?: boolean };

type TabBarProps<T extends string> = {
  label: string;
  tabs: Tab<T>[];
  active: T;
  tone?: "surface" | "board" | "frame";
  className?: string;
  onSelect: (id: T) => void;
};

const tones = {
  surface: "text-muted hover:text-foreground aria-pressed:text-foreground aria-pressed:border-action",
  board: "text-board-muted hover:text-board-print aria-pressed:text-board-print aria-pressed:border-board-print",
  frame: "text-frame-muted hover:text-frame-foreground aria-pressed:text-frame-foreground aria-pressed:border-frame-foreground",
};

/** Umschalter zwischen Ansichten derselben Fläche. */
export function TabBar<T extends string>({ label, tabs, active, tone = "surface", className, onSelect }: TabBarProps<T>) {
  return (
    <div role="group" aria-label={label} className={cx("flex shrink-0 gap-1 overflow-x-auto", className)}>
      {tabs
        .filter((tab) => !tab.hidden)
        .map((tab) => (
          <button
            key={tab.id}
            type="button"
            aria-pressed={tab.id === active}
            onClick={() => onSelect(tab.id)}
            className={cx(
              "flex min-h-11 items-center gap-2 border-b-2 border-transparent px-3 text-sm font-medium whitespace-nowrap transition-colors pointer-fine:min-h-10",
              tones[tone],
            )}
          >
            {tab.icon && <Icon icon={tab.icon} />}
            {tab.label}
          </button>
        ))}
    </div>
  );
}
