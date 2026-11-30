//! The contacts in the HIDE web's format, both ways (issue #1, «Leitura pela HIDE web»): the web
//! reads the `contactos.json` the Rust engine wrote, and the engine reads the one the web wrote
//! after saving one more contact, verified.
//!
//! It needs Node and a checkout of the HIDE web next to this repository, or at `HIDE_WEB`. Without
//! the checkout, the test says so and passes.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use hide_core::{Contacts, Identity, MemoryIdentityStorage};
use hide_macos::FileContactsStorage;
use serde_json::{Value, json};

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn web() -> PathBuf {
    std::env::var_os("HIDE_WEB")
        .map(PathBuf::from)
        .unwrap_or_else(|| repository().join("../hide-web"))
}

fn web_code(label: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/web/index.json");
    let index: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    index["testIdentities"][label]["code"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn the_web_reads_the_contacts_the_engine_wrote_and_the_engine_reads_the_webs() {
    let web = web();
    if !web.join("tests/helpers.mjs").exists() {
        eprintln!("no HIDE web checkout at {}: skipped", web.display());
        return;
    }
    let folder = std::env::temp_dir().join(format!("hide-web-contacts-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    let file = folder.join("contactos.json");
    let contacts = || {
        Contacts::new(
            FileContactsStorage::new(file.clone()),
            Identity::new(MemoryIdentityStorage::new()),
        )
    };
    let mine = contacts();
    let rui = mine
        .add(&web_code("destinatario"), "Rui \"o\" Ângelo")
        .unwrap();
    mine.set_verified(&rui, true).unwrap();
    mine.add(&web_code("remetente"), "ana").unwrap();

    let output = Command::new("/usr/bin/env")
        .arg("node")
        .arg(repository().join("scripts/web-contacts.mjs"))
        .arg(&web)
        .arg(&file)
        .arg(web_code("terceira"))
        .arg("Eva da web")
        .output()
        .expect("node runs");
    assert!(
        output.status.success(),
        "scripts/web-contacts.mjs failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let answer: Value = serde_json::from_slice(&output.stdout).expect("JSON");
    assert_eq!(
        answer["read"],
        json!([
            { "code": web_code("remetente"), "name": "ana", "verified": false },
            { "code": web_code("destinatario"), "name": "Rui \"o\" Ângelo", "verified": true },
        ])
    );

    fs::write(&file, answer["written"].as_str().unwrap()).unwrap();
    let read: Vec<(String, String, bool)> = contacts()
        .all()
        .unwrap()
        .iter()
        .map(|c| (c.code().to_owned(), c.name().to_owned(), c.is_verified()))
        .collect();
    let _ = fs::remove_dir_all(&folder);
    assert_eq!(
        read,
        [
            (web_code("remetente"), "ana".to_owned(), false),
            (web_code("terceira"), "Eva da web".to_owned(), true),
            (
                web_code("destinatario"),
                "Rui \"o\" Ângelo".to_owned(),
                true
            ),
        ]
    );
}
