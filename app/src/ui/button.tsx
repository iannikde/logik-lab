import type { LucideIcon } from "lucide-react";
import type { ComponentProps, ReactNode } from "react";

import { cx } from "./cx";
import { Icon } from "./icon";

type Variant = "primary" | "secondary" | "ghost" | "danger" | "frame" | "board" | "live";

const variants: Record<Variant, string> = {
  primary: "bg-action text-action-foreground hover:brightness-110",
  secondary: "border border-border-control bg-surface text-foreground hover:bg-surface-muted",
  ghost: "text-foreground hover:bg-surface-strong",
  danger: "bg-danger text-surface hover:brightness-110",
  frame: "text-frame-foreground hover:bg-frame-strong aria-pressed:bg-frame-strong",
  board: "text-board-print hover:bg-board-part aria-pressed:bg-board-on aria-pressed:text-board-on-foreground",
  live: "bg-board-on text-board-on-foreground hover:brightness-105",
};

/** Mit dem Finger 44 px, mit der Maus kompakter. */
const base =
  "inline-flex min-h-11 shrink-0 items-center justify-center gap-2 rounded-md font-medium whitespace-nowrap transition-colors select-none disabled:pointer-events-none disabled:opacity-45 pointer-fine:min-h-8";

type ButtonProps = ComponentProps<"button"> & { variant?: Variant; icon?: LucideIcon; children: ReactNode };

export function Button({ variant = "secondary", icon, children, className, ...rest }: ButtonProps) {
  return (
    <button type="button" className={cx(base, "px-3 text-sm", variants[variant], className)} {...rest}>
      {icon && <Icon icon={icon} />}
      {children}
    </button>
  );
}

type IconButtonProps = Omit<ComponentProps<"button">, "children"> & { variant?: Variant; icon: LucideIcon; label: string };

export function IconButton({ variant = "ghost", icon, label, className, ...rest }: IconButtonProps) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      className={cx(base, "min-w-11 pointer-fine:min-w-8", variants[variant], className)}
      {...rest}
    >
      <Icon icon={icon} />
    </button>
  );
}
