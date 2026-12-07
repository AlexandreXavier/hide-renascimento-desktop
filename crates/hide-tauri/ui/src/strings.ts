// The texts of the app come from HIDE/Localizable.xcstrings, the catalog of the iPhone and the Mac.
// Its keys are the Portuguese texts, and the same keys are looked up here. `tablesOf` turns the
// catalog into one table per language while the interface is built (vite.config.ts); the language
// is the system's, as `appLanguage` chooses it.

/** The languages of the app, as the catalog names them. */
export const languages = ["pt-PT", "en", "es"] as const;
export type Language = (typeof languages)[number];

/** What a string catalog of Xcode holds, as far as the app reads it. */
export interface Catalog {
  strings: Record<
    string,
    { localizations?: Partial<Record<string, { stringUnit?: { state?: string; value?: string } }>> }
  >;
}

export type Table = Record<string, string>;

/** Each language's texts by key. A text not yet translated is its key, the Portuguese text. */
export function tablesOf(catalog: Catalog): Record<Language, Table> {
  const tables = { "pt-PT": {}, en: {}, es: {} } as Record<Language, Table>;
  for (const [key, entry] of Object.entries(catalog.strings)) {
    for (const language of languages) {
      const unit = entry.localizations?.[language]?.stringUnit;
      tables[language][key] = unit?.state === "translated" && unit.value ? unit.value : key;
    }
  }
  return tables;
}

/**
 * `template` with its arguments in place: `%@` takes the next one, and `%1$@` the one it names, as
 * the translations into English and Spanish write them.
 */
export function format(template: string, args: readonly string[]): string {
  let next = 0;
  return template.replace(/%(?:(\d+)\$)?@/g, (_, position: string | undefined) =>
    args[position === undefined ? next++ : Number(position) - 1] ?? "",
  );
}

/**
 * The language of the app on a system whose preferred languages are `preferred`, the first first:
 * the first that the app speaks, else English. Any Portuguese is the app's, which is Portugal's.
 */
export function appLanguage(preferred: readonly string[]): Language {
  for (const name of preferred) {
    const primary = primaryOf(name);
    if (primary === "pt") return "pt-PT";
    if (primary === "en" || primary === "es") return primary;
  }
  return "en";
}

/**
 * How numbers are written in `language`, the app's, on a system whose preferred languages are
 * `preferred`, as on the Mac. On a system that speaks the app's language it is the system's own
 * way, with its region: Mexico's Spanish groups four digits, Spain's does not. On a system in
 * another language it is that of the app's language: the system's region would write English
 * with French grouping.
 */
export function numberFormat(preferred: readonly string[], language: Language): Intl.NumberFormat {
  const system = preferred[0];
  const tag = system !== undefined && primaryOf(system) === primaryOf(language) ? bcp47(system) : language;
  try {
    return new Intl.NumberFormat(tag, { maximumFractionDigits: 0 });
  } catch {
    // A name the webview does not take.
    return new Intl.NumberFormat(language, { maximumFractionDigits: 0 });
  }
}

/** The language of a name such as «pt-PT», «es-419» or «es_MX.UTF-8», without its region. */
function primaryOf(name: string): string {
  return name.split(/[-_.@]/)[0].toLowerCase();
}

/** A name as Linux writes it («es_MX.UTF-8») as the web writes it («es-MX»). */
function bcp47(name: string): string {
  return name.split(/[.@]/)[0].replace(/_/g, "-");
}
