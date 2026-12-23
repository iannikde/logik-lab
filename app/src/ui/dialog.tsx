import * as Alert from "@radix-ui/react-alert-dialog";
import * as Radix from "@radix-ui/react-dialog";
import { X } from "lucide-react";
import type { ReactNode } from "react";

import { Button, IconButton } from "./button";
import { cx } from "./cx";

const overlay = "fixed inset-0 z-40 bg-overlay";
const panel =
  "fixed top-1/2 left-1/2 z-50 flex max-h-[min(44rem,92dvh)] w-[calc(100vw-2rem)] -translate-x-1/2 -translate-y-1/2 flex-col rounded-lg bg-surface text-foreground shadow-float";

type DialogProps = { open: boolean; title: string; wide?: boolean; onClose: () => void; children: ReactNode };

export function Dialog({ open, title, wide, onClose, children }: DialogProps) {
  return (
    <Radix.Root open={open} onOpenChange={(next) => !next && onClose()}>
      <Radix.Portal>
        <Radix.Overlay className={overlay} />
        <Radix.Content aria-describedby={undefined} className={cx(panel, wide ? "max-w-3xl" : "max-w-md")}>
          <header className="flex items-center justify-between gap-4 border-b border-border py-2 pr-2 pl-5">
            <Radix.Title className="text-lg font-semibold">{title}</Radix.Title>
            <Radix.Close asChild>
              <IconButton icon={X} label="Schließen" />
            </Radix.Close>
          </header>
          <div className="flex min-h-0 flex-col gap-4 overflow-y-auto p-5">{children}</div>
        </Radix.Content>
      </Radix.Portal>
    </Radix.Root>
  );
}

type ConfirmProps = {
  open: boolean;
  title: string;
  description: string;
  confirmLabel: string;
  danger: boolean;
  onAnswer: (yes: boolean) => void;
};

export function ConfirmDialog({ open, title, description, confirmLabel, danger, onAnswer }: ConfirmProps) {
  return (
    <Alert.Root open={open} onOpenChange={(next) => !next && onAnswer(false)}>
      <Alert.Portal>
        <Alert.Overlay className={overlay} />
        <Alert.Content className={cx(panel, "max-w-md gap-2 p-5")}>
          <Alert.Title className="text-lg font-semibold">{title}</Alert.Title>
          <Alert.Description className="text-muted">{description}</Alert.Description>
          <div className="mt-4 flex justify-end gap-2">
            <Alert.Cancel asChild>
              <Button>Abbrechen</Button>
            </Alert.Cancel>
            <Alert.Action asChild>
              <Button variant={danger ? "danger" : "primary"} onClick={() => onAnswer(true)}>
                {confirmLabel}
              </Button>
            </Alert.Action>
          </div>
        </Alert.Content>
      </Alert.Portal>
    </Alert.Root>
  );
}
