import { create } from "zustand";

import { packProject, unpackProject } from "../requests/archive";
import { type Example, loadExamples } from "../requests/library";
import { type LoadedProject, type ProjectRef, storage } from "../requests/storage";
import { foldersOf, isInside, movePath } from "../requests/storage/files";
import type { Files, Result } from "../requests/types";
import { addImport, endingOf, fileName, folderOf, freeName, joinPath, moveFiles, nameProblem, namesIn, withEnding } from "./paths";

/** So lange nach dem letzten Tastendruck wird gespeichert. */
const SAVE_DELAY = 700;

export type ProjectState = {
  status: "loading" | "start" | "open";
  projects: ProjectRef[];
  examples: Example[];
  project: ProjectRef | null;
  files: Files;
  folders: string[];
  collapsed: string[];
  tabs: string[];
  active: string | null;
  /** Dateien, deren letzter Stand noch nicht auf der Platte ist. */
  unsaved: string[];
  error: string | null;

  boot(): Promise<boolean>;
  refreshProjects(): Promise<boolean>;
  createProject(name: string): Promise<boolean>;
  openExample(id: string): Promise<boolean>;
  openProject(ref: ProjectRef): Promise<boolean>;
  /** Öffnet das Projekt mit diesem Namen oder legt es an. */
  openNamed(name: string, files: Files): Promise<boolean>;
  openFolder(): Promise<boolean>;
  openArchive(fileName: string, data: Uint8Array): Promise<boolean>;
  removeProject(ref: ProjectRef): Promise<boolean>;
  closeProject(): Promise<boolean>;
  share(): Promise<boolean>;

  show(path: string): void;
  closeTab(path: string): void;
  toggleFolder(path: string): void;
  edit(path: string, text: string): void;
  save(): Promise<boolean>;
  createFile(folder: string, name: string, text?: string): Promise<boolean>;
  createFolder(parent: string, name: string): Promise<boolean>;
  rename(path: string, name: string): Promise<boolean>;
  moveTo(path: string, folder: string): Promise<boolean>;
  remove(path: string): Promise<boolean>;
  importInto(path: string, target: string): boolean;
  dismissError(): void;
};

const newChipText = (name: string) => {
  const chip = name.replace(/\.chip$/, "").replace(/(^|[^\p{L}\p{N}]+)(\p{L})/gu, (_, _gap, letter: string) => letter.toUpperCase());
  const clean = chip.replace(/[^\p{L}\p{N}_]/gu, "");
  return `chip ${/^\p{L}/u.test(clean) ? clean : "MeinChip"} {\n  in a, b\n  out y\n\n  y = a & b\n}\n`;
};

const startText = (name: string) => (endingOf(name) === "chip" ? newChipText(name) : "");

const readme = (name: string) => `# ${name}\n\nWas baust du hier?\n`;

