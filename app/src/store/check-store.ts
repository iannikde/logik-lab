import { create } from "zustand";

import { assembleFile, checkProject, runTests } from "../requests/core";
import type { ChipInfo, Diagnostic, Files, Listing, TestResult } from "../requests/types";

export type CheckState = {
  /** Zählt mit jeder fertigen Prüfung hoch. Andere Stores richten sich danach. */
  version: number;
  diagnostics: Diagnostic[];
  chips: ChipInfo[];
  tests: TestResult[];
  /** Übersetztes Programm der gezeigten `.asm`-Datei. */
  listing: Listing | null;
  error: string | null;
  check(files: Files): Promise<boolean>;
  assemble(path: string | null): Promise<boolean>;
};

export const useCheckStore = create<CheckState>()((set) => {
  let latest = 0;
  return {
    version: 0,
    diagnostics: [],
    chips: [],
    tests: [],
    listing: null,
    error: null,

    check: async (files) => {
      const mine = ++latest;
      const [report, error] = await checkProject(files);
      if (mine !== latest) return false;
      if (error !== null) {
        set({ error });
        return false;
      }
      set((s) => ({ ...report, tests: s.tests, error: null, version: s.version + 1 }));
      const [tests] = report.tests > 0 ? await runTests() : [[], null];
      if (mine === latest) set({ tests: tests ?? [] });
      return true;
    },

    assemble: async (path) => {
      if (!path?.endsWith(".asm")) {
        set({ listing: null });
        return true;
      }
      const [listing] = await assembleFile(path);
      set({ listing });
      return listing !== null;
    },
  };
});

export const errorsOf = (diagnostics: Diagnostic[]) => diagnostics.filter((d) => d.severity === "error");
