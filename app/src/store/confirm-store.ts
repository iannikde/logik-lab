import { create } from "zustand";

export type Question = { title: string; description: string; confirmLabel: string; tone: "danger" | "normal" };

type ConfirmState = {
  question: Question | null;
  confirm(question: Question): Promise<boolean>;
  answer(yes: boolean): void;
};

export const useConfirmStore = create<ConfirmState>()((set) => {
  let resolve: ((yes: boolean) => void) | null = null;
  return {
    question: null,
    confirm: (question) =>
      new Promise((next) => {
        resolve?.(false);
        resolve = next;
        set({ question });
      }),
    answer: (yes) => {
      set({ question: null });
      resolve?.(yes);
      resolve = null;
    },
  };
});
