//! The QR the HIDE web draws for «O meu código» is read in an image (issue #1, «QR»): the web's
//! own library draws it, with the page's colours and its quiet zone.
//!
//! It needs Node and a checkout of the HIDE web next to this repository, or at `HIDE_WEB`. Without
//! the checkout, the test says so and passes.

mod support;

use std::path::PathBuf;
use std::process::Command;

use hide_core::{Identity, QrReader};
use hide_macos::ImageIODecoder;
use serde_json::Value;
use support::png;

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn web() -> PathBuf {
    std::env::var_os("HIDE_WEB")
        .map(PathBuf::from)
        .unwrap_or_else(|| repository().join("../hide-web"))
}

#[test]
fn the_qr_the_web_draws_for_a_code_is_read() {
    let web = web();
    if !web.join("tests/helpers.mjs").exists() {
        eprintln!("no HIDE web checkout at {}: skipped", web.display());
        return;
    }
    // A test identity the HIDE web generated (tests/fixtures/web/index.json).
    let index = include_str!("fixtures/web/index.json");
    let index: Value = serde_json::from_str(index).unwrap();
    let link = Identity::link(
        index["testIdentities"]["terceira"]["code"]
            .as_str()
            .unwrap(),
    );
    let output = Command::new("/usr/bin/env")
        .arg("node")
        .arg(repository().join("scripts/web-qr.mjs"))
        .arg(&web)
        .arg(&link)
        .output()
        .expect("node runs");
    assert!(
        output.status.success(),
        "scripts/web-qr.mjs failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let drawn: Value = serde_json::from_slice(&output.stdout).expect("JSON");
    let dark = u32::from_str_radix(&drawn["dark"].as_str().unwrap()[1..], 16).unwrap();
    let modules: Vec<&[u8]> = drawn["modules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row.as_str().unwrap().as_bytes())
        .collect();

    // As a screenshot of the page shows it: the modules at 6 pixels, in a quiet zone of 4 modules.
    let (module, quiet) = (6, 4);
    let side = (modules.len() + 2 * quiet) * module;
    let mut rgba = vec![255u8; side * side * 4];
    for (at, pixel) in rgba.chunks_mut(4).enumerate() {
        let (column, row) = (at % side / module, at / side / module);
        let inside = |n: usize| n.checked_sub(quiet).filter(|&n| n < modules.len());
        if let (Some(column), Some(row)) = (inside(column), inside(row))
            && modules[row][column] == b'1'
        {
            pixel[..3].copy_from_slice(&dark.to_be_bytes()[1..]);
        }
    }
    let screenshot = png(side, side, &rgba);

    assert_eq!(QrReader::new(ImageIODecoder).code_in(&screenshot), Ok(link));
}
