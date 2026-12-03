//! The texts of the Mac App Store page, docs/app-store-listing.md: the fields of the record it
//! shares with the iPhone and the iPad (ADR-0002), and, in English (U.K.) and Spanish, the texts
//! that are the Mac's own, within the limits of App Store Connect. In Portuguese, which has no name
//! or subtitle of its own while the July app keeps the name, they are the three texts.
//! That the texts keep to the glossary's words is checked in glossary.rs.

use std::fs;
use std::path::PathBuf;

fn listing() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/app-store-listing.md");
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// What is under the heading «## `heading`», up to the next heading of its level.
fn section(listing: &str, heading: &str) -> String {
    let mut lines = listing.lines();
    let found = lines.by_ref().any(|line| line == format!("## {heading}"));
    assert!(found, "no section «{heading}»");
    lines
        .take_while(|line| !line.starts_with("## "))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The text of a field of a language: what follows its «**Name:**» label, on the same line or on
/// the paragraphs below, up to the next label.
fn field(section: &str, name: &str) -> String {
    let label = format!("**{name}:**");
    let mut lines = section.lines();
    let first = lines
        .by_ref()
        .find_map(|line| line.strip_prefix(&label))
        .unwrap_or_else(|| panic!("no field «{name}»"));
    let mut text = vec![first.trim().to_string()];
    for line in lines.take_while(|line| !line.starts_with("**")) {
        text.push(line.to_string());
    }
    text.join("\n").trim().to_string()
}

/// A cell of the table of the fields shared by every language.
fn shared(listing: &str, name: &str) -> String {
    listing
        .lines()
        .find_map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            match cells[..] {
                [_, field, value, _] if field == name => Some(value.to_string()),
                _ => None,
            }
        })
        .unwrap_or_else(|| panic!("no shared field «{name}»"))
}

const ENGLISH: &str = "English (U.K.)";
const SPANISH: &str = "Español (España)";

#[test]
fn the_page_of_the_mac_is_the_record_of_the_iphone_and_the_ipad() {
    let listing = listing();
    // ADR-0002: the same bundle ID, the same name, the same label.
    assert_eq!(shared(&listing, "Bundle ID"), "`uk.hideapp.hide`");
    assert_eq!(shared(&listing, "Primary language"), "English (U.K.)");
    assert_eq!(shared(&listing, "Privacy label"), "Data Not Collected");
    assert_eq!(shared(&listing, "Primary category"), "Utilities");
    assert_eq!(
        shared(&listing, "Copyright"),
        "2026 José Alexandre Almeida Xavier"
    );
    let encryption = shared(&listing, "Encryption");
    assert!(encryption.contains("secp256k1"), "{encryption}");
    assert!(
        encryption.contains("ITSAppUsesNonExemptEncryption"),
        "{encryption}"
    );
    assert!(encryption.contains("France"), "{encryption}");
    assert_eq!(shared(&listing, "Minimum macOS"), "12.0");
    assert_eq!(
        shared(&listing, "Architectures"),
        "Apple silicon and Intel (universal)"
    );
}

#[test]
fn the_urls_are_the_macs_support_page_and_the_records_privacy_policy() {
    let listing = listing();
    assert_eq!(
        shared(&listing, "Support URL"),
        "https://www.hideapp.uk/support/mac"
    );
    assert_eq!(
        shared(&listing, "Privacy policy URL"),
        "https://www.hideapp.uk/privacy/ios"
    );
    assert_eq!(shared(&listing, "Marketing URL"), "https://www.hideapp.uk");
}

#[test]
fn the_screenshots_are_the_ones_of_the_script_in_the_size_the_store_takes() {
    let screenshots = shared(&listing(), "Screenshots");
    assert!(screenshots.contains("2880 × 1800"), "{screenshots}");
    assert!(
        screenshots.contains("scripts/screenshots/make.sh"),
        "{screenshots}"
    );
}

#[test]
fn every_text_is_within_the_limits_of_app_store_connect() {
    let listing = listing();
    // Counted as App Store Connect counts: characters, not bytes (the Spanish has accents).
    let limits = [
        ("Name", 30),
        ("Subtitle", 30),
        ("Promotional text", 170),
        ("Keywords", 100),
        ("Description", 4000),
    ];
    for language in [ENGLISH, SPANISH] {
        let section = section(&listing, language);
        for (name, limit) in limits {
            let text = field(&section, name);
            let length = text.chars().count();
            assert!(length > 0, "{language}: {name} is empty");
            assert!(
                length <= limit,
                "{language}: {name} has {length} characters, the limit is {limit}"
            );
        }
    }
}

