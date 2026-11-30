//! The other direction of compatibility: what the Rust engine hides, the HIDE web extracts
//! (issue #1, «Leitura pela HIDE web»), as HideTests.swift's WebReadsTests do on the iPhone.
//!
//! It needs Node and a checkout of the HIDE web next to this repository, or at `HIDE_WEB`, with
//! Pillow in its .venv for the JPEG round trips. Without the checkout, the test says so and passes.

mod support;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use hide_core::Hide;
use hide_macos::ImageIODecoder;
use serde_json::{Value, json};
use support::{Format, photo, text_of_bytes};

const MESSAGE: &str = "Só para ver — ação, coração 🌿\nsegunda linha";

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn web() -> PathBuf {
    std::env::var_os("HIDE_WEB")
        .map(PathBuf::from)
        .unwrap_or_else(|| repository().join("../hide-web"))
}

/// What scripts/web-read.mjs says the HIDE web extracts from each image, as it is and after what a
/// messaging app does to it.
fn web_reads(web: &Path, images: &[Vec<u8>]) -> Vec<Value> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let folder =
        std::env::temp_dir().join(format!("hide-web-reads-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let files: Vec<PathBuf> = images
        .iter()
        .enumerate()
        .map(|(index, png)| {
            let file = folder.join(format!("{index}.png"));
            std::fs::write(&file, png).unwrap();
            file
        })
        .collect();
    let output = Command::new("/usr/bin/env")
        .arg("node")
        .arg(repository().join("scripts/web-read.mjs"))
        .arg(web)
        .args(&files)
        .output()
        .expect("node runs");
    let _ = std::fs::remove_dir_all(&folder);
    assert!(
        output.status.success(),
        "scripts/web-read.mjs failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("web-read.mjs prints JSON")
}

#[test]
fn the_web_extracts_what_rust_hid_in_several_sizes_full_and_after_transport() {
    let web = web();
    if !web.join("tests/helpers.mjs").exists() {
        eprintln!("no HIDE web checkout at {}: skipped", web.display());
        return;
    }
    let hide = Hide::new(ImageIODecoder);
    let hidden = |file: Vec<u8>, text: &str| {
        let cover = hide.cover(&file).unwrap();
        hide.hide(text, &cover).unwrap().png
    };
    let png = |width, height| photo(width, height, Format::Png).unwrap();

    let full_cover = hide.cover(&png(640, 480)).unwrap();
    let full = text_of_bytes(full_cover.open_capacity());
    let images = vec![
        hidden(png(1600, 1200), MESSAGE),
        hidden(png(2000, 1500), MESSAGE),
        hidden(png(600, 1600), MESSAGE),
        hidden(png(333, 251), MESSAGE),
        hide.hide(&full, &full_cover).unwrap().png,
        hidden(photo(6000, 4000, Format::Jpeg).unwrap(), MESSAGE),
    ];
    let readings = web_reads(&web, &images);

    let said = json!({ "text": MESSAGE });
    let names = [
        "1600 × 1200",
        "2000 × 1500",
        "600 × 1600",
        "333 × 251",
        "capacidade cheia",
        "24 megapíxeis",
    ];
    for (index, name) in names.iter().enumerate() {
        let expected = if index == 4 {
            json!({ "text": full })
        } else {
            said.clone()
        };
        assert_eq!(readings[index]["direct"], expected, "{name}");
    }
    // What a messaging app does: the same size at several qualities, twice in a row, and a resize.
    for (reading, name) in readings.iter().zip(names).take(2) {
        for quality in ["50", "75", "90"] {
            assert_eq!(reading["jpeg"][quality], said, "{name}, JPEG {quality}");
        }
        assert_eq!(reading["twice"], said, "{name}, twice");
        assert!(reading["resized"]["text"].is_null(), "{name}, resized");
        assert!(reading["resized"]["error"].is_string(), "{name}, resized");
    }
}
