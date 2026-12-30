import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "@fontsource-variable/bricolage-grotesque/opsz.css";
import App from "./App";
import "./styles.css";

async function start() {
  // `npm run dev` in a normal browser has no Rust side, so a simulated pair of earbuds steps in.
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
    const { installMock } = await import("./devMock");
    installMock();
  }
  const isPanel = getCurrentWindow().label === "panel";
  document.documentElement.dataset.view = isPanel ? "panel" : "main";

  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <App isPanel={isPanel} />
    </React.StrictMode>
  );
}

void start();
