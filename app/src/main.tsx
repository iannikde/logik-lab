import "./tokens/tokens.css";

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { configureCore, workerTransport } from "./requests/client";
import { AppShell } from "./screens/app-shell";
import { connectStores } from "./store/connect-stores";
import { useLessonStore } from "./store/lesson-store";
import { useProjectStore } from "./store/project-store";

configureCore(workerTransport());
connectStores();
void useLessonStore.getState().load();
void useProjectStore.getState().boot();

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <AppShell />
    </StrictMode>,
  );
}
