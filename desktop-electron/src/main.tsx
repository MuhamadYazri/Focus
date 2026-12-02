import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./index.css";
import { App } from "./App";
import { MiniIsland } from "./MiniIsland";

const isMini =
  new URLSearchParams(window.location.search).get("window") === "mini";

createRoot(document.getElementById("root")!).render(
  <StrictMode>{isMini ? <MiniIsland /> : <App />}</StrictMode>,
);
