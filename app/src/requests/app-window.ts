import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

/**
 * Das Fenster der Desktop-App wartet beim Schließen, bis alles gespeichert ist. Klappt das nicht,
 * bleibt es einmal offen, damit die Meldung zu sehen ist. Beim zweiten Mal schließt es.
 */
export function saveBeforeClosing(save: () => Promise<boolean>): () => void {
  if (!isTauri()) return () => undefined;
  let warned = false;
  const listening = getCurrentWindow().onCloseRequested(async (event) => {
    if ((await save()) || warned) return;
    warned = true;
    event.preventDefault();
  });
  return () => void listening.then((stop) => stop());
}
