import help from "../../../docs/anleitungen/sprache.md?raw";

import { useConfirmStore } from "../store/confirm-store";
import { useProjectStore } from "../store/project-store";
import { useUiStore } from "../store/ui-store";
import { Button } from "../ui/button";
import { ConfirmDialog, Dialog } from "../ui/dialog";
import { Field, Input } from "../ui/input";
import { MarkdownText } from "../ui/markdown-text";
import { ProjectList } from "./start-screen";

/** Alle Fenster, die sich über die Arbeit legen. */
export function Sheets() {
  const sheet = useUiStore((s) => s.sheet);
  const projects = useProjectStore((s) => s.projects);
  const setSheet = useUiStore((s) => s.setSheet);
  const close = () => setSheet(null);
  return (
    <>
      <Dialog open={sheet === "new-project"} title="Neues Projekt" onClose={close}>
        <NewProjectForm onDone={close} />
      </Dialog>
      <Dialog open={sheet === "projects"} title="Projekt öffnen" onClose={close}>
        {projects.length > 0 ? <ProjectList onOpened={close} /> : <p className="text-muted">Es gibt noch keine eigenen Projekte.</p>}
      </Dialog>
      <Dialog open={sheet === "help"} title="Die Sprache auf einen Blick" wide onClose={close}>
        <MarkdownText text={help} />
      </Dialog>
      <ConfirmHost />
    </>
  );
}

function NewProjectForm({ onDone }: { onDone: () => void }) {
  const error = useProjectStore((s) => s.error);
  const createProject = useProjectStore((s) => s.createProject);
  return (
    <form
      className="flex flex-col gap-4"
      onSubmit={async (event) => {
        event.preventDefault();
        const name = String(new FormData(event.currentTarget).get("name") ?? "");
        if (await createProject(name)) onDone();
      }}
    >
      <Field label="Name" error={error} input={(wiring) => <Input {...wiring} name="name" autoFocus placeholder="Mein Computer" />} />
      <Button type="submit" variant="primary" className="self-end">
        Anlegen
      </Button>
    </form>
  );
}

function ConfirmHost() {
  const question = useConfirmStore((s) => s.question);
  const answer = useConfirmStore((s) => s.answer);
  return (
    <ConfirmDialog
      open={question !== null}
      title={question?.title ?? ""}
      description={question?.description ?? ""}
      confirmLabel={question?.confirmLabel ?? ""}
      danger={question?.tone === "danger"}
      onAnswer={answer}
    />
  );
}
