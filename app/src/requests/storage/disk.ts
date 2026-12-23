import { invoke } from "@tauri-apps/api/core";

import type { Files, Result } from "../types";
import { foldersOf } from "./files";
import type { LoadedProject, ProjectRef, Storage } from "./types";

type FromApp = { root: string; name: string; changedAt: number; linked: boolean; files: Files; folders: string[] };

/** Ruft einen Befehl der Desktop-App auf. Deren Fehler sind schon fertige Sätze. */
async function command<T>(name: string, args: Record<string, unknown> = {}): Promise<Result<T>> {
  try {
    return [await invoke<T>(name, args), null];
  } catch (error) {
    return [null, typeof error === "string" ? error : "Das hat die App nicht geschafft."];
  }
}

const toLoaded = (found: FromApp): LoadedProject => ({
  ref: { id: found.root, name: found.name, place: found.root, changedAt: found.changedAt, linked: found.linked },
  files: found.files,
  folders: foldersOf(Object.keys(found.files), found.folders),
});

async function project(name: string, args: Record<string, unknown>): Promise<Result<LoadedProject>> {
  const [found, error] = await command<FromApp>(name, args);
  return error === null ? [toLoaded(found as FromApp), null] : [null, error];
}

/** Echte Ordner auf dem Rechner, über die Desktop-App. Neue Projekte liegen in `Dokumente/Logik-Lab`. */
export const diskStorage: Storage = {
  kind: "disk",
  canOpenFolder: true,
  list: () => command<ProjectRef[]>("list_projects"),
  create: (name, files) => project("create_project", { name, files }),
  load: (ref) => project("load_project", { root: ref.id }),
  openFolder: async () => {
    const [found, error] = await command<FromApp | null>("open_folder");
    return error === null ? [found && toLoaded(found), null] : [null, error];
  },
  writeFile: (ref, path, text) => command("write_file", { root: ref.id, path, text }),
  makeFolder: (ref, path) => command("make_folder", { root: ref.id, path }),
  move: (ref, from, to) => command("move_entry", { root: ref.id, from, to }),
  remove: (ref, path) => command("remove_entry", { root: ref.id, path }),
  removeProject: (ref) => command("remove_project", { root: ref.id }),
  saveCopy: (fileName, data) => command("save_copy", { fileName, data: Array.from(data) }),
};
