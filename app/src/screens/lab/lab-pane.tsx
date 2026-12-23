import { Cpu, DraftingCompass, Monitor as MonitorIcon, Table2 } from "lucide-react";

import { useCheckStore } from "../../store/check-store";
import { useLabStore } from "../../store/lab-store";
import { useUiStore } from "../../store/ui-store";
import { TabBar } from "../../ui/tab-bar";
import { DevicesView } from "./devices-view";
import { MemoryView } from "./memory-view";
import { PlanView } from "./plan-view";
import { PortsBar } from "./ports-bar";
import { RunBar } from "./run-bar";
import { TableView } from "./table-view";

/** Rechte Seite: der Chip, an dem gerade gearbeitet wird, zum Ansehen und Ausprobieren. */
export function LabPane() {
  const lab = useUiStore((s) => s.lab);
  const setLab = useUiStore((s) => s.setLab);
  const opened = useLabStore((s) => s.opened);
  const hasTable = useLabStore((s) => s.table !== null);
  const chip = useLabStore((s) => s.chip);
  const known = useCheckStore((s) => s.version > 0);

  if (!opened || !chip) {
    return (
      <section
        aria-label="Labor"
        className="on-board flex min-h-0 min-w-0 flex-1 items-center justify-center bg-board p-8 text-center text-board-print"
      >
        <p className="max-w-xs">
          {known ? "Sobald eine Datei einen Chip enthält, siehst du hier seinen Schaltplan." : "Der Schaltplan wird gezeichnet …"}
        </p>
      </section>
    );
  }
  return (
    <section aria-label={`Labor für ${chip.name}`} className="on-board flex min-h-0 min-w-0 flex-1 flex-col bg-board text-board-print">
      <RunBar />
      <TabBar
        label="Ansicht"
        tone="board"
        active={lab}
        onSelect={setLab}
        className="border-b border-board-part px-2"
        tabs={[
          { id: "devices", label: "Geräte", icon: MonitorIcon, hidden: opened.devices.length === 0 },
          { id: "plan", label: "Schaltplan", icon: DraftingCompass },
          { id: "table", label: "Wahrheitstabelle", icon: Table2, hidden: !hasTable },
          { id: "memory", label: "Speicher", icon: Cpu, hidden: opened.mems.length === 0 },
        ]}
      />
      {lab === "devices" && <DevicesView />}
      {lab === "plan" && <PlanView />}
      {lab === "table" && <TableView />}
      {lab === "memory" && <MemoryView />}
      {opened.devices.length === 0 && <PortsBar />}
    </section>
  );
}
