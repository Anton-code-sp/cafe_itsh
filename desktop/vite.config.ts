import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

/** Mismo origen en desarrollo de navegador; en Tauri la URL la da el núcleo. */
export default defineConfig({
  plugins: [react(), tailwindcss()],
  // Las páginas viven en frontend/: un solo React en el bundle del escritorio.
  resolve: {
    dedupe: ["react", "react-dom", "react-router-dom"],
  },
  server: {
    proxy: {
      "/api": "http://localhost:3001",
    },
  },
});
