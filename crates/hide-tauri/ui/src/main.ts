// The window of HIDE para Windows and HIDE para Linux: Ocultar, Extrair and Contactos in a tab
// list, chosen with a click, Ctrl+1, Ctrl+2 and Ctrl+3, or the arrows on the tabs. Each section
// keeps what it has while another is shown: it is only hidden.
import { sections, sectionForShortcut, sectionNextTo, type Section } from "./sections.ts";

const tab = (section: Section) => document.getElementById(`separador-${section}`) as HTMLButtonElement;
const panel = (section: Section) => document.getElementById(section) as HTMLElement;

let chosen: Section = "ocultar";

function choose(section: Section, focus = false) {
  chosen = section;
  for (const each of sections) {
    const isChosen = each === section;
    tab(each).setAttribute("aria-selected", String(isChosen));
    tab(each).tabIndex = isChosen ? 0 : -1;
    panel(each).hidden = !isChosen;
  }
  if (focus) tab(section).focus();
}

for (const section of sections) {
  tab(section).addEventListener("click", () => choose(section));
  tab(section).addEventListener("keydown", (event) => {
    const next = sectionNextTo(chosen, event.key);
    if (next === undefined) return;
    event.preventDefault();
    choose(next, true);
  });
}

document.addEventListener("keydown", (event) => {
  const section = sectionForShortcut(event);
  if (section === undefined) return;
  event.preventDefault();
  choose(section);
});
