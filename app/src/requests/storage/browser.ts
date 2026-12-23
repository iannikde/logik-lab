import type { Files, Result } from "../types";
import { download } from "./download";
import { type FolderAccess, folderAccess } from "./folder-access";
import { foldersOf, isInside, movePath } from "./files";
import type { LoadedProject, ProjectRef, Storage } from "./types";

type Stored = { id: string; name: string; changedAt: number; files: Files; folders: string[] };

const PLACE = "In diesem Browser";
const FAILED = "Der Browser konnte die Dateien nicht speichern. Vielleicht ist der Speicher voll oder gesperrt.";

/** Ein Versprechen statt der Ereignisse von IndexedDB. */
const done = <T>(request: IDBRequest<T>) =>
  new Promise<T>((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });

let database: Promise<IDBDatabase> | null = null;

function openDatabase(): Promise<IDBDatabase> {
  database ??= (() => {
    const request = indexedDB.open("logik-lab", 1);
    request.onupgradeneeded = () => {
      request.result.createObjectStore("projects", { keyPath: "id" });
      request.result.createObjectStore("folders", { keyPath: "id" });
    };
    return done(request);
  })();
  return database;
}

async function store(name: "projects" | "folders", mode: IDBTransactionMode) {
  return (await openDatabase()).transaction(name, mode).objectStore(name);
}

async function attempt<T>(work: () => Promise<T>): Promise<Result<T>> {
  try {
    return [await work(), null];
  } catch (error) {
    return [null, error instanceof FriendlyError ? error.message : FAILED];
  }
}

class FriendlyError extends Error {}

const toLoaded = (stored: Stored): LoadedProject => ({
  ref: { id: stored.id, name: stored.name, place: PLACE, changedAt: stored.changedAt },
  files: stored.files,
  folders: foldersOf(Object.keys(stored.files), stored.folders),
});

/** Ändert ein Projekt in einem Zug, damit nichts halb gespeichert liegen bleibt. */
async function change(id: string, edit: (project: Stored) => void): Promise<true> {
  const projects = await store("projects", "readwrite");
  const project = (await done(projects.get(id))) as Stored | undefined;
  if (!project) throw new FriendlyError("Dieses Projekt gibt es nicht mehr.");
  edit(project);
  project.changedAt = Date.now();
  await done(projects.put(project));
  return true;
}

/** Ordner auf der Festplatte, die in dieser Sitzung geöffnet wurden. */
const opened = new Map<string, FolderAccess>();

/** Projekte im Browser. Kann der Browser echte Ordner öffnen, gehen auch die. */
export const browserStorage: Storage = {
  kind: "browser",
  canOpenFolder: "showDirectoryPicker" in globalThis,

  list: () =>
    attempt(async () => {
      const all = (await done((await store("projects", "readonly")).getAll())) as Stored[];
      return all.map((project) => toLoaded(project).ref).sort((a, b) => b.changedAt - a.changedAt);
    }),

  create: (name, files) =>
    attempt(async () => {
      const project: Stored = { id: crypto.randomUUID(), name, changedAt: Date.now(), files, folders: [] };
      await done((await store("projects", "readwrite")).add(project));
      return toLoaded(project);
    }),

  load: (ref) =>
    attempt(async () => {
      const folder = opened.get(ref.id);
      if (folder) return { ref, ...(await folder.read()) };
      const project = (await done((await store("projects", "readonly")).get(ref.id))) as Stored | undefined;
      if (!project) throw new FriendlyError("Dieses Projekt gibt es nicht mehr.");
      return toLoaded(project);
    }),

  openFolder: () =>
    attempt(async () => {
      const access = await folderAccess();
      if (!access) return null;
      const id = crypto.randomUUID();
      opened.set(id, access);
      const ref: ProjectRef = { id, name: access.name, place: `Ordner „${access.name}“`, changedAt: Date.now() };
      return { ref, ...(await access.read()) };
    }),

  writeFile: (ref, path, text) =>
    attempt(async () => (await opened.get(ref.id)?.write(path, text)) ?? change(ref.id, (project) => (project.files[path] = text))),

  makeFolder: (ref, path) =>
    attempt(async () => (await opened.get(ref.id)?.makeFolder(path)) ?? change(ref.id, (project) => project.folders.push(path))),

  move: (ref, from, to) =>
    attempt(
      async () =>
        (await opened.get(ref.id)?.move(from, to)) ??
        change(ref.id, (project) => {
          project.files = Object.fromEntries(Object.entries(project.files).map(([path, text]) => [movePath(path, from, to), text]));
          project.folders = project.folders.map((path) => movePath(path, from, to));
        }),
    ),

  remove: (ref, path) =>
    attempt(
      async () =>
        (await opened.get(ref.id)?.remove(path)) ??
        change(ref.id, (project) => {
          project.files = Object.fromEntries(Object.entries(project.files).filter(([file]) => !isInside(file, path)));
          project.folders = project.folders.filter((folder) => !isInside(folder, path));
        }),
    ),

  removeProject: (ref) =>
    attempt(async () => {
      if (!opened.delete(ref.id)) await done((await store("projects", "readwrite")).delete(ref.id));
      return true as const;
    }),

  saveCopy: (fileName, data) => attempt(() => Promise.resolve(download(fileName, data))),
};
