import { FilePlus2, FolderPlus, FolderTree, GraduationCap } from "lucide-react";

import { useLessonStore } from "../../store/lesson-store";
import { useProjectStore } from "../../store/project-store";
import { useUiStore } from "../../store/ui-store";
import { IconButton } from "../../ui/button";
import { TabBar } from "../../ui/tab-bar";
import { FileTree } from "./file-tree";
import { LessonList } from "./lesson-list";
import { LessonView } from "./lesson-view";

/** Linke Seite: Dateien des Projekts oder der Lernpfad. */
export function SidePane() {
  const side = useUiStore((s) => s.side);
  const { setSide, setTreeEdit } = useUiStore.getState();
  const project = useProjectStore((s) => s.project);
  const current = useLessonStore((s) => s.current);
  return (
    <aside aria-label="Projekt" className="flex min-h-0 min-w-0 flex-1 flex-col bg-surface">
      <TabBar
        label="Seitenleiste"
        active={side}
        onSelect={setSide}
        className="border-b border-border px-1"
        tabs={[
          { id: "files", label: "Dateien", icon: FolderTree },
          { id: "learn", label: "Lernpfad", icon: GraduationCap },
        ]}
      />
      {side === "files" ? (
        <>
          <div className="flex shrink-0 items-center gap-1 py-1 pr-1 pl-3">
            <h2 className="min-w-0 flex-1 truncate font-semibold" title={project?.place}>
              {project?.name}
            </h2>
            <IconButton icon={FilePlus2} label="Neue Datei" onClick={() => setTreeEdit({ kind: "file", parent: "" })} />
            <IconButton icon={FolderPlus} label="Neuer Ordner" onClick={() => setTreeEdit({ kind: "folder", parent: "" })} />
          </div>
          <FileTree />
        </>
      ) : current ? (
        <LessonView />
      ) : (
        <LessonList />
      )}
    </aside>
  );
}
