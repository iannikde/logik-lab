import { create } from "zustand";

import type { Span } from "../requests/types";

export type SideTab = "files" | "learn";
export type LabTab = "plan" | "devices" | "table" | "memory";
export type Sheet = "new-project" | "projects" | "help" | null;

/** Zeile im Dateibaum, die gerade beschriftet wird. */
export type TreeEdit = { kind: "file" | "folder"; parent: string } | { kind: "rename"; path: string };

export type Jump = Span & { count: number };

type UiState = {
  side: SideTab;
  sideOpen: boolean;
  lab: LabTab;
  sheet: Sheet;
  treeEdit: TreeEdit | null;
  /** Stelle, zu der der Editor springen soll. */
  jump: Jump | null;
  /** `null`: von selbst auf, sobald etwas nicht stimmt. */
  resultsOpen: boolean | null;
  /** Bereich, der auf schmalen Bildschirmen zu sehen ist. */
  narrow: "side" | "code" | "lab";
  sideWidth: number;
  labWidth: number;
  zoom: number;
  setSide(side: SideTab): void;
  toggleSide(): void;
  setLab(lab: LabTab): void;
  setSheet(sheet: Sheet): void;
  setTreeEdit(edit: TreeEdit | null): void;
  jumpTo(span: Span): void;
  setResultsOpen(open: boolean): void;
  setNarrow(narrow: UiState["narrow"]): void;
  setSideWidth(width: number): void;
  setLabWidth(width: number): void;
  setZoom(zoom: number): void;
};

const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

export const useUiStore = create<UiState>()((set) => ({
  side: "files",
  sideOpen: true,
  lab: "plan",
  sheet: null,
  treeEdit: null,
  jump: null,
  resultsOpen: null,
  narrow: "code",
  sideWidth: 264,
  labWidth: 640,
  zoom: 1,
  setSide: (side) => set({ side, sideOpen: true, narrow: "side" }),
  toggleSide: () => set((s) => ({ sideOpen: !s.sideOpen })),
  setLab: (lab) => set({ lab }),
  setSheet: (sheet) => set({ sheet }),
  setTreeEdit: (treeEdit) => set(treeEdit ? { treeEdit, side: "files", sideOpen: true, narrow: "side" } : { treeEdit }),
  jumpTo: (span) => set((s) => ({ jump: { ...span, count: (s.jump?.count ?? 0) + 1 }, narrow: "code" })),
  setResultsOpen: (resultsOpen) => set({ resultsOpen }),
  setNarrow: (narrow) => set({ narrow }),
  setSideWidth: (width) => set({ sideWidth: clamp(width, 200, 440) }),
  setLabWidth: (width) => set({ labWidth: clamp(width, 340, 1200) }),
  setZoom: (zoom) => set({ zoom: clamp(zoom, 0.2, 2.5) }),
}));
