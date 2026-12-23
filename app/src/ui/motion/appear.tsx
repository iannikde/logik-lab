import { motion, useReducedMotion } from "motion/react";
import type { ReactNode } from "react";

import { motionTokens } from "../../tokens/motion";

/** Lässt etwas Neues kurz aufsteigen, damit man es bemerkt. */
export function Appear({ children }: { children: ReactNode }) {
  const still = useReducedMotion();
  return (
    <motion.div initial={{ opacity: 0, y: still ? 0 : 8 }} animate={{ opacity: 1, y: 0 }} transition={motionTokens.normal}>
      {children}
    </motion.div>
  );
}
