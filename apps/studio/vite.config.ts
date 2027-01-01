import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  // Relative, so that the same files work on a web page, in Tauri and inside the IDE.
  base: "./",
  server: { port: 1420, strictPort: true, fs: { allow: ["../.."] } },
  build: {
    target: "es2023",
    // The desktop app serves these pages with a policy that refuses fonts inside a style sheet.
    assetsInlineLimit: 0,
    chunkSizeWarningLimit: 1200,
    rolldownOptions: { input: { index: "index.html", stage: "stage.html" } },
  },
});
