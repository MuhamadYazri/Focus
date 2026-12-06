import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./index.css";
import { App } from "./App";
import { MiniIsland } from "./MiniIsland";
import { ReminderPopup } from "./ReminderPopup";

const winMode = new URLSearchParams(window.location.search).get("window");

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    {winMode === "mini" ? (
      <MiniIsland />
    ) : winMode === "reminder" ? (
      <ReminderPopup />
    ) : (
      <App />
    )}
  </StrictMode>,
);
