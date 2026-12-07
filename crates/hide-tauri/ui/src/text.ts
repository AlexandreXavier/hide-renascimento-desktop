// The texts of the window in the app's language, from the tables vite.config.ts makes of
// HIDE/Localizable.xcstrings while the interface is built. A text is looked up by its key, the
// Portuguese text, as on the iPhone and the Mac.
import tables from "virtual:strings";
import { appLanguage, format, numberFormat, type Language } from "./strings.ts";

let language: Language = "en";
let numbers = numberFormat([], language);

/** Speaks the first of the system's `preferred` languages that the app speaks, else English. */
export function speak(preferred: readonly string[]) {
  language = appLanguage(preferred);
  numbers = numberFormat(preferred, language);
  document.documentElement.lang = language;
}

/** `value` written as the app's language writes numbers, with its grouping. */
export function number(value: number): string {
  return numbers.format(value);
}

/** The text of `key` in the app's language, with `args` in place of its %@. */
export function tr(key: string, ...args: string[]): string {
  return format(tables[language][key] ?? key, args);
}

/**
 * Gives the page's elements their texts: data-tr names an element's text, data-tr-label its
 * accessible name, data-tr-alt an image's description.
 */
export function translatePage() {
  for (const element of document.querySelectorAll<HTMLElement>("[data-tr]")) {
    element.textContent = tr(element.dataset.tr!);
  }
  for (const element of document.querySelectorAll<HTMLElement>("[data-tr-label]")) {
    element.setAttribute("aria-label", tr(element.dataset.trLabel!));
  }
  for (const element of document.querySelectorAll<HTMLImageElement>("img[data-tr-alt]")) {
    element.alt = tr(element.dataset.trAlt!);
  }
  for (const element of document.querySelectorAll<HTMLInputElement>("input[data-tr-placeholder]")) {
    element.placeholder = tr(element.dataset.trPlaceholder!);
  }
}
