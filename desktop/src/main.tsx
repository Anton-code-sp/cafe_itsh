/**
 * Entrada mínima del escritorio (US4, T042).
 *
 * Reutiliza la aplicación de `frontend/` sin copiar páginas: Tauri sirve este
 * bundle por su protocolo local y BrowserRouter sigue gestionando `/admin`,
 * `/caja` y `/cocina` con el mismo código que la web.
 */
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "../../frontend/src/index.css";
import App from "../../frontend/src/App";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
