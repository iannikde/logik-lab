import {
  ChevronDown,
  ChevronRight,
  Cpu,
  Ellipsis,
  FileCode2,
  FilePlus2,
  FileText,
  Folder,
  FolderOpen,
  FolderPlus,
  Import,
  ListOrdered,
  Pencil,
  Trash2,
} from "lucide-react";
import { useRef } from "react";

import { useCheckStore } from "../../store/check-store";
import { useConfirmStore } from "../../store/confirm-store";
import { endingOf, fileName, folderOf, freeName, namesIn } from "../../store/paths";
import { useProjectStore } from "../../store/project-store";
import { type TreeRow, treeRows } from "../../store/tree";
import { useUiStore } from "../../store/ui-store";
import { IconButton } from "../../ui/button";
import { cx } from "../../ui/cx";
import { Icon } from "../../ui/icon";
import { Menu, type MenuItem } from "../../ui/menu";

const DRAG_TYPE = "application/x-logik-lab-path";

const iconFor = (row: TreeRow) => {
  if (row.folder) return row.open ? FolderOpen : Folder;
  return { chip: Cpu, asm: FileCode2, isa: ListOrdered }[endingOf(row.path)] ?? FileText;
};

async function removeWithQuestion(row: TreeRow) {
  const sure = await useConfirmStore.getState().confirm({
    title: `„${row.name}“ löschen?`,
    description: row.folder
      ? "Der Ordner wird mit allem darin gelöscht."
      : "Andere Dateien, die sie einbinden, melden danach einen Fehler.",
    confirmLabel: "Löschen",
    tone: "danger",
  });
  if (sure) await useProjectStore.getState().remove(row.path);
}

/** Dateien und Ordner des Projekts. Umbenennen geht direkt in der Zeile. */
export function FileTree() {
  const files = useProjectStore((s) => s.files);
  const folders = useProjectStore((s) => s.folders);
  const collapsed = useProjectStore((s) => s.collapsed);
  const active = useProjectStore((s) => s.active);
  const diagnostics = useCheckStore((s) => s.diagnostics);
  const treeEdit = useUiStore((s) => s.treeEdit);
  const { show, toggleFolder, moveTo } = useProjectStore.getState();
  const { setTreeEdit, setNarrow } = useUiStore.getState();

  const rows = treeRows(Object.keys(files), folders, collapsed);
  const broken = new Set(diagnostics.flatMap((d) => (d.severity === "error" && d.span ? [d.span.file] : [])));
  const isNew = treeEdit !== null && treeEdit.kind !== "rename";
  const newRow = isNew && <NewRow kind={treeEdit.kind} parent={treeEdit.parent} />;

  const open = (row: TreeRow) => {
    if (row.folder) return toggleFolder(row.path);
    show(row.path);
    setNarrow("code");
  };

  const onKeyDown = (event: React.KeyboardEvent, row: TreeRow, index: number) => {
    const focus = (to: number) => {
      const target = rows[to];
      if (target) document.getElementById(rowId(target.path))?.focus();
    };
    const actions: Record<string, () => void> = {
      ArrowDown: () => focus(index + 1),
      ArrowUp: () => focus(index - 1),
      Home: () => focus(0),
      End: () => focus(rows.length - 1),
      ArrowRight: () => (row.folder && !row.open ? toggleFolder(row.path) : focus(index + 1)),
      ArrowLeft: () => (row.folder && row.open ? toggleFolder(row.path) : focus(rows.findIndex((r) => r.path === folderOf(row.path)))),
      Enter: () => open(row),
      " ": () => open(row),
      F2: () => setTreeEdit({ kind: "rename", path: row.path }),
      Delete: () => void removeWithQuestion(row),
    };
    const action = actions[event.key];
    if (!action || event.target !== event.currentTarget) return;
    event.preventDefault();
    action();
  };

  const drop = (event: React.DragEvent, folder: string) => {
    event.preventDefault();
    event.stopPropagation();
    const path = event.dataTransfer.getData(DRAG_TYPE);
    if (path) void moveTo(path, folder);
  };
  const focusable = rows.some((row) => row.path === active) ? active : rows[0]?.path;

  return (
    <div
      role="tree"
      aria-label="Dateien"
      className="flex min-h-0 flex-1 flex-col overflow-y-auto py-1"
      onDragOver={(event) => event.dataTransfer.types.includes(DRAG_TYPE) && event.preventDefault()}
      onDrop={(event) => drop(event, "")}
    >
      {isNew && treeEdit.parent === "" && newRow}
      {rows.map((row, index) => (
        <div key={row.path} className="contents">
          {treeEdit?.kind === "rename" && treeEdit.path === row.path ? (
            <RenameRow row={row} />
          ) : (
            <div
              id={rowId(row.path)}
              role="treeitem"
              aria-level={row.depth + 1}
              aria-expanded={row.folder ? row.open : undefined}
              aria-selected={row.path === active}
              tabIndex={row.path === focusable ? 0 : -1}
              draggable
              onDragStart={(event) => event.dataTransfer.setData(DRAG_TYPE, row.path)}
              onDragOver={(event) => event.dataTransfer.types.includes(DRAG_TYPE) && event.preventDefault()}
              onDrop={(event) => drop(event, row.folder ? row.path : folderOf(row.path))}
              onClick={() => open(row)}
              onDoubleClick={() => setTreeEdit({ kind: "rename", path: row.path })}
              onKeyDown={(event) => onKeyDown(event, row, index)}
              style={{ paddingLeft: 8 + row.depth * 14 }}
              className={cx(
                "group flex min-h-11 shrink-0 cursor-default items-center gap-1.5 pr-1 text-sm pointer-fine:min-h-8",
                row.path === active ? "bg-surface-strong font-semibold" : "hover:bg-surface-muted",
              )}
            >
              <Icon
                icon={row.open ? ChevronDown : ChevronRight}
                size={14}
                className={cx("shrink-0 text-muted", !row.folder && "invisible")}
              />
              <Icon icon={iconFor(row)} className={cx("shrink-0", row.folder ? "text-muted" : "text-emphasis")} />
              <span className="min-w-0 flex-1 truncate">{row.name}</span>
              {broken.has(row.path) && (
                <span role="img" aria-label="enthält Fehler" title="enthält Fehler" className="size-2 shrink-0 rounded-full bg-danger" />
              )}
              <RowMenu row={row} />
            </div>
          )}
          {isNew && treeEdit.parent === row.path && newRow}
        </div>
      ))}
    </div>
  );
}

