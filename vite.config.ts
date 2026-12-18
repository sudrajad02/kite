import path from "node:path";
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig({
  plugins: [tailwindcss(), svelte()],
  resolve: {
    alias: {
      $lib: path.resolve(import.meta.dirname, "src/lib"),
    },
  },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  envPrefix: ["VITE_", "TAURI_"],
  build: {
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [
            {
              name: "codemirror-lang",
              test: /node_modules[\\/](?:@codemirror[\\/]lang-|@lezer)/,
              priority: 25,
            },
            {
              name: "codemirror",
              test: /node_modules[\\/](?:@codemirror|style-mod|w3c-keyname|crelt)/,
              priority: 20,
            },
            {
              name: "icons",
              test: /node_modules[\\/]lucide-svelte/,
              priority: 15,
            },
          ],
        },
      },
    },
  },
});
