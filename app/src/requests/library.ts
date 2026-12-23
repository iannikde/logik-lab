import type { Files } from "./types";

export type Example = { id: string; name: string; description: string; level: string; start: string; files: Files };

export type Lesson = {
  id: string;
  title: string;
  level: string;
  chapter: string;
  /** Name der Datei, in der gebaut wird, ohne Endung. */
  file: string;
  /** Aufgaben, deren Chips hier gebraucht werden. */
  needs: string[];
  /** Erlaubte Bauteile. Leer heißt: alles. */
  allowed: string[];
  text: string;
  start: string;
  exam: string;
  solution: string;
};

function readFolders(texts: Record<string, string>, root: string): Map<string, Files> {
  const folders = new Map<string, Files>();
  for (const [path, text] of Object.entries(texts)) {
    const inside = path.slice(path.indexOf(root) + root.length);
    const at = inside.indexOf("/");
    if (at === -1) continue;
    const id = inside.slice(0, at);
    const files = folders.get(id) ?? {};
    files[inside.slice(at + 1)] = text;
    folders.set(id, files);
  }
  return folders;
}

export async function loadExamples(): Promise<Example[]> {
  const folders = readFolders((await import("./library-texts")).exampleTexts, "/beispiele/");
  return [...folders]
    .map(([id, files]) => {
      const info = JSON.parse(files["logiklab.json"] ?? "{}") as Record<string, string | number>;
      return {
        id,
        name: String(info.name ?? id),
        description: String(info.beschreibung ?? ""),
        level: String(info.stufe ?? ""),
        start: String(info.start ?? ""),
        order: Number(info.reihenfolge ?? 99),
        files,
      };
    })
    .sort((a, b) => a.order - b.order);
}

export async function loadLessons(): Promise<Lesson[]> {
  const folders = readFolders((await import("./library-texts")).lessonTexts, "/lernpfad/");
  return [...folders]
    .sort(([a], [b]) => a.localeCompare(b, "de", { numeric: true }))
    .map(([id, files]) => {
      const info = JSON.parse(files["lektion.json"] ?? "{}") as Partial<Record<string, string | string[]>>;
      return {
        id,
        title: String(info.titel ?? id),
        level: String(info.stufe ?? ""),
        chapter: String(info.kapitel ?? ""),
        file: String(info.datei ?? "loesung"),
        needs: (info.braucht as string[] | undefined) ?? [],
        allowed: (info.erlaubt as string[] | undefined) ?? [],
        text: files["aufgabe.md"] ?? "",
        start: files["start.chip"] ?? "",
        exam: files["pruefung.chip"] ?? "",
        solution: files["loesung.chip"] ?? "",
      };
    });
}
