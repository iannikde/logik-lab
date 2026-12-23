import type { LucideIcon } from "lucide-react";

type IconProps = { icon: LucideIcon; size?: number; className?: string };

/** Symbole sind Zierde: Die Bedeutung steht immer auch als Text oder Beschriftung da. */
export function Icon({ icon: Symbol, size = 16, className }: IconProps) {
  return <Symbol size={size} strokeWidth={1.75} className={className} aria-hidden />;
}
