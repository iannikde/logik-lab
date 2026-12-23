import { X } from "lucide-react";

import { useCheckStore } from "../../store/check-store";
import { fileName, namesIn } from "../../store/paths";
import { useProjectStore } from "../../store/project-store";
import { useUiStore } from "../../store/ui-store";
import { IconButton } from "../../ui/button";
import { cx } from "../../ui/cx";
import { CodeEditor } from "./code-editor";
import { Results } from "./results";

/** Mitte: offene Dateien, der Text und darunter, was der Kern dazu sagt. */
export function EditorPane() {
  const tabs = useProjectStore((s) => s.tabs);
  const active = useProjectStore((s) => s.active);
  const files = useProjectStore((s) => s.files);
  const edit = useProjectStore((s) => s.edit);
  const { show, closeTab } = useProjectStore.getState();
  const chips = useCheckStore((s) => s.chips);
  const diagnostics = useCheckStore((s) => s.diagnostics);
  const listing = useCheckStore((s) => s.listing);
  const jump = useUiStore((s) => s.jump);
  const text = active === null ? undefined : files[active];

  return (
    <section aria-label="Editor" className="flex min-h-0 min-w-0 flex-1 flex-col bg-surface">
      <div role="group" aria-label="Offene Dateien" className="flex shrink-0 overflow-x-auto border-b border-border bg-surface-muted">
        {tabs.map((path) => {
          const twins = namesIn("", tabs.map(fileName)).filter((name) => name === fileName(path)).length > 1;
          return (
            <div
              key={path}
              className={cx(
                "flex shrink-0 items-center border-r border-border border-b-2 pr-1 text-sm",
                path === active ? "border-b-action bg-surface" : "border-b-transparent text-muted",
              )}
            >
              <button
                type="button"
                aria-pressed={path === active}
                title={path}
                onClick={() => show(path)}
                onAuxClick={(event) => event.button === 1 && closeTab(path)}
                className="min-h-11 pr-1 pl-3 pointer-fine:min-h-9"
              >
                {twins ? path : fileName(path)}
              </button>
              <IconButton
                icon={X}
                label={`${fileName(path)} schließen`}
                onClick={() => closeTab(path)}
                className="pointer-fine:min-h-6 pointer-fine:min-w-6"
              />
            </div>
          );
        })}
      </div>
      {active !== null && text !== undefined ? (
        <CodeEditor
          path={active}
          text={text}
          files={files}
          chips={chips}
          diagnostics={diagnostics}
          listing={listing}
          jump={jump}
          onEdit={edit}
        />
      ) : (
        <p className="m-auto max-w-xs p-6 text-center text-muted">Wähle links eine Datei aus oder lege eine neue an.</p>
      )}
      <Results />
    </section>
  );
}
