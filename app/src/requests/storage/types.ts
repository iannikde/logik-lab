import type { Files, Result } from "../types";

export type ProjectRef = {
  id: string;
  name: string;
  /** Wo die Dateien liegen, für Menschen lesbar. */
  place: string;
  changedAt: number;
  /** Ein Ordner von woanders. Löschen nimmt ihn nur aus der Liste. */
  linked?: boolean;
};

export type LoadedProject = { ref: ProjectRef; files: Files; folders: string[] };

/** Ein Ort für Projekte. Pfade sind immer relativ zum Projektordner und benutzen `/`. */
export type Storage = {
  /** Echte Ordner auf dem Rechner oder Speicher im Browser. */
  readonly kind: "disk" | "browser";
  readonly canOpenFolder: boolean;
  list(): Promise<Result<ProjectRef[]>>;
  create(name: string, files: Files): Promise<Result<LoadedProject>>;
  load(ref: ProjectRef): Promise<Result<LoadedProject>>;
  /** Fragt nach einem vorhandenen Ordner. `null` heißt: abgebrochen. */
  openFolder(): Promise<Result<LoadedProject | null>>;
  writeFile(ref: ProjectRef, path: string, text: string): Promise<Result<true>>;
  makeFolder(ref: ProjectRef, path: string): Promise<Result<true>>;
  /** Benennt Datei oder Ordner um oder verschiebt sie. */
  move(ref: ProjectRef, from: string, to: string): Promise<Result<true>>;
  /** In der App in den Papierkorb, im Browser endgültig. */
  remove(ref: ProjectRef, path: string): Promise<Result<true>>;
  removeProject(ref: ProjectRef): Promise<Result<true>>;
  saveCopy(fileName: string, data: Uint8Array): Promise<Result<boolean>>;
};
