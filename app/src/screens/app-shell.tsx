import { CircuitBoard, FileCode2, FolderTree } from "lucide-react";
import { useEffect } from "react";

import { saveBeforeClosing } from "../requests/app-window";
import { useProjectStore } from "../store/project-store";
import { useUiStore } from "../store/ui-store";
import { cx } from "../ui/cx";
import { Button } from "../ui/button";
import { Notice } from "../ui/notice";
import { Splitter } from "../ui/splitter";
import { TabBar } from "../ui/tab-bar";
import { EditorPane } from "./editor/editor-pane";
import { LabPane } from "./lab/lab-pane";
import { Sheets } from "./sheets";
import { SidePane } from "./side/side-pane";
import { StartScreen } from "./start-screen";
import { TopBar } from "./top-bar";

export function AppShell() {
  const status = useProjectStore((s) => s.status);
  const error = useProjectStore((s) => s.error);
  const treeEdit = useUiStore((s) => s.treeEdit);
  const sheet = useUiStore((s) => s.sheet);
  const { dismissError, save } = useProjectStore.getState();

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey) || event.altKey) return;
      const key = event.key.toLowerCase();
      if (key === "s") {
        event.preventDefault();
        void save();
      }
      if (key === "o") {
        event.preventDefault();
        useUiStore.getState().setSheet("projects");
      }
    };
    // Wer das Fenster wechselt oder schließt, soll den letzten Satz nicht verlieren.
    const onLeave = () => void save();
    const stopWaiting = saveBeforeClosing(save);
    window.addEventListener("keydown", onKey);
    window.addEventListener("blur", onLeave);
    window.addEventListener("pagehide", onLeave);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("blur", onLeave);
      window.removeEventListener("pagehide", onLeave);
      stopWaiting();
    };
  }, [save]);

  return (
    <div className="flex h-full flex-col">
      <TopBar />
      {error && !treeEdit && sheet !== "new-project" && (
        <Notice
          tone="danger"
          title={error}
          className="shrink-0 rounded-none"
          action={
            <Button variant="ghost" onClick={dismissError}>
              Verstanden
            </Button>
          }
        />
      )}
      {status === "start" && <StartScreen />}
      {status === "open" && <Workbench />}
      <Sheets />
    </div>
  );
}

/** Drei Bereiche nebeneinander. Auf schmalen Bildschirmen einer nach dem anderen. */
function Workbench() {
  const sideOpen = useUiStore((s) => s.sideOpen);
  const sideWidth = useUiStore((s) => s.sideWidth);
  const labWidth = useUiStore((s) => s.labWidth);
  const narrow = useUiStore((s) => s.narrow);
  const { setSideWidth, setLabWidth, setNarrow } = useUiStore.getState();
  const area = (name: typeof narrow) => (narrow === name ? "flex" : "hidden lg:flex");

  return (
    <main className="flex min-h-0 flex-1 flex-col">
      <div className="flex min-h-0 flex-1">
        {(sideOpen || narrow === "side") && (
          <>
            <div
              style={{ "--side": `${sideWidth}px` } as React.CSSProperties}
              className={cx(area("side"), "w-full min-w-0 lg:w-(--side) lg:shrink-0", !sideOpen && "lg:hidden")}
            >
              <SidePane />
            </div>
            {sideOpen && (
              <Splitter
                label="Breite der Seitenleiste"
                value={sideWidth}
                min={200}
                max={440}
                onMove={(by) => setSideWidth(sideWidth + by)}
              />
            )}
          </>
        )}
        <div className={cx(area("code"), "min-w-0 flex-1")}>
          <EditorPane />
        </div>
        <Splitter label="Breite des Labors" value={labWidth} min={340} max={1200} onMove={(by) => setLabWidth(labWidth - by)} />
        <div
          style={{ "--lab": `${labWidth}px` } as React.CSSProperties}
          className={cx(area("lab"), "w-full min-w-0 lg:w-(--lab) lg:max-w-[70%] lg:shrink-0")}
        >
          <LabPane />
        </div>
      </div>
      <TabBar
        label="Bereich"
        tone="frame"
        active={narrow}
        onSelect={setNarrow}
        className="on-board justify-center bg-frame lg:hidden"
        tabs={[
          { id: "side", label: "Dateien", icon: FolderTree },
          { id: "code", label: "Code", icon: FileCode2 },
          { id: "lab", label: "Labor", icon: CircuitBoard },
        ]}
      />
    </main>
  );
}
