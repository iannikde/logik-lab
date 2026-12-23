import {
  Archive,
  BookOpen,
  ChevronDown,
  CircleHelp,
  FilePlus2,
  FolderOpen,
  FolderPlus,
  LogOut,
  PackageOpen,
  PanelLeft,
  Save,
  Share2,
  SquarePlus,
} from "lucide-react";
import { storage } from "../requests/storage";
import { useProjectStore } from "../store/project-store";
import { useUiStore } from "../store/ui-store";
import { Button, IconButton } from "../ui/button";
import { LogoMark } from "../ui/logo-mark";
import { Menu, type MenuItem } from "../ui/menu";

const ARCHIVE_INPUT = "geteiltes-projekt";
const isMac = navigator.platform.startsWith("Mac");
const shortcut = (key: string) => (isMac ? `⌘${key}` : `Strg+${key}`);

/** Leiste oben: alles rund um Dateien und Projekte. */
export function TopBar() {
  const project = useProjectStore((s) => s.project);
  const { openFolder, openArchive, closeProject, share, save } = useProjectStore.getState();
  const { setSheet, setTreeEdit, toggleSide } = useUiStore.getState();

  const newFile = () => setTreeEdit({ kind: "file", parent: "" });
  const newFolder = () => setTreeEdit({ kind: "folder", parent: "" });
  const items: MenuItem[] = [
    { label: "Neues Projekt …", icon: SquarePlus, onSelect: () => setSheet("new-project") },
    { label: "Projekt öffnen …", icon: BookOpen, shortcut: shortcut("O"), onSelect: () => setSheet("projects") },
  ];
  if (storage().canOpenFolder) items.push({ label: "Ordner öffnen …", icon: FolderOpen, onSelect: () => void openFolder() });
  items.push({ label: "Geteiltes Projekt öffnen …", icon: PackageOpen, onSelect: () => document.getElementById(ARCHIVE_INPUT)?.click() });
  if (project) {
    items.push(
      { kind: "line" },
      { label: "Neue Datei", icon: FilePlus2, onSelect: newFile },
      { label: "Neuer Ordner", icon: FolderPlus, onSelect: newFolder },
      { label: "Speichern", icon: Save, shortcut: shortcut("S"), onSelect: () => void save() },
      { kind: "line" },
      { label: "Als ZIP-Datei teilen …", icon: Archive, onSelect: () => void share() },
      { label: "Projekt schließen", icon: LogOut, onSelect: () => void closeProject() },
    );
  }

  return (
    <header className="on-board flex shrink-0 items-center gap-1 overflow-x-auto bg-frame px-2 py-1.5 text-frame-foreground">
      <span className="flex shrink-0 items-center gap-2 pr-3 pl-1 text-base font-semibold">
        <LogoMark />
        <span className="hidden sm:inline">Logik-Lab</span>
      </span>
      <Menu
        items={items}
        trigger={
          <Button variant="frame">
            Datei <ChevronDown size={14} aria-hidden />
          </Button>
        }
      />
      <Button variant="frame" icon={BookOpen} onClick={() => setSheet("projects")}>
        Öffnen
      </Button>
      {project && (
        <>
          <Button variant="frame" icon={Save} onClick={() => void save()}>
            Speichern
          </Button>
          <Button variant="frame" icon={FilePlus2} onClick={newFile}>
            Neue Datei
          </Button>
          <Button variant="frame" icon={FolderPlus} onClick={newFolder}>
            Neuer Ordner
          </Button>
          <Button variant="frame" icon={Share2} onClick={() => void share()}>
            Teilen
          </Button>
        </>
      )}
      <span className="min-w-2 flex-1" />
      {project && <SaveState />}
      <Button variant="frame" icon={CircleHelp} onClick={() => setSheet("help")}>
        Hilfe
      </Button>
      {project && (
        <IconButton
          variant="frame"
          icon={PanelLeft}
          label="Seitenleiste ein- oder ausblenden"
          onClick={toggleSide}
          className="hidden lg:inline-flex"
        />
      )}
      <input
        id={ARCHIVE_INPUT}
        type="file"
        accept=".zip"
        aria-label="ZIP-Datei auswählen"
        className="hidden"
        onChange={async (event) => {
          const input = event.currentTarget;
          const file = input.files?.[0];
          if (file) await openArchive(file.name, new Uint8Array(await file.arrayBuffer()));
          input.value = "";
        }}
      />
    </header>
  );
}

/** Gespeichert wird von selbst. Hier sieht man, dass es passiert ist. */
function SaveState() {
  const waiting = useProjectStore((s) => s.unsaved.length > 0);
  return (
    <span role="status" className="shrink-0 px-2 text-sm text-frame-muted">
      {waiting ? "Wird gespeichert …" : "Alles gespeichert"}
    </span>
  );
}
