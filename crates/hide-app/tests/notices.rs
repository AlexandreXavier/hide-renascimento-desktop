//! The notices of the third-party code in the app, crates/hide-app/notices.txt, which «Acerca da
//! HIDE» shows. scripts/notices.sh writes them with cargo-about from the dependencies the app
//! ships; these tests run it on copies of this workspace.
//!
//! The tests that write the notices need cargo-about. Without it, they say so and pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A copy of what the notices are made from, in a folder of its own, removed when dropped.
struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn copy() -> Workspace {
        static COPIES: AtomicUsize = AtomicUsize::new(0);
        let number = COPIES.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("hide-notices-{}-{number}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for path in [
            "Cargo.toml",
            "Cargo.lock",
            "rust-toolchain.toml",
            "about.toml",
            "crates",
            "scripts/notices.sh",
            "scripts/notices.hbs",
        ] {
            copy(&repository().join(path), &root.join(path));
        }
        Workspace { root }
    }

    /// Adds `dependency`, a line of `[dependencies]`, to the manifest of `package`, and records
    /// it in the lock file, at the version already locked.
    fn add_dependency(&self, package: &str, dependency: &str) {
        let manifest = format!("crates/{package}/Cargo.toml");
        let with = self.read(&manifest).replacen(
            "[dependencies]\n",
            &format!("[dependencies]\n{dependency}\n"),
            1,
        );
        self.write(&manifest, &with);
        let locked = Command::new(env!("CARGO"))
            .args(["metadata", "--format-version", "1"])
            .current_dir(&self.root)
            .output()
            .unwrap();
        assert!(locked.status.success(), "{}", report(&locked));
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
    }

    fn write(&self, path: &str, contents: &str) {
        fs::write(self.root.join(path), contents).unwrap_or_else(|e| panic!("{path}: {e}"));
    }

    /// scripts/notices.sh of this copy.
    fn script(&self) -> Command {
        let mut script = Command::new("/bin/bash");
        script
            .arg(self.root.join("scripts/notices.sh"))
            .current_dir(&self.root);
        script
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// `from`, a file or a folder, copied to `to`. The tests' images are left behind.
fn copy(from: &Path, to: &Path) {
    if from.is_dir() {
        for entry in fs::read_dir(from).unwrap() {
            let name = entry.unwrap().file_name();
            if name != "fixtures" {
                copy(&from.join(&name), &to.join(&name));
            }
        }
    } else {
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(from, to).unwrap_or_else(|e| panic!("{}: {e}", from.display()));
    }
}

/// Whether there is here the cargo-about scripts/notices.sh writes the notices with, found as it
/// finds it.
fn cargo_about_is_installed() -> bool {
    let found = Command::new("/bin/bash")
        .args([
            "-c",
            r#"about=${HIDE_CARGO_ABOUT:-$(command -v cargo-about || echo "$HOME/.cargo/bin/cargo-about")}
            [ "$("$about" --version 2>/dev/null)" = "cargo-about 0.9.3" ]"#,
        ])
        .status()
        .unwrap();
    if !found.success() {
        eprintln!("cargo-about 0.9.3 is not installed: skipped");
    }
    found.success()
}

fn report(output: &Output) -> String {
    format!(
        "{}\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn committed_notices() -> String {
    fs::read_to_string(repository().join("crates/hide-app/notices.txt")).expect("the notices")
}

/// Whether the notices list the crate `name`, on a line with its version.
fn lists(notices: &str, name: &str) -> bool {
    notices.lines().any(|line| {
        line.strip_prefix(name)
            .and_then(|rest| rest.strip_prefix(' '))
            .is_some_and(|version| version.starts_with(|c: char| c.is_ascii_digit()))
    })
}

#[test]
fn the_notices_list_what_is_in_the_app_and_nothing_that_only_builds_or_tests_it() {
    let notices = committed_notices();
    // The engine's cryptography and QR, the system's APIs, and what one architecture alone takes.
    for name in [
        "secp256k1",
        "chacha20",
        "rxing",
        "qrcode",
        "objc2-app-kit",
        "core_detect",
    ] {
        assert!(lists(&notices, name), "{name} is missing");
    }
    // A test's, a build script's, a procedural macro and what it uses, and HIDE's own.
    for name in [
        "rqrr",
        "cc",
        "thiserror-impl",
        "syn",
        "unicode-ident",
        "hide-core",
        "iana-time-zone",
    ] {
        assert!(!lists(&notices, name), "{name} is not in the app");
    }
}

#[test]
fn the_notices_name_the_third_party_code_that_comes_inside_other_code() {
    let notices = committed_notices();
    // libsecp256k1, compiled in by secp256k1-sys, whose own licence is another.
    assert!(notices.contains("Copyright (c) 2013 Pieter Wuille"));
    // The data of the WHATWG Encoding Standard in encoding_rs, under BSD.
    assert!(notices.contains("BSD 3-Clause"));
    // The standard library of the pinned toolchain.
    assert!(notices.contains("\nRust standard library 1.99.1\n"));
}

#[test]
fn the_notices_carry_the_licences_of_the_unicode_data_in_the_app() {
    let notices = committed_notices();
    // The tables of regex-syntax.
    assert!(notices.contains("Copyright \u{a9} 1991-2018 Unicode, Inc. All rights reserved."));
    // The tables of the standard library's `core`.
    assert!(notices.contains("Copyright \u{a9} 1991-2024 Unicode, Inc."));
}

#[test]
fn no_licence_in_the_notices_is_left_to_fill_in() {
    let notices = committed_notices();
    for blank in ["<year>", "<copyright holders>", "<owner>"] {
        assert!(!notices.contains(blank), "{blank}");
    }
    // What the objc2 project, whose crates carry no licence file, says of their licences.
    assert!(notices.contains("trio-licensed under the [Zlib], [Apache-2.0] or [MIT]"));
}

#[test]
fn the_unicode_licence_is_accepted_for_regex_syntax_alone() {
    if !cargo_about_is_installed() {
        return;
    }
    let workspace = Workspace::copy();
    // unicode-ident brings Unicode data too, under a licence nobody accepted for the app.
    workspace.add_dependency("hide-core", "unicode-ident = \"1\"");

    let output = workspace.script().output().unwrap();

    let said = report(&output);
    assert!(!output.status.success(), "{said}");
    assert!(
        said.contains("failed to satisfy license requirements"),
        "{said}"
    );
    assert!(said.contains("unicode-ident"), "{said}");
}

#[test]
fn the_notices_are_not_written_when_another_crate_carries_no_licence_text() {
    if !cargo_about_is_installed() {
        return;
    }
    let workspace = Workspace::copy();
    // As if block2, which carries no licence file, were not of the objc2 project.
    let script = workspace.read("scripts/notices.sh");
    let narrowed = script.replace("(block2|dispatch2|", "(dispatch2|");
    assert_ne!(narrowed, script);
    workspace.write("scripts/notices.sh", &narrowed);
    workspace.write("crates/hide-app/notices.txt", "as they were\n");

    let output = workspace.script().output().unwrap();

    let said = report(&output);
    assert!(!output.status.success(), "{said}");
    assert!(said.contains("no licence text"), "{said}");
    assert!(said.contains("block2 "), "{said}");
    assert_eq!(
        workspace.read("crates/hide-app/notices.txt"),
        "as they were\n"
    );
}

#[test]
fn the_notices_are_not_written_when_a_dependency_brings_another_licence() {
    if !cargo_about_is_installed() {
        return;
    }
    let workspace = Workspace::copy();
    workspace.write("crates/hide-app/notices.txt", "as they were\n");
    // Part of rqrr is under ISC. The tests use it; the app must not.
    workspace.add_dependency("hide-core", "rqrr.workspace = true");

    let output = workspace.script().output().unwrap();

    let said = report(&output);
    assert!(!output.status.success(), "{said}");
    assert!(
        said.contains("failed to satisfy license requirements"),
        "{said}"
    );
    assert!(said.contains("rqrr"), "{said}");
    assert_eq!(
        workspace.read("crates/hide-app/notices.txt"),
        "as they were\n"
    );
}

/// `scripts/notices.sh --check` of `workspace`, with `cargo_about` as the cargo-about to use.
fn check(workspace: &Workspace, cargo_about: Option<&str>) -> Output {
    let mut script = workspace.script();
    script.arg("--check");
    if let Some(cargo_about) = cargo_about {
        script.env("HIDE_CARGO_ABOUT", cargo_about);
    }
    script.output().unwrap()
}

/// No cargo-about, as on CI.
const NONE: Option<&str> = Some("/nonexistent/cargo-about");

#[test]
fn the_check_accepts_the_committed_notices_without_cargo_about() {
    let output = check(&Workspace::copy(), NONE);

    assert!(output.status.success(), "{}", report(&output));
}

#[test]
fn the_check_fails_without_cargo_about_once_the_dependencies_change() {
    let workspace = Workspace::copy();
    workspace.add_dependency("hide-core", "rqrr.workspace = true");

    let output = check(&workspace, NONE);

    let said = report(&output);
    assert!(!output.status.success(), "{said}");
    assert!(said.contains("run scripts/notices.sh"), "{said}");
    assert!(said.contains("rqrr v0.11.0"), "{said}");
}

#[test]
fn the_check_fails_without_cargo_about_once_the_notices_or_what_writes_them_are_edited() {
    for edited in [
        "crates/hide-app/notices.txt",
        "about.toml",
        "scripts/notices.hbs",
    ] {
        let workspace = Workspace::copy();
        workspace.write(edited, &(workspace.read(edited) + "\n# edited\n"));

        let output = check(&workspace, NONE);

        let said = report(&output);
        assert!(!output.status.success(), "{edited}: {said}");
        assert!(said.contains("run scripts/notices.sh"), "{edited}: {said}");
        assert!(said.contains(edited), "{edited}: {said}");
    }
}

#[test]
fn writing_the_notices_again_gives_the_committed_ones() {
    if !cargo_about_is_installed() {
        return;
    }
    let workspace = Workspace::copy();
    let record = workspace.read("crates/hide-app/notices.inputs");
    workspace.write("crates/hide-app/notices.txt", "");

    let output = workspace.script().output().unwrap();

    assert!(output.status.success(), "{}", report(&output));
    assert_eq!(
        workspace.read("crates/hide-app/notices.txt"),
        committed_notices()
    );
    assert_eq!(workspace.read("crates/hide-app/notices.inputs"), record);
}

#[test]
fn the_check_writes_the_notices_again_where_cargo_about_is_installed() {
    if !cargo_about_is_installed() {
        return;
    }
    let workspace = Workspace::copy();
    // A record that agrees with notices written by hand: only writing them again can tell.
    let notices = workspace.read("crates/hide-app/notices.txt") + "added by hand\n";
    workspace.write("crates/hide-app/notices.txt", &notices);
    let record = workspace.read("crates/hide-app/notices.inputs");
    let record: String = record
        .lines()
        .map(|line| {
            if line.ends_with("  crates/hide-app/notices.txt") {
                let sum = Command::new("shasum")
                    .args(["-a", "256", "crates/hide-app/notices.txt"])
                    .current_dir(&workspace.root)
                    .output()
                    .unwrap();
                String::from_utf8(sum.stdout).unwrap()
            } else {
                format!("{line}\n")
            }
        })
        .collect();
    workspace.write("crates/hide-app/notices.inputs", &record);
    assert!(check(&workspace, NONE).status.success());

    let output = check(&workspace, None);

    let said = report(&output);
    assert!(!output.status.success(), "{said}");
    assert!(said.contains("added by hand"), "{said}");
}
