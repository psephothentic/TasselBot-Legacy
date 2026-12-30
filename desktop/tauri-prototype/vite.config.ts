import { defineConfig } from "vite";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: [
      { find: /^@rakazo\/contracts$/, replacement: new URL("./src/vendor/rakazo/contracts/index.ts", import.meta.url).pathname },
      { find: /^@rakazo\/core\/(.+)$/, replacement: new URL("./src/vendor/rakazo/core", import.meta.url).pathname + "/$1" },
      { find: /^@rakazo\/core$/, replacement: new URL("./src/vendor/rakazo/core/index.ts", import.meta.url).pathname },
      { find: /^@rakazo\/logging\/best-effort$/, replacement: new URL("./src/vendor/rakazo/logging/best-effort.ts", import.meta.url).pathname },
      { find: /^@rakazo\/ui-tokens\/css$/, replacement: new URL("./src/vendor/rakazo/ui-tokens/tokens.css", import.meta.url).pathname },
      { find: /^@rakazo\/ui-tokens\/(.+)$/, replacement: new URL("./src/vendor/rakazo/ui-tokens", import.meta.url).pathname + "/$1" },
      { find: /^@rakazo\/ui-tokens$/, replacement: new URL("./src/vendor/rakazo/ui-tokens/index.ts", import.meta.url).pathname },
      { find: /^@rakazo\/ui-web\/(.+)$/, replacement: new URL("./src/vendor/rakazo/ui-web", import.meta.url).pathname + "/$1" },
      { find: /^@rakazo\/ui-web$/, replacement: new URL("./src/vendor/rakazo/ui-web/index.ts", import.meta.url).pathname },
    ],
  },
  clearScreen: false,
  server: {
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
});
