// The interface, built into dist/, which hide-tauri embeds. The texts are HIDE/Localizable.xcstrings,
// the catalog of the iPhone and the Mac, turned here into one table per language, with the same
// keys: the module "virtual:strings".
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { defineConfig, type Plugin } from "vite";
import { tablesOf } from "./src/strings.ts";

const catalog = fileURLToPath(new URL("../../../HIDE/Localizable.xcstrings", import.meta.url));
const module = "virtual:strings";

function strings(): Plugin {
  return {
    name: "hide-strings",
    resolveId: (id) => (id === module ? `\0${module}` : undefined),
    load(id) {
      if (id !== `\0${module}`) return undefined;
      this.addWatchFile(catalog);
      const tables = tablesOf(JSON.parse(readFileSync(catalog, "utf8")));
      return `export default ${JSON.stringify(tables)};`;
    },
  };
}

export default defineConfig({
  plugins: [strings()],
  clearScreen: false,
  build: { outDir: "dist", emptyOutDir: true },
});
