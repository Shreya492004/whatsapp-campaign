import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
// Base styles first so feature stylesheets (imported by App) can override them.
import "./styles.css";
import "./components.css";
import App from "./App";

const rootElement = document.getElementById("root");

if (!rootElement) {
  throw new Error("Could not find the root element.");
}

createRoot(rootElement).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
