//! The Mac App Store screenshots, scripts/screenshots/: the composer that puts a capture of the
//! window on a canvas of exactly 2880 × 1800 pixels. The capture itself is made by the UI test
//! (HIDEUITests/ScreenshotUITests.swift), which runs only from scripts/screenshots/make.sh.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn report(output: &Output) -> String {
    format!(
        "{}\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn run(command: &mut Command) -> Output {
    let output = command.output().unwrap();
    assert!(output.status.success(), "{command:?}: {}", report(&output));
    output
}

/// A folder of a test's own, with the composer compiled in it as make.sh does, removed when dropped.
struct Composer {
    folder: PathBuf,
    binary: PathBuf,
}

impl Composer {
    fn new(test: &str) -> Composer {
        let folder =
            std::env::temp_dir().join(format!("hide-screenshots-{}-{test}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let binary = folder.join("compose");
        run(Command::new("swiftc")
            .args(["-O", "-o"])
            .arg(&binary)
            .arg(repository().join("scripts/screenshots/compose.swift")));
        Composer { folder, binary }
    }

    /// A capture of `width` × `height` pixels: one of the fixtures' images, resampled.
    fn capture(&self, name: &str, width: u32, height: u32) -> PathBuf {
        let path = self.folder.join(name);
        run(Command::new("sips")
            .args(["-z", &height.to_string(), &width.to_string()])
            .arg(repository().join("crates/hide-macos/tests/fixtures/web/aberta.png"))
            .arg("--out")
            .arg(&path));
        path
    }

    fn compose(&self, capture: &Path, name: &str) -> PathBuf {
        let out = self.folder.join(name);
        run(Command::new(&self.binary).arg(capture).arg(&out));
        out
    }
}

impl Drop for Composer {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// The size of a PNG in pixels, as the system reads it.
fn size_of(path: &Path) -> (u32, u32) {
    let output = run(Command::new("sips")
        .args(["-g", "pixelWidth", "-g", "pixelHeight"])
        .arg(path));
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    let value = |key: &str| -> u32 {
        text.lines()
            .find_map(|line| line.trim().strip_prefix(key))
            .and_then(|rest| rest.trim_start_matches(':').trim().parse().ok())
            .unwrap_or_else(|| panic!("no {key} in {text}"))
    };
    (value("pixelWidth"), value("pixelHeight"))
}

#[test]
fn a_capture_of_any_size_is_composed_into_2880_by_1800() {
    // A window of this Mac's screen (1x), the 16:10 of a large window, one that is Retina, and a
    // tall one: every canvas is the same size.
    let composer = Composer::new("sizes");
    for (name, width, height) in [
        ("small.png", 900, 600),
        ("large.png", 1440, 900),
        ("retina.png", 2880, 1700),
        ("tall.png", 700, 900),
    ] {
        let out = composer.compose(
            &composer.capture(name, width, height),
            &format!("out-{name}"),
        );
        assert_eq!(size_of(&out), (2880, 1800), "{name}");
    }
}

/// App Store Connect takes screenshots without transparency.
#[test]
fn the_image_has_no_alpha_channel() {
    let composer = Composer::new("alpha");
    let out = composer.compose(&composer.capture("window.png", 1440, 900), "out.png");
    let output = run(Command::new("sips").args(["-g", "hasAlpha"]).arg(&out));
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("hasAlpha: no"),
        "{}",
        report(&output)
    );
}

#[test]
fn composing_the_same_capture_again_gives_the_same_image() {
    let composer = Composer::new("repeat");
    let window = composer.capture("repeat.png", 1440, 900);
    let first = fs::read(composer.compose(&window, "first.png")).unwrap();
    let second = fs::read(composer.compose(&window, "second.png")).unwrap();
    assert!(first == second, "the two images differ");
    assert_eq!(&first[..8], [137, 80, 78, 71, 13, 10, 26, 10], "a PNG");
}

#[test]
fn something_that_is_not_an_image_is_refused() {
    let composer = Composer::new("refused");
    let not_an_image = composer.folder.join("texto.png");
    fs::write(&not_an_image, "not an image").unwrap();
    let output = Command::new(&composer.binary)
        .arg(&not_an_image)
        .arg(composer.folder.join("never.png"))
        .output()
        .unwrap();
    assert!(!output.status.success(), "{}", report(&output));
    assert!(!composer.folder.join("never.png").exists());
}
