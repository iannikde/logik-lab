import { fileName, folderOf } from "./paths";

export type TreeRow = { path: string; name: string; depth: number; folder: boolean; open: boolean };

/** Flache Liste der sichtbaren Zeilen: Ordner zuerst, dann Dateien, jeweils nach Namen. */
export function treeRows(files: string[], folders: string[], collapsed: string[]): TreeRow[] {
  const rows: TreeRow[] = [];
  const byName = (a: string, b: string) => fileName(a).localeCompare(fileName(b), "de", { numeric: true });
  const visit = (parent: string, depth: number) => {
    for (const path of folders.filter((f) => folderOf(f) === parent).sort(byName)) {
      const open = !collapsed.includes(path);
      rows.push({ path, name: fileName(path), depth, folder: true, open });
      if (open) visit(path, depth + 1);
    }
    for (const path of files.filter((f) => folderOf(f) === parent).sort(byName)) {
      rows.push({ path, name: fileName(path), depth, folder: false, open: false });
    }
  };
  visit("", 0);
  return rows;
}
