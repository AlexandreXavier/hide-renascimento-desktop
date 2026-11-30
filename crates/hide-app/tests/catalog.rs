//! Every text the app shows comes from HIDE/Localizable.xcstrings, in the three languages of the app.
//!
//! The texts are looked up with `tr("<the Portuguese text>")`, as `NSLocalizedString` does on the
//! iPhone, so this test reads each `tr("…")` in the sources and finds its key in the catalog.

use std::fs;
use std::path::{Path, PathBuf};

use hide_app::Section;
use serde_json::Value;

const LANGUAGES: [&str; 3] = ["pt-PT", "en", "es"];

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A file of the repository, from its root.
fn repository_file(path: &str) -> String {
    let path = crate_dir().join("../..").join(path);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn string_catalog(path: &str) -> Value {
    serde_json::from_str(&repository_file(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn catalog() -> Value {
    string_catalog("HIDE/Localizable.xcstrings")
}

fn rust_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path);
        }
    }
}

/// A string literal of the code, and what comes before it, spaces left out.
struct Literal {
    before: String,
    text: String,
}

impl Literal {
    /// Whether the literal is the first argument of `call`, such as `tr(`, also when rustfmt puts
    /// it on the line after.
    fn is_argument_of(&self, call: &str) -> bool {
        self.before
            .strip_suffix(call)
            .is_some_and(|rest| !rest.ends_with(|c: char| c.is_alphanumeric() || c == '_'))
    }
}

/// The string literals of the crate's sources, comments left out.
fn literals_in_sources() -> Vec<Literal> {
    let mut files = Vec::new();
    rust_files(&crate_dir().join("src"), &mut files);
    let mut literals = Vec::new();
    for file in files {
        let source = fs::read_to_string(&file).unwrap();
        let code: Vec<&str> = source
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect();
        let code = code.join("\n");
        let mut from = 0;
        while let Some(opening) = code[from..].find('"').map(|at| from + at) {
            let mut escaped = false;
            let closing = code[opening + 1..].find(|c| {
                let closes = c == '"' && !escaped;
                escaped = c == '\\' && !escaped;
                closes
            });
            let closing = opening + 1 + closing.expect("a string literal ends");
            literals.push(Literal {
                before: code[..opening].trim_end().to_string(),
                text: code[opening + 1..closing].to_string(),
            });
            from = closing + 1;
        }
    }
    literals
}

/// The literal of each `tr("…")`.
fn keys_in_sources() -> Vec<String> {
    literals_in_sources()
        .into_iter()
        .filter(|literal| literal.is_argument_of("tr("))
        .map(|literal| literal.text)
        .collect()
}

#[test]
fn the_keys_are_found_in_the_code() {
    let keys = keys_in_sources();
    assert!(keys.iter().any(|k| k == "Copiar"));
    // A literal that rustfmt moved to the line after `tr(`.
    assert!(
        keys.iter()
            .any(|k| k.starts_with("Esta mensagem não é para si"))
    );
}

fn missing_translations(catalog: &Value, key: &str) -> Vec<&'static str> {
    let localizations = &catalog["strings"][key]["localizations"];
    LANGUAGES
        .into_iter()
        .filter(|language| {
            let unit = &localizations[*language]["stringUnit"];
            unit["state"] != "translated" || unit["value"].as_str().is_none_or(str::is_empty)
        })
        .collect()
}

#[test]
fn the_catalog_is_the_iphones_with_its_keys() {
    let catalog = catalog();
    assert_eq!(catalog["sourceLanguage"], "en");
    let strings = catalog["strings"].as_object().unwrap();
    // A few of the iPhone's keys, which the Mac keeps unchanged.
    for key in [
        "Ocultar",
        "Extrair",
        "Contactos",
        "Copiar",
        "Nova mensagem",
        "imagem",
    ] {
        assert!(strings.contains_key(key), "{key:?} is missing");
    }
}

#[test]
fn the_section_titles_are_in_the_three_languages() {
    let catalog = catalog();
    for section in Section::ALL {
        let key = section.title_key();
        assert_eq!(
            missing_translations(&catalog, key),
            [] as [&str; 0],
            "{key:?}"
        );
    }
}

#[test]
fn every_text_the_window_shows_is_in_the_three_languages() {
    let catalog = catalog();
    let keys = keys_in_sources();
    let missing: Vec<String> = keys
        .iter()
        .filter_map(|key| {
            let languages = missing_translations(&catalog, key);
            (!languages.is_empty()).then(|| format!("{key:?}: {}", languages.join(", ")))
        })
        .collect();
    assert!(
        missing.is_empty(),
        "add to HIDE/Localizable.xcstrings:\n{}",
        missing.join("\n")
    );
}

/// The names of the document types in Config/Info.plist, which Finder and the system show.
fn document_type_names() -> Vec<String> {
    let plist = repository_file("Config/Info.plist");
    plist
        .split("<key>CFBundleTypeName</key>")
        .skip(1)
        .map(|rest| {
            let name = rest.trim_start().strip_prefix("<string>");
            let name = name.and_then(|name| name.split_once("</string>"));
            name.expect("a type name is a <string>").0.to_string()
        })
        .collect()
}

/// InfoPlist.strings translates a document type's name under the name itself.
#[test]
fn the_document_type_names_are_in_the_three_languages() {
    let names = document_type_names();
    assert!(!names.is_empty(), "Config/Info.plist declares no type name");
    let catalog = string_catalog("HIDE/InfoPlist.xcstrings");
    for name in names {
        assert_eq!(
            missing_translations(&catalog, &name),
            [] as [&str; 0],
            "{name:?} in HIDE/InfoPlist.xcstrings"
        );
    }
}

/// The strings made from a literal that the person never reads, or that is the same in every
/// language: the app's name, a dash replaced at once, the Escape key, and identifiers.
const NEVER_TRANSLATED: [&str; 8] = [
    "HIDE",
    "—",
    "\\u{1b}",
    "main",
    "contacto",
    "checkmark.seal.fill",
    "uk.hideapp.hide.sections",
    "NSPOSIXErrorDomain",
];

/// A text that does not go through `tr` never reaches the catalog: no literal becomes an NSString
/// but those never translated, and no phrase is written in the code but for a crash or the log.
#[test]
fn no_text_is_written_outside_the_catalog() {
    let outside: Vec<String> = literals_in_sources()
        .into_iter()
        .filter(|literal| {
            let made_into_a_string = literal.is_argument_of("ns_string!(")
                || literal.is_argument_of("NSString::from_str(");
            let phrase = literal.text.contains(' ')
                || literal
                    .text
                    .chars()
                    .any(|c| c.is_alphabetic() && !c.is_ascii());
            let translated_or_never_shown = ["tr(", "expect(", "eprintln!("]
                .iter()
                .any(|call| literal.is_argument_of(call));
            (made_into_a_string && !NEVER_TRANSLATED.contains(&literal.text.as_str()))
                || (phrase && !translated_or_never_shown)
        })
        .map(|literal| literal.text)
        .collect();
    assert_eq!(outside, [] as [&str; 0], "look these up with tr(\"…\")");
}
