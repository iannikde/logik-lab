import { CircleCheck, CircleX, TriangleAlert } from "lucide-react";
import type { ReactNode } from "react";

import { cx } from "./cx";
import { Icon } from "./icon";

const tones = {
  danger: { box: "bg-danger-soft", text: "text-danger", icon: CircleX },
  warning: { box: "bg-warning-soft", text: "text-warning", icon: TriangleAlert },
  success: { box: "bg-success-soft", text: "text-success", icon: CircleCheck },
};

type NoticeProps = { tone: keyof typeof tones; title: string; children?: ReactNode; action?: ReactNode; className?: string };

export function Notice({ tone, title, children, action, className }: NoticeProps) {
  const look = tones[tone];
  return (
    <div className={cx("flex items-start gap-3 rounded-md px-3 py-2 text-sm text-foreground", look.box, className)}>
      <Icon icon={look.icon} className={cx("mt-0.5 shrink-0", look.text)} />
      <div className="flex min-w-0 flex-1 flex-col gap-1">
        <p className="font-semibold">{title}</p>
        {children}
      </div>
      {action}
    </div>
  );
}