const rowId = (path: string) => `datei-${path}`;

function RowMenu({ row }: { row: TreeRow }) {
  const active = useProjectStore((s) => s.active);
  const { importInto } = useProjectStore.getState();
  const { setTreeEdit } = useUiStore.getState();
  const items: MenuItem[] = [];
  if (row.folder) {
    items.push(
      { label: "Neue Datei hier", icon: FilePlus2, onSelect: () => setTreeEdit({ kind: "file", parent: row.path }) },
      { label: "Neuer Ordner hier", icon: FolderPlus, onSelect: () => setTreeEdit({ kind: "folder", parent: row.path }) },
      { kind: "line" },
    );
  } else if (endingOf(row.path) === "chip" && active?.endsWith(".chip") && active !== row.path) {
    items.push(
      { label: `In ${fileName(active)} importieren`, icon: Import, onSelect: () => void importInto(active, row.path) },
      { kind: "line" },
    );
  }
  items.push(
    { label: "Umbenennen", icon: Pencil, shortcut: "F2", onSelect: () => setTreeEdit({ kind: "rename", path: row.path }) },
    { label: "Löschen", icon: Trash2, danger: true, onSelect: () => void removeWithQuestion(row) },
  );
  return (
    <span onClick={(event) => event.stopPropagation()} onDoubleClick={(event) => event.stopPropagation()} className="flex shrink-0">
      <Menu
        align="end"
        items={items}
        trigger={
          <IconButton
            icon={Ellipsis}
            label={`Aktionen für ${row.name}`}
            tabIndex={-1}
            className="pointer-fine:min-h-6 pointer-fine:min-w-6 pointer-fine:opacity-0 pointer-fine:group-focus-within:opacity-100 pointer-fine:group-hover:opacity-100 pointer-fine:aria-expanded:opacity-100"
          />
        }
      />
    </span>
  );
}

type NameRowProps = { depth: number; label: string; initial: string; onSubmit: (name: string) => Promise<boolean> };

/** Eingabe direkt im Baum. Enter übernimmt, Escape bricht ab. */
function NameRow({ depth, label, initial, onSubmit }: NameRowProps) {
  const error = useProjectStore((s) => s.error);
  const { setTreeEdit } = useUiStore.getState();
  const { dismissError } = useProjectStore.getState();
  // Enter und das Verlassen des Felds sollen nicht zweimal speichern.
  const busy = useRef(false);
  const cancel = () => {
    if (busy.current) return;
    dismissError();
    setTreeEdit(null);
  };
  const submit = async (name: string) => {
    if (busy.current) return;
    busy.current = true;
    const done = await onSubmit(name);
    busy.current = false;
    if (done) setTreeEdit(null);
  };
  return (
    <div className="flex shrink-0 flex-col gap-1 py-1 pr-2" style={{ paddingLeft: 26 + depth * 14 }}>
      <input
        autoFocus
        aria-label={label}
        aria-invalid={error !== null}
        defaultValue={initial}
        autoComplete="off"
        spellCheck={false}
        onFocus={(event) => {
          const dot = initial.lastIndexOf(".");
          event.target.setSelectionRange(0, dot > 0 ? dot : initial.length);
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter") void submit(event.currentTarget.value);
          if (event.key === "Escape") cancel();
        }}
        onBlur={(event) =>
          event.target.value.trim() === "" || event.target.value === initial || error !== null ? cancel() : void submit(event.target.value)
        }
        className="min-h-11 w-full rounded-sm border border-border-control bg-surface px-2 text-base aria-invalid:border-danger pointer-fine:min-h-7 pointer-fine:text-sm"
      />
      {error && <p className="text-xs text-danger">{error}</p>}
    </div>
  );
}

function RenameRow({ row }: { row: TreeRow }) {
  const rename = useProjectStore((s) => s.rename);
  return <NameRow depth={row.depth} label="Neuer Name" initial={row.name} onSubmit={(name) => rename(row.path, name)} />;
}

function NewRow({ kind, parent }: { kind: "file" | "folder"; parent: string }) {
  const { createFile, createFolder, files, folders } = useProjectStore.getState();
  const taken = namesIn(parent, [...Object.keys(files), ...folders]);
  const depth = parent ? parent.split("/").length : 0;
  return kind === "file" ? (
    <NameRow
      depth={depth}
      label="Name der neuen Datei"
      initial={freeName("neu", ".chip", taken)}
      onSubmit={(name) => createFile(parent, name)}
    />
  ) : (
    <NameRow
      depth={depth}
      label="Name des neuen Ordners"
      initial={freeName("ordner", "", taken)}
      onSubmit={(name) => createFolder(parent, name)}
    />
  );
}