#[test]
fn the_keywords_are_words_separated_by_commas_with_no_space_to_waste() {
    let listing = listing();
    for language in [ENGLISH, SPANISH] {
        let keywords = field(&section(&listing, language), "Keywords");
        assert!(
            !keywords.contains(", ") && !keywords.contains(' '),
            "{language}: {keywords}"
        );
        let words: Vec<&str> = keywords.split(',').collect();
        let mut distinct = words.clone();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(
            words.len(),
            distinct.len(),
            "{language}: a word is repeated: {keywords}"
        );
        // The name and the subtitle are already searched.
        for word in words {
            assert!(!word.is_empty(), "{language}: {keywords}");
            assert!(
                !["hide", "mensajes", "messages"].contains(&word.to_lowercase().as_str()),
                "{language}: {word}"
            );
        }
    }
}

#[test]
fn the_name_and_the_subtitle_are_those_of_the_shared_record() {
    let listing = listing();
    let english = section(&listing, ENGLISH);
    assert_eq!(field(&english, "Name"), "HIDE-Messages in Images");
    assert_eq!(field(&english, "Subtitle"), "Text hidden in your photos");
    let spanish = section(&listing, SPANISH);
    assert_eq!(field(&spanish, "Name"), "HIDE-Mensajes en Imágenes");
    assert_eq!(field(&spanish, "Subtitle"), "Texto oculto en tus fotos");
}

#[test]
fn the_description_says_what_the_mac_does_and_keeps_to_it() {
    let listing = listing();
    for (language, must) in [
        (
            ENGLISH,
            vec![
                "Open message",
                "Addressed message",
                "cover image",
                "drag",
                "⌘V",
                "Share",
                "PNG",
                "QR",
                "HIDE web",
                "HIDE for iPhone and iPad",
                "belongs to this Mac",
                "no backup",
                "macOS 12",
            ],
        ),
        (
            SPANISH,
            vec![
                "Mensaje abierto",
                "Mensaje dirigido",
                "imagen de cobertura",
                "arrastra",
                "⌘V",
                "Compartir",
                "PNG",
                "QR",
                "HIDE web",
                "HIDE para iPhone y iPad",
                "pertenece a este Mac",
                "copia de seguridad",
                "macOS 12",
            ],
        ),
    ] {
        let description = field(&section(&listing, language), "Description");
        for text in must {
            assert!(
                description.contains(text),
                "{language}: the description lacks «{text}»"
            );
        }
    }
}

#[test]
fn spanish_speaks_to_the_person_as_tu() {
    let spanish = section(&listing(), SPANISH);
    for text in [
        field(&spanish, "Promotional text"),
        field(&spanish, "Description"),
    ] {
        let lower = text.to_lowercase();
        let words: Vec<&str> = lower.split(|c: char| !c.is_alphabetic()).collect();
        // The forms of «usted», as whole words: «arrastres» is «tú».
        for formal in [
            "usted", "ustedes", "suyo", "suya", "elija", "escriba", "guarde", "arrastre", "pegue",
            "compare", "cree",
        ] {
            assert!(!words.contains(&formal), "«{formal}» is not «tú»: {text}");
        }
        assert!(words.contains(&"tu") || words.contains(&"tus"), "{text}");
    }
}

const PORTUGUESE: &str = "Português (Portugal)";

#[test]
fn portuguese_has_the_texts_of_the_mac_but_not_the_name_that_belongs_to_the_july_app() {
    let portuguese = section(&listing(), PORTUGUESE);
    for name in ["Name", "Subtitle"] {
        assert!(
            !portuguese.contains(&format!("**{name}:**")),
            "the name of the July app is not set here: {name}"
        );
    }
    for (name, limit) in [
        ("Promotional text", 170),
        ("Keywords", 100),
        ("Description", 4000),
    ] {
        let length = field(&portuguese, name).chars().count();
        assert!(length > 0, "{name} is empty");
        assert!(
            length <= limit,
            "{name} has {length} characters, the limit is {limit}"
        );
    }
}

#[test]
fn the_portuguese_description_says_what_the_mac_does_in_the_words_of_the_glossary() {
    let portuguese = section(&listing(), PORTUGUESE);
    let description = field(&portuguese, "Description");
    for text in [
        "Mensagem aberta",
        "Mensagem destinada",
        "imagem de cobertura",
        "arraste",
        "⌘V",
        "Partilhar",
        "PNG",
        "QR",
        "HIDE web",
        "HIDE para iPhone e iPad",
        "pertence a este Mac",
        "cópia de segurança",
        "macOS 12",
    ] {
        assert!(description.contains(text), "the description lacks «{text}»");
    }
    // «Endereçada» and «revelar» are the iPhone's older words.
    let lower = format!("{description}\n{}", field(&portuguese, "Promotional text")).to_lowercase();
    for old in ["endereçada", "revel", "esconder", "esconda"] {
        assert!(!lower.contains(old), "«{old}» is not the glossary's word");
    }
}
