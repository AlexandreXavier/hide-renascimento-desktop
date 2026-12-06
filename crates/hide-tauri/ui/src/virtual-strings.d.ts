// The tables of texts, one per language, that vite.config.ts makes of HIDE/Localizable.xcstrings.
declare module "virtual:strings" {
  const tables: Record<import("./strings.ts").Language, import("./strings.ts").Table>;
  export default tables;
}
