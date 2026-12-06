// The texts of the app: HIDE/Localizable.xcstrings, the catalog of the iPhone and the Mac, turned
// into one table per language while the interface is built, with the same keys (the Portuguese
// texts). The language is the system's, as on the Mac: Portuguese, English or Spanish, else English.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { appLanguage, format, tablesOf, type Catalog } from "./strings.ts";

const catalog: Catalog = JSON.parse(
  readFileSync(new URL("../../../../HIDE/Localizable.xcstrings", import.meta.url), "utf8"),
);

const unit = (value: string) => ({ stringUnit: { state: "translated", value } });

test("each language has the catalog's keys, with its own texts", () => {
  const tables = tablesOf({
    strings: {
      "Extrair": { localizations: { en: unit("Reveal"), es: unit("Extraer"), "pt-PT": unit("Extrair") } },
      "Copiar": { localizations: { en: unit("Copy"), es: unit("Copiar"), "pt-PT": unit("Copiar") } },
    },
  });
  assert.deepEqual(tables.en, { Extrair: "Reveal", Copiar: "Copy" });
  assert.deepEqual(tables.es, { Extrair: "Extraer", Copiar: "Copiar" });
  assert.deepEqual(tables["pt-PT"], { Extrair: "Extrair", Copiar: "Copiar" });
});

test("a text not yet translated is shown as its key, which is the Portuguese text", () => {
  const tables = tablesOf({
    strings: {
      "Novo": { localizations: { en: { stringUnit: { state: "new", value: "" } }, "pt-PT": unit("Novo") } },
    },
  });
  assert.equal(tables.en["Novo"], "Novo");
  assert.equal(tables.es["Novo"], "Novo");
});

test("the catalog of the Mac gives the glossary's words", () => {
  const tables = tablesOf(catalog);
  assert.equal(tables.en["Extrair"], "Reveal");
  assert.equal(tables.es["Extrair"], "Extraer");
  assert.equal(tables.en["Ocultar"], "Hide");
  assert.equal(tables["pt-PT"]["Contactos"], "Contactos");
});

test("%@ takes the arguments in turn, and %1$@ names the one it takes", () => {
  assert.equal(format("%@ de %@ bytes", ["12", "578"]), "12 de 578 bytes");
  assert.equal(format("%1$@ of %2$@ bytes", ["12", "578"]), "12 of 578 bytes");
  assert.equal(format("%2$@, %1$@", ["a", "b"]), "b, a");
  assert.equal(format("Sem argumentos", []), "Sem argumentos");
});

test("the language is the first of the system's that the app speaks", () => {
  assert.equal(appLanguage(["pt-PT", "en-GB"]), "pt-PT");
  assert.equal(appLanguage(["fr-FR", "es-MX", "en-US"]), "es");
  assert.equal(appLanguage(["en-US", "pt-PT"]), "en");
});

// pt-PT is the only Portuguese of the app.
test("any Portuguese is the app's Portuguese", () => {
  assert.equal(appLanguage(["pt-BR"]), "pt-PT");
  assert.equal(appLanguage(["pt"]), "pt-PT");
});

test("a system in no language of the app has it in English", () => {
  assert.equal(appLanguage(["fr-FR", "de-DE"]), "en");
  assert.equal(appLanguage([]), "en");
});

// Linux names a language as POSIX does.
test("a language named as on Linux is understood", () => {
  assert.equal(appLanguage(["es_ES.UTF-8"]), "es");
  assert.equal(appLanguage(["PT_pt"]), "pt-PT");
});
