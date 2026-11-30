//! The other direction for codes: the HIDE web saves as a contact the link of an identity the Rust
//! engine created, with the same code (issue #1, «Leitura pela HIDE web»), as IdentityTests.swift's
//! WebAcceptsCodeTests do on the iPhone.
//!
//! It needs Node and a checkout of the HIDE web next to this repository, or at `HIDE_WEB`. Without
//! the checkout, the test says so and passes.

use std::path::PathBuf;
use std::process::Command;

use hide_core::{Identity, MemoryIdentityStorage};
use serde_json::Value;

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn web() -> PathBuf {
    std::env::var_os("HIDE_WEB")
        .map(PathBuf::from)
        .unwrap_or_else(|| repository().join("../hide-web"))
}

#[test]
fn the_web_saves_the_link_of_a_new_identity_as_a_contact_with_the_same_code() {
    let web = web();
    if !web.join("tests/helpers.mjs").exists() {
        eprintln!("no HIDE web checkout at {}: skipped", web.display());
        return;
    }
    let code = Identity::new(MemoryIdentityStorage::new())
        .create()
        .unwrap();
    let output = Command::new("/usr/bin/env")
        .arg("node")
        .arg(repository().join("scripts/web-contact.mjs"))
        .arg(&web)
        .arg(Identity::link(&code))
        .output()
        .expect("node runs");
    assert!(
        output.status.success(),
        "scripts/web-contact.mjs failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved: Value = serde_json::from_slice(&output.stdout).expect("JSON");
    assert_eq!(saved["error"], Value::Null, "{saved}");
    assert_eq!(saved["code"], code.as_str());
    let public_key = saved["publicKey"].as_str().unwrap_or_default();
    assert_eq!(public_key.len(), 64, "{saved}");
}
