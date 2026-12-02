//! No word the glossary avoids appears in the interface, in any of its three languages.
//!
//! The words are read from GLOSSARY.md itself: the «_Avoid_» lines in Portuguese, and the two
//! «_Avoid_» columns of the table in English and Spanish. The texts are every translation of
//! HIDE/Localizable.xcstrings and HIDE/InfoPlist.xcstrings.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

fn repository_file(path: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A word, or words, the glossary avoids in one language.
#[derive(Debug)]
struct Avoided {
    language: &'static str,
    term: String,
    /// Avoided as a name of an operation, so it is also avoided conjugated.
    verb: bool,
}

/// The terms of a list separated by commas.
fn terms(list: &str) -> impl Iterator<Item = String> + '_ {
    list.split(',')
        .map(|term| term.trim().to_lowercase())
        .filter(|term| !term.is_empty())
}

/// The words the glossary avoids, but for those it approves as another concept's term in the same
/// language: «HIDE web» is avoided as the name of the site, and is the name of the HIDE web.
fn avoided() -> Vec<Avoided> {
    let glossary = repository_file("GLOSSARY.md");
    let mut avoided = Vec::new();
    let mut approved: Vec<(&str, String)> = Vec::new();
    for line in glossary.lines() {
        if let Some(term) = line.strip_prefix("**").and_then(|l| l.strip_suffix("**:")) {
            approved.push(("pt-PT", term.to_lowercase()));
        }
        if let Some(list) = line.strip_prefix("_Avoid_:") {
            avoided.extend(terms(list).map(|term| Avoided {
                language: "pt-PT",
                term,
                verb: false,
            }));
        }
        // | Português | Inglês | _Avoid_ (inglês) | Espanhol | _Avoid_ (espanhol) |
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        if let [_, portuguese, english, not_english, spanish, not_spanish, _] = cells[..]
            && !portuguese.starts_with("---")
            && portuguese != "Português"
        {
            // The two operations are verbs.
            let verb = ["Ocultar", "Extrair"].contains(&portuguese);
            for (language, term, list) in
                [("en", english, not_english), ("es", spanish, not_spanish)]
            {
                approved.push((language, term.to_lowercase()));
                avoided.extend(terms(list).map(|term| Avoided {
                    language,
                    term,
                    verb,
                }));
            }
        }
    }
    avoided.retain(|a| {
        !approved
            .iter()
            .any(|(l, t)| *l == a.language && *t == a.term)
    });
    avoided
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

/// Whether `word` is `avoided`, in the singular or the plural, or, for a verb, conjugated: any
/// word that starts as it does before its ending («encod» of «encode», «cifr» of «cifrar»).
fn is_word(word: &str, avoided: &str, verb: bool) -> bool {
    if verb {
        let stem = avoided
            .strip_suffix("ar")
            .or_else(|| avoided.strip_suffix('e'))
            .unwrap_or(avoided);
        return word.starts_with(stem);
    }
    let plural_of = |ending: &str, plural: &str| {
        avoided
            .strip_suffix(ending)
            .is_some_and(|stem| word.strip_prefix(stem) == Some(plural))
    };
    word == avoided
        || word.strip_prefix(avoided).is_some_and(|more| more == "s" || more == "es")
        // The Portuguese plurals that change the end of the word.
        || plural_of("ão", "ões")
        || plural_of("al", "ais")
        || plural_of("agem", "agens")
}

/// The words the glossary avoids that `text`, in `language`, uses.
fn avoided_in(text: &str, language: &str, avoided: &[Avoided]) -> Vec<String> {
    let mut words = words(text);
    // «To address a message» is the verb of the approved «addressed message», not the «address»
    // avoided as a name of the code.
    if language == "en" {
        for at in 0..words.len() {
            let verb = words[at] == "address"
                && words.get(at + 1).is_some_and(|w| w.starts_with("message"));
            if verb {
                words[at].clear();
            }
        }
    }
    avoided
        .iter()
        .filter(|a| a.language == language)
        .filter(|a| {
            let term = self::words(&a.term);
            words.windows(term.len()).any(|window| {
                window
                    .iter()
                    .zip(&term)
                    .all(|(word, avoided)| is_word(word, avoided, a.verb))
            })
        })
        .map(|a| a.term.clone())
        .collect()
}

#[test]
fn the_glossary_gives_the_words_to_avoid_in_the_three_languages() {
    let avoided = avoided();
    let has = |language: &str, term: &str| {
        avoided
            .iter()
            .any(|a| a.language == language && a.term == term)
    };
    for (language, term) in [
        ("pt-PT", "mensagem cifrada"),
        ("pt-PT", "utilizador"),
        ("en", "encrypt"),
        ("en", "extract"),
        ("es", "usuario"),
        ("es", "revelar"),
    ] {
        assert!(has(language, term), "{language}: {term:?}");
    }
    // Approved names of other concepts.
    assert!(!has("pt-PT", "hide web"));
    assert!(!has("pt-PT", "site"));
    assert!(!has("en", "website"));
}

#[test]
fn a_word_the_glossary_avoids_is_found_in_a_text() {
    let avoided = avoided();
    for (language, text, term) in [
        ("pt-PT", "Uma mensagem cifrada.", Some("mensagem cifrada")),
        (
            "pt-PT",
            "Duas mensagens cifradas.",
            Some("mensagem cifrada"),
        ),
        ("pt-PT", "Para os utilizadores.", Some("utilizador")),
        ("pt-PT", "Escolha uma imagem de cobertura.", None),
        ("en", "The message was encrypted.", Some("encrypt")),
        ("en", "Extracting…", Some("extract")),
        ("en", "Paste the person's address.", Some("address")),
        ("en", "You can address messages to them.", None),
        ("en", "An addressed message.", None),
        ("es", "Mensaje cifrado.", Some("cifrar")),
        ("es", "Tus cuentas.", Some("cuenta")),
        ("es", "Elige una imagen.", None),
    ] {
        let found = avoided_in(text, language, &avoided);
        match term {
            Some(term) => assert!(found.iter().any(|f| f == term), "{text:?}: {found:?}"),
            None => assert!(found.is_empty(), "{text:?}: {found:?}"),
        }
    }
}

#[test]
fn no_text_of_the_interface_uses_a_word_the_glossary_avoids() {
    let avoided = avoided();
    let mut found = Vec::new();
    let mut texts = 0;
    for path in ["HIDE/Localizable.xcstrings", "HIDE/InfoPlist.xcstrings"] {
        let catalog: Value =
            serde_json::from_str(&repository_file(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        for (key, entry) in catalog["strings"]
            .as_object()
            .expect("a catalog has strings")
        {
            for language in ["pt-PT", "en", "es"] {
                let Some(text) = entry["localizations"][language]["stringUnit"]["value"].as_str()
                else {
                    continue;
                };
                texts += 1;
                for term in avoided_in(text, language, &avoided) {
                    found.push(format!("{path}, {key:?}, {language}: {term:?} in {text:?}"));
                }
            }
        }
    }
    assert!(texts > 300, "only {texts} texts were read");
    assert!(
        found.is_empty(),
        "words the glossary avoids:\n{}",
        found.join("\n")
    );
}

/// The words of the Mac App Store page, in English and in Spanish, are the glossary's too: the
/// name, the subtitle, the keywords, the promotional text and the description (Portuguese has
/// none yet).
#[test]
fn the_texts_of_the_store_page_use_no_word_the_glossary_avoids() {
    let avoided = avoided();
    let listing = repository_file("docs/app-store-listing.md");
    let mut found = Vec::new();
    for (heading, language) in [("English (U.K.)", "en"), ("Español (España)", "es")] {
        let section: Vec<&str> = listing
            .lines()
            .skip_while(|line| *line != format!("## {heading}"))
            .skip(1)
            .take_while(|line| !line.starts_with("## "))
            .collect();
        assert!(
            section.len() > 20,
            "{heading}: the texts of the page are missing"
        );
        // Keywords are words of their own, split at commas by `words`.
        for term in avoided_in(&section.join("\n"), language, &avoided) {
            found.push(format!("{heading}: {term:?}"));
        }
    }
    assert!(
        found.is_empty(),
        "words the glossary avoids in the store page:\n{}",
        found.join("\n")
    );
}
