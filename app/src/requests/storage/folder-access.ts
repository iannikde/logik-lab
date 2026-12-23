import type { Files } from "../types";
import { foldersOf, isProjectFile, isProjectFolder, MAX_FILE_SIZE, MAX_FILES } from "./files";

/** Teile der Dateisystem-Schnittstelle, die TypeScript noch nicht kennt. */
type Directory = FileSystemDirectoryHandle & { entries(): AsyncIterable<[string, FileSystemHandle]> };
type Picker = (options: { mode: "readwrite" }) => Promise<Directory>;

/** Ein echter Ordner, den der Nutzer im Browser freigegeben hat. */
export type FolderAccess = {
  name: string;
  read(): Promise<{ files: Files; folders: string[] }>;
  write(path: string, text: string): Promise<true>;
  makeFolder(path: string): Promise<true>;
  move(from: string, to: string): Promise<true>;
  remove(path: string): Promise<true>;
};

export async function folderAccess(): Promise<FolderAccess | null> {
  const pick = (globalThis as unknown as { showDirectoryPicker: Picker }).showDirectoryPicker;
  try {
    return openHandle(await pick({ mode: "readwrite" }));
  } catch (error) {
    if (error instanceof DOMException && error.name === "AbortError") return null;
    throw error;
  }
}

function openHandle(root: Directory): FolderAccess {
  const split = (path: string) => {
    const at = path.lastIndexOf("/");
    return at === -1 ? { folder: "", name: path } : { folder: path.slice(0, at), name: path.slice(at + 1) };
  };
  const directory = async (path: string, create: boolean) => {
    let current: Directory = root;
    for (const part of path.split("/").filter(Boolean)) current = (await current.getDirectoryHandle(part, { create })) as Directory;
    return current;
  };
  const write = async (path: string, text: string) => {
    const { folder, name } = split(path);
    const file = await (await directory(folder, true)).getFileHandle(name, { create: true });
    const stream = await file.createWritable();
    await stream.write(text);
    await stream.close();
    return true as const;
  };
  const remove = async (path: string) => {
    const { folder, name } = split(path);
    await (await directory(folder, false)).removeEntry(name, { recursive: true });
    return true as const;
  };

  /** Kopiert alles, auch Dateien, die das Logik-Lab nicht anzeigt. */
  const copy = async (from: FileSystemHandle, target: Directory, name: string): Promise<void> => {
    if (from.kind === "file") {
      const stream = await (await target.getFileHandle(name, { create: true })).createWritable();
      await stream.write(await (from as FileSystemFileHandle).getFile());
      await stream.close();
      return;
    }
    const inner = (await target.getDirectoryHandle(name, { create: true })) as Directory;
    for await (const [child, handle] of (from as Directory).entries()) await copy(handle, inner, child);
  };

  return {
    name: root.name,
    write,
    remove,
    makeFolder: async (path) => {
      await directory(path, true);
      return true;
    },
    move: async (from, to) => {
      const source = split(from);
      const parent = await directory(source.folder, false);
      const handle = await parent.getFileHandle(source.name).catch(() => parent.getDirectoryHandle(source.name));
      const target = split(to);
      await copy(handle, await directory(target.folder, true), target.name);
      return remove(from);
    },
    read: async () => {
      const files: Files = {};
      const folders: string[] = [];
      const visit = async (dir: Directory, prefix: string): Promise<void> => {
        for await (const [name, handle] of dir.entries()) {
          if (Object.keys(files).length >= MAX_FILES) return;
          const path = prefix + name;
          if (handle.kind === "directory") {
            if (!isProjectFolder(name)) continue;
            folders.push(path);
            await visit(handle as Directory, `${path}/`);
          } else if (isProjectFile(name)) {
            const file = await (handle as FileSystemFileHandle).getFile();
            if (file.size <= MAX_FILE_SIZE) files[path] = await file.text();
          }
        }
      };
      await visit(root, "");
      return { files, folders: foldersOf(Object.keys(files), folders) };
    },
  };
}
