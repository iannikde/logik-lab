/** Welche Dateien zu einem Projekt gehören. Alles andere bleibt unberührt und unsichtbar. */
const ENDINGS = ["chip", "asm", "isa", "json", "md", "txt"];

export const MAX_FILE_SIZE = 1_000_000;
export const MAX_FILES = 2_000;

export function isProjectFile(name: string): boolean {
  return !name.startsWith(".") && ENDINGS.includes(name.slice(name.lastIndexOf(".") + 1).toLowerCase());
}

export function isProjectFolder(name: string): boolean {
  return !name.startsWith(".") && name !== "node_modules" && name !== "target";
}

/** Alle Ordner, die sich aus den Dateipfaden ergeben, dazu die leeren. */
export function foldersOf(paths: Iterable<string>, extra: Iterable<string> = []): string[] {
  const folders = new Set(extra);
  for (const path of paths) {
    for (let at = path.indexOf("/"); at !== -1; at = path.indexOf("/", at + 1)) folders.add(path.slice(0, at));
  }
  return [...folders].sort((a, b) => a.localeCompare(b, "de"));
}

export const isInside = (path: string, folder: string) => path === folder || path.startsWith(`${folder}/`);

export const movePath = (path: string, from: string, to: string) => (isInside(path, from) ? to + path.slice(from.length) : path);
