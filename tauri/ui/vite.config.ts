import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// Tauri shell launcher: `index.html` stays the entry, source lives in
// `tauri/ui/src/`, and the bundle lands in `tauri/dist/` (gitignored).
// `tauri.conf.json` points `frontendDist` at `./dist`.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  // Relative asset URLs keep the bundle working from the custom
  // `tauri://localhost/` protocol as well as from a plain file path.
  base: "./",
  server: {
    port: 1420,
    strictPort: true,
  },
  build: {
    // Inline data URLs are blocked by the app's content security policy.
    assetsInlineLimit: 0,
    outDir: "../dist",
    emptyOutDir: true,
    target: "es2022",
  },
});
