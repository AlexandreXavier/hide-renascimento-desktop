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

fn catalog() -> Value {
    let path = crate_dir().join("../../HIDE/Localizable.xcstrings");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).expect("Localizable.xcstrings is JSON")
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

/// The literal of each `tr("…")` in the code of the crate's sources (comments left out), also
/// when rustfmt puts a long literal on the line after `tr(`.
fn keys_in_sources() -> Vec<String> {
    let mut files = Vec::new();
    rust_files(&crate_dir().join("src"), &mut files);
    let mut keys = Vec::new();
    for file in files {
        let source = fs::read_to_string(&file).unwrap();
        let code: Vec<&str> = source
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect();
        let code = code.join("\n");
        for (i, opening) in code.match_indices("tr(") {
            let before = code[..i].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let rest = code[i + opening.len()..].trim_start();
            let Some(rest) = rest.strip_prefix('"') else {
                continue;
            };
            let end = rest.find('"').expect("a tr(\"…\") literal ends");
            keys.push(rest[..end].to_string());
        }
    }
    keys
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