export const useProjectStore = create<ProjectState>()((set, get) => {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let writing: Promise<unknown> = Promise.resolve();

  const fail = (error: string) => {
    set({ error });
    return false;
  };

  const open = ([loaded, error]: Result<LoadedProject | null>, start?: string): boolean => {
    if (error !== null) {
      set({ status: get().project ? "open" : "start" });
      return fail(error);
    }
    if (!loaded) return false;
    const { ref, files, folders } = loaded;
    const active = pickStart(files, start);
    set({ status: "open", project: ref, files, folders, collapsed: [], tabs: active ? [active] : [], active, unsaved: [], error: null });
    return true;
  };

  /** Schreibzugriffe laufen nacheinander, damit Umbenennen und Speichern sich nicht überholen. */
  const inOrder = <T>(work: () => Promise<T>): Promise<T> => {
    const next = writing.then(work);
    writing = next.catch(() => undefined);
    return next;
  };

  const flush = async (): Promise<boolean> => {
    clearTimeout(timer);
    const { project, unsaved } = get();
    if (!project) return true;
    let saved = true;
    for (const path of unsaved) {
      const text = get().files[path];
      if (text === undefined) continue;
      const [, error] = await storage().writeFile(project, path, text);
      if (error !== null) {
        saved = fail(error);
      } else if (get().project === project && get().files[path] === text) {
        set((s) => ({ unsaved: s.unsaved.filter((p) => p !== path) }));
      }
    }
    return saved;
  };

  const save = () => inOrder(flush);

  const siblings = (folder: string, except?: string) =>
    namesIn(folder, [...Object.keys(get().files), ...get().folders]).filter((name) => joinPath(folder, name) !== except);

  const move = (from: string, to: string): Promise<boolean> =>
    inOrder(async () => {
      const { project } = get();
      if (!project || from === to) return true;
      if (!(await flush())) return false;
      const [, error] = await storage().move(project, from, to);
      if (error !== null) return fail(error);
      set((s) => {
        const files = moveFiles(s.files, from, to);
        const changed = Object.keys(s.files).filter((path) => files[movePath(path, from, to)] !== s.files[path]);
        return {
          files,
          folders: foldersOf(
            Object.keys(files),
            s.folders.map((path) => movePath(path, from, to)),
          ),
          collapsed: s.collapsed.map((path) => movePath(path, from, to)),
          tabs: s.tabs.map((path) => movePath(path, from, to)),
          active: s.active && movePath(s.active, from, to),
          unsaved: changed.map((path) => movePath(path, from, to)),
        };
      });
      return flush();
    });

  return {
    status: "loading",
    projects: [],
    examples: [],
    project: null,
    files: {},
    folders: [],
    collapsed: [],
    tabs: [],
    active: null,
    unsaved: [],
    error: null,

    boot: async () => {
      const [examples] = await Promise.all([loadExamples(), get().refreshProjects()]);
      set({ examples, status: get().project ? "open" : "start" });
      return true;
    },

    refreshProjects: async () => {
      const [projects, error] = await storage().list();
      if (error !== null) return fail(error);
      set({ projects });
      return true;
    },

    createProject: async (name) => {
      const problem = nameProblem(
        name,
        get().projects.map((p) => p.name),
      );
      if (problem) return fail(problem);
      const files: Files = {
        "schaltung.chip": newChipText("schaltung"),
        "liesmich.md": readme(name.trim()),
      };
      await save();
      return open(await storage().create(name.trim(), files), "schaltung.chip");
    },

    openExample: async (id) => {
      const example = get().examples.find((e) => e.id === id);
      if (!example) return fail("Dieses Beispiel gibt es nicht.");
      return get().openNamed(example.name, example.files);
    },

    openNamed: async (name, files) => {
      await save();
      await get().refreshProjects();
      const existing = get().projects.find((p) => p.name === name);
      return open(existing ? await storage().load(existing) : await storage().create(name, files));
    },

    openProject: async (ref) => {
      await save();
      return open(await storage().load(ref));
    },

    openFolder: async () => {
      await save();
      return open(await storage().openFolder());
    },

    openArchive: async (archiveName, data) => {
      const [found, error] = unpackProject(archiveName, data);
      if (error !== null) return fail(error);
      await save();
      await get().refreshProjects();
      const name = freeName(
        found.name,
        "",
        get().projects.map((p) => p.name),
      );
      return open(await storage().create(name, found.files));
    },

    removeProject: async (ref) => {
      const [, error] = await storage().removeProject(ref);
      if (error !== null) return fail(error);
      return get().refreshProjects();
    },

    closeProject: async () => {
      if (!(await save())) return false;
      set({ status: "start", project: null, files: {}, folders: [], tabs: [], active: null, unsaved: [], error: null });
      return get().refreshProjects();
    },

    share: async () => {
      const { project, files } = get();
      if (!project) return false;
      await save();
      const [saved, error] = await storage().saveCopy(`${project.name}.zip`, packProject(project.name, files));
      return error === null ? saved : fail(error);
    },

    show: (path) => {
      if (!(path in get().files)) return;
      set((s) => ({
        active: path,
        tabs: s.tabs.includes(path) ? s.tabs : [...s.tabs, path],
        collapsed: s.collapsed.filter((folder) => !isInside(path, folder)),
      }));
    },

    closeTab: (path) =>
      set((s) => {
        const at = s.tabs.indexOf(path);
        const tabs = s.tabs.filter((tab) => tab !== path);
        return { tabs, active: s.active === path ? (tabs[Math.min(at, tabs.length - 1)] ?? null) : s.active };
      }),

    toggleFolder: (path) =>
      set((s) => ({ collapsed: s.collapsed.includes(path) ? s.collapsed.filter((p) => p !== path) : [...s.collapsed, path] })),

    edit: (path, text) => {
      if (get().files[path] === text) return;
      set((s) => ({ files: { ...s.files, [path]: text }, unsaved: s.unsaved.includes(path) ? s.unsaved : [...s.unsaved, path] }));
      clearTimeout(timer);
      timer = setTimeout(() => void save(), SAVE_DELAY);
    },

    save,

    createFile: async (folder, name, text) => {
      const full = withEnding(name);
      const problem = nameProblem(full, siblings(folder));
      if (problem) return fail(problem);
      const { project } = get();
      if (!project) return false;
      const path = joinPath(folder, full);
      const content = text ?? startText(full);
      const [, error] = await inOrder(() => storage().writeFile(project, path, content));
      if (error !== null) return fail(error);
      set((s) => ({ files: { ...s.files, [path]: content }, folders: foldersOf([path], s.folders), error: null }));
      get().show(path);
      return true;
    },

    createFolder: async (parent, name) => {
      const problem = nameProblem(name, siblings(parent));
      if (problem) return fail(problem);
      const { project } = get();
      if (!project) return false;
      const path = joinPath(parent, name.trim());
      const [, error] = await inOrder(() => storage().makeFolder(project, path));
      if (error !== null) return fail(error);
      set((s) => ({ folders: foldersOf([], [...s.folders, path]), collapsed: s.collapsed.filter((p) => p !== parent), error: null }));
      return true;
    },

    rename: async (path, name) => {
      const isFile = path in get().files;
      const next = isFile && !name.includes(".") && endingOf(path) ? `${name.trim()}.${endingOf(path)}` : name.trim();
      const problem = nameProblem(next, siblings(folderOf(path), path));
      if (problem) return fail(problem);
      set({ error: null });
      return move(path, joinPath(folderOf(path), next));
    },

    moveTo: async (path, folder) => {
      if (isInside(folder, path)) return fail("Ein Ordner kann nicht in sich selbst liegen.");
      if (folderOf(path) === folder) return true;
      const problem = nameProblem(fileName(path), siblings(folder));
      if (problem) return fail(problem);
      return move(path, joinPath(folder, fileName(path)));
    },

    remove: (path) =>
      inOrder(async () => {
        const { project } = get();
        if (!project) return false;
        const [, error] = await storage().remove(project, path);
        if (error !== null) return fail(error);
        const tabs = get().tabs.filter((tab) => !isInside(tab, path));
        set((s) => ({
          files: Object.fromEntries(Object.entries(s.files).filter(([file]) => !isInside(file, path))),
          folders: s.folders.filter((folder) => !isInside(folder, path)),
          unsaved: s.unsaved.filter((file) => !isInside(file, path)),
          tabs,
          active: s.active && isInside(s.active, path) ? (tabs.at(-1) ?? null) : s.active,
        }));
        return true;
      }),

    importInto: (path, target) => {
      const text = addImport(get().files, path, target);
      if (text === null) return false;
      get().edit(path, text);
      return true;
    },

    dismissError: () => set({ error: null }),
  };
});

/** Welche Datei beim Öffnen zuerst zu sehen ist. */
function pickStart(files: Files, wanted?: string): string | null {
  if (wanted && wanted in files) return wanted;
  try {
    const { start } = JSON.parse(files["logiklab.json"] ?? "{}") as { start?: string };
    if (start && start in files) return start;
  } catch {
    // Eine kaputte Beschreibung hindert niemanden am Öffnen.
  }
  const paths = Object.keys(files).sort((a, b) => a.localeCompare(b, "de"));
  return (
    paths.find((path) => /^\s*main\s+chip/m.test(files[path] ?? "")) ?? paths.find((path) => path.endsWith(".chip")) ?? paths[0] ?? null
  );
}
