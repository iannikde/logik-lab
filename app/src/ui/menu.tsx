import * as Radix from "@radix-ui/react-dropdown-menu";
import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";

import { cx } from "./cx";
import { Icon } from "./icon";

export type MenuItem =
  | { kind?: "item"; label: string; icon?: LucideIcon; shortcut?: string; danger?: boolean; disabled?: boolean; onSelect: () => void }
  | { kind: "line" };

type MenuProps = { trigger: ReactNode; items: MenuItem[]; align?: "start" | "end" };

export function Menu({ trigger, items, align = "start" }: MenuProps) {
  return (
    <Radix.Root>
      <Radix.Trigger asChild>{trigger}</Radix.Trigger>
      <Radix.Portal>
        <Radix.Content
          align={align}
          sideOffset={4}
          collisionPadding={8}
          className="z-50 flex max-h-(--radix-dropdown-menu-content-available-height) min-w-56 flex-col overflow-y-auto rounded-md border border-border bg-surface p-1 text-foreground shadow-float"
        >
          {items.map((item, index) =>
            item.kind === "line" ? (
              <Radix.Separator key={index} className="my-1 h-px shrink-0 bg-border" />
            ) : (
              <Radix.Item
                key={index}
                disabled={item.disabled}
                onSelect={item.onSelect}
                className={cx(
                  "flex min-h-11 cursor-default items-center gap-3 rounded-sm px-2 text-sm outline-none data-disabled:opacity-45 data-highlighted:bg-surface-strong pointer-fine:min-h-8",
                  item.danger && "text-danger",
                )}
              >
                {item.icon && <Icon icon={item.icon} />}
                <span className="flex-1">{item.label}</span>
                {item.shortcut && <span className="text-xs text-muted">{item.shortcut}</span>}
              </Radix.Item>
            ),
          )}
        </Radix.Content>
      </Radix.Portal>
    </Radix.Root>
  );
}
