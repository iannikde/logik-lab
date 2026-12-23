import { type ComponentProps, type ReactNode, useId } from "react";

import { cx } from "./cx";

export function Input({ className, ...rest }: ComponentProps<"input">) {
  return (
    <input
      autoComplete="off"
      spellCheck={false}
      className={cx(
        "min-h-11 min-w-0 rounded-sm border border-border-control bg-surface px-3 text-base text-foreground placeholder:text-muted aria-invalid:border-danger pointer-fine:min-h-9 pointer-fine:text-sm",
        className,
      )}
      {...rest}
    />
  );
}

type Wiring = { id: string; "aria-describedby": string | undefined; "aria-invalid": boolean };
type FieldProps = { label: string; error?: string | null; input: (wiring: Wiring) => ReactNode };

export function Field({ label, error, input }: FieldProps) {
  const id = useId();
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="text-sm font-medium">
        {label}
      </label>
      {input({ id, "aria-describedby": error ? `${id}-error` : undefined, "aria-invalid": Boolean(error) })}
      {error && (
        <p id={`${id}-error`} className="text-sm text-danger">
          {error}
        </p>
      )}
    </div>
  );
}
