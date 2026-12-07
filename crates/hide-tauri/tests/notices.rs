//! The notices of the third-party code in HIDE para Windows and HIDE para Linux,
//! crates/hide-tauri/notices.txt, which «Acerca da HIDE» shows. scripts/notices-pc.sh writes them
//! from what the app ships on either system; these tests read them, and run the script on copies of
//! this workspace.
//!
//! The script is bash, and runs where bash, shasum and node do: not on Windows, where the tests
//! that run it are left out. The tests that write the notices need cargo-about, and the
//! interface's node_modules (npm ci): without them, they say so and pass.

use std::fs;
use std::path::PathBuf;

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn committed_notices() -> String {
    let notices = fs::read_to_string(repository().join("crates/hide-tauri/notices.txt"));
    notices.expect("the notices")
}

/// Whether the notices list the crate or package `name`, on a line with its version.
fn lists(notices: &str, name: &str) -> bool {
    notices.lines().any(|line| {
        line.strip_prefix(name)
            .and_then(|rest| rest.strip_prefix(' '))
            .is_some_and(|version| version.starts_with(|c: char| c.is_ascii_digit()))
    })
}

/// The part of the notices under the licence whose title line is `title`.
fn under<'a>(notices: &'a str, title: &str) -> Vec<&'a str> {
    notices
        .split("==============================\n")
        .filter(|section| section.starts_with(&format!("{title}\n")))
        .collect()
}

#[test]
fn the_notices_list_what_is_in_the_app_on_windows_and_on_linux() {
    let notices = committed_notices();
    for name in [
        // The app, its webviews' crates on each system, the vault on Linux.
        "tauri",
        "wry",
        "webview2-com",
        "webkit2gtk",
        "tauri-plugin-single-instance",
        "secret-service",
        "zbus",
        // The engine and the decoders of hide-pc.
        "secp256k1",
        "rxing",
        "zune-jpeg",
        "moxcms",
    ] {
        assert!(lists(&notices, name), "{name} is missing");
    }
}

#[test]
fn the_notices_leave_out_what_only_builds_or_tests_the_app() {
    let notices = committed_notices();
    for name in [
        // Build dependencies, procedural macros and what only they use.
        "tauri-build",
        "tauri-codegen",
        "cssparser",
        "serde_derive",
        "zbus_macros",
        "tauri-macros",
        // The tests'.
        "image",
        "rqrr",
        // HIDE's own, and the stand-ins for what the app does not take.
        "hide-core",
        "hide-pc",
        "iana-time-zone",
        "option-ext",
    ] {
        assert!(!lists(&notices, name), "{name} is not in the app");
    }
}

/// The licences ADR-0006 takes into the app: MIT, Apache, BSD, ISC and CC0. The Unicode data the
/// owner accepted is an exception for its crates alone, below.
const ADR_0006: [&str; 6] = [
    "MIT",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "CC0-1.0",
];

/// The list `accepted = [...]` on the line of `text` that begins with `start`.
fn accepted_in(text: &str, start: &str) -> Vec<String> {
    let line = text
        .lines()
        .map(str::trim_start)
        .find(|line| line.starts_with(start))
        .unwrap_or_else(|| panic!("no {start}"));
    let list = line.split_once('[').unwrap().1.split_once(']').unwrap().0;
    list.split(',')
        .map(|id| id.trim().trim_matches('"').to_string())
        .filter(|id| !id.is_empty())
        .collect()
}

#[test]
fn the_notices_accept_only_the_licences_of_adr_0006() {
    let about = fs::read_to_string(repository().join("crates/hide-tauri/about.toml")).unwrap();
    assert_eq!(accepted_in(&about, "accepted = ["), ADR_0006, "about.toml");
    let script = fs::read_to_string(repository().join("scripts/notices-pc.sh")).unwrap();
    assert_eq!(
        accepted_in(&script, "const accepted = ["),
        ADR_0006,
        "the npm packages, in scripts/notices-pc.sh"
    );
    let notices = committed_notices();
    assert!(!notices.contains("(Zlib)"), "no crate is under Zlib alone");
}

#[test]
fn the_unicode_licence_is_there_for_the_unicode_tables_alone() {
    let notices = committed_notices();
    let unicode: Vec<&str> = under(&notices, "Unicode License v3 (Unicode-3.0)");
    let crates: Vec<&str> = unicode
        .iter()
        .flat_map(|section| {
            // The licence's title, then the crates under it, up to its text.
            section
                .lines()
                .skip(1)
                .take_while(|line| *line != "------------------------------")
        })
        .filter(|line| !line.starts_with(' ') && !line.is_empty())
        .collect();
    for name in [
        "icu_normalizer",
        "icu_properties_data",
        "zerovec",
        "yoke",
        "tinystr",
        "unicode-ident",
    ] {
        assert!(
            lists(&unicode.concat(), name),
            "{name} is not under Unicode-3.0"
        );
    }
    for line in &crates {
        let name = line.split(' ').next().unwrap();
        let unicode_table = name.starts_with("icu_")
            || [
                "Rust",
                "litemap",
                "potential_utf",
                "tinystr",
                "writeable",
                "yoke",
                "zerofrom",
                "zerotrie",
                "zerovec",
                "unicode-ident",
            ]
            .contains(&name);
        assert!(
            unicode_table,
            "{line} is under Unicode-3.0, but is not one of the Unicode tables"
        );
    }
    // The tables of regex-syntax, as on the Mac, and of the standard library's `core`.
    assert!(notices.contains("Copyright \u{a9} 1991-2018 Unicode, Inc. All rights reserved."));
    assert!(notices.contains("Rust standard library 1.99.1: the Unicode data in core"));
}

#[test]
fn the_notices_name_the_npm_packages_the_interface_bundles() {
    let notices = committed_notices();
    let lock = fs::read_to_string(repository().join("crates/hide-tauri/ui/package-lock.json"));
    let lock: serde_json::Value = serde_json::from_str(&lock.unwrap()).unwrap();
    let version = lock["packages"]["node_modules/@tauri-apps/api"]["version"]
        .as_str()
        .unwrap();
    assert!(notices.contains(&format!("\n@tauri-apps/api {version} (npm)\n")));
    // What only builds the interface.
    for name in ["vite", "typescript", "esbuild", "rollup"] {
        assert!(
            !notices.contains(&format!("\n{name} ")),
            "{name} is not in the app"
        );
    }
}

#[test]
fn the_notices_name_tauris_gstreamer_plugin_of_the_linux_packages() {
    let notices = committed_notices();
    let (_, plugin) = notices
        .split_once("In the Linux packages only: Tauri's GStreamer plugin")
        .expect("the plugin's part");
    assert!(plugin.contains("\ngst-plugin-tauri 0.0.2\n"));
    assert!(plugin.contains("Copyright (c) 2017 - Present Tauri Apps Contributors"));
    // The GStreamer bindings it compiles in.
    assert!(lists(plugin, "gstreamer"));
    assert!(lists(plugin, "glib"));
}

#[test]
fn no_licence_in_the_notices_is_left_to_fill_in() {
    let notices = committed_notices();
    for blank in ["<year>", "<copyright holders>", "<owner>"] {
        assert!(!notices.contains(blank), "{blank}");
    }
    // Crates whose licence text about.toml names: Microsoft's, and one read from its repository.
    assert!(notices.contains("Copyright (c) Microsoft Corporation."));
    assert!(notices.contains("Copyright (c) 2021 Bill Avery"));
    // The C library libsecp256k1 compiled in by secp256k1-sys, and the standard library.
    assert!(notices.contains("Copyright (c) 2013 Pieter Wuille"));
    assert!(notices.contains("\nRust standard library 1.99.1\n"));
}

#[test]
fn hide_para_mac_keeps_its_own_notices() {
    let mac = fs::read_to_string(repository().join("crates/hide-app/notices.txt")).unwrap();
    assert!(lists(&mac, "objc2-app-kit"));
    assert!(!lists(&mac, "tauri"));
    assert!(!lists(&committed_notices(), "objc2-app-kit"));
}

/// The tests that run scripts/notices-pc.sh.
#[cfg(unix)]
mod script {
    use super::*;
    use std::path::Path;
    use std::process::{Command, Output};
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A copy of what the notices are made from, in a folder of its own, removed when dropped.
    struct Workspace {
        root: PathBuf,
    }

    impl Workspace {
        fn copy() -> Workspace {
            static COPIES: AtomicUsize = AtomicUsize::new(0);
            let number = COPIES.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir()
                .join(format!("hide-notices-pc-{}-{number}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            for path in [
                "Cargo.toml",
                "Cargo.lock",
                "rust-toolchain.toml",
                "crates",
                "scripts/notices-pc.sh",
                "scripts/notices-pc.hbs",
            ] {
                copy(&repository().join(path), &root.join(path));
            }
            // The interface's packages, when npm ci put them there, for the npm notices.
            let modules = repository().join("crates/hide-tauri/ui/node_modules");
            if modules.is_dir() {
                std::os::unix::fs::symlink(
                    &modules,
                    root.join("crates/hide-tauri/ui/node_modules"),
                )
                .unwrap();
            }
            Workspace { root }
        }

        /// Adds `dependency`, a line of `[dependencies]`, to hide-tauri's manifest, and records it
        /// in the lock file, at the version already locked.
        fn add_dependency(&self, dependency: &str) {
            let manifest = "crates/hide-tauri/Cargo.toml";
            let with = self.read(manifest).replacen(
                "[dependencies]\n",
                &format!("[dependencies]\n{dependency}\n"),
                1,
            );
            self.write(manifest, &with);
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

        /// scripts/notices-pc.sh of this copy, with `arguments`.
        fn script(&self, arguments: &[&str], cargo_about: Option<&str>) -> Output {
            let mut script = Command::new("bash");
            script
                .arg(self.root.join("scripts/notices-pc.sh"))
                .args(arguments)
                .current_dir(&self.root);
            if let Some(cargo_about) = cargo_about {
                script.env("HIDE_CARGO_ABOUT", cargo_about);
            }
            script.output().unwrap()
        }
    }

    impl Drop for Workspace {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    /// `from`, a file or a folder, copied to `to`. The tests' images, the interface's packages and
    /// what is built from it are left behind.
    fn copy(from: &Path, to: &Path) {
        if from.is_dir() {
            for entry in fs::read_dir(from).unwrap() {
                let name = entry.unwrap().file_name();
                if !["fixtures", "node_modules", "dist", "target"]
                    .contains(&name.to_str().unwrap_or(""))
                {
                    copy(&from.join(&name), &to.join(&name));
                }
            }
        } else {
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::copy(from, to).unwrap_or_else(|e| panic!("{}: {e}", from.display()));
        }
    }

    /// Whether the script can write the notices here: cargo-about 0.9.3 found as it finds it, and
    /// the interface's packages.
    fn can_write_the_notices() -> bool {
        let found = Command::new("bash")
            .args([
                "-c",
                r#"about=${HIDE_CARGO_ABOUT:-$(command -v cargo-about || echo "${CARGO_HOME:-$HOME/.cargo}/bin/cargo-about")}
                [ "$("$about" --version 2>/dev/null)" = "cargo-about 0.9.3" ]"#,
            ])
            .status()
            .unwrap();
        let modules = repository()
            .join("crates/hide-tauri/ui/node_modules")
            .is_dir();
        if !found.success() || !modules {
            eprintln!("cargo-about 0.9.3 or the interface's node_modules is not here: skipped");
        }
        found.success() && modules
    }

    fn report(output: &Output) -> String {
        format!(
            "{}\n{}{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    }

    /// No cargo-about, as on CI.
    const NONE: Option<&str> = Some("/nonexistent/cargo-about");

    #[test]
    fn the_check_accepts_the_committed_notices_without_cargo_about() {
        let output = Workspace::copy().script(&["--check"], NONE);

        assert!(output.status.success(), "{}", report(&output));
    }

    #[test]
    fn the_check_fails_without_cargo_about_once_the_dependencies_change() {
        let workspace = Workspace::copy();
        workspace.add_dependency("cssparser = \"=0.38.0\"");

        let output = workspace.script(&["--check"], NONE);

        let said = report(&output);
        assert!(!output.status.success(), "{said}");
        assert!(said.contains("run scripts/notices-pc.sh"), "{said}");
        assert!(said.contains("cssparser v0.38.0"), "{said}");
    }

    #[test]
    fn the_check_fails_without_cargo_about_once_what_the_notices_come_from_is_edited() {
        for edited in [
            "crates/hide-tauri/notices.txt",
            "crates/hide-tauri/about.toml",
            "scripts/notices-pc.hbs",
            "crates/hide-tauri/linux/gst-plugin-tauri/Cargo.lock",
        ] {
            let workspace = Workspace::copy();
            workspace.write(edited, &(workspace.read(edited) + "\n# edited\n"));

            let output = workspace.script(&["--check"], NONE);

            let said = report(&output);
            assert!(!output.status.success(), "{edited}: {said}");
            assert!(
                said.contains("run scripts/notices-pc.sh"),
                "{edited}: {said}"
            );
            assert!(said.contains(edited), "{edited}: {said}");
        }
    }

    #[test]
    fn the_check_fails_once_the_interface_bundles_another_npm_package() {
        let workspace = Workspace::copy();
        let lock = "crates/hide-tauri/ui/package-lock.json";
        let mut packages: serde_json::Value = serde_json::from_str(&workspace.read(lock)).unwrap();
        packages["packages"]["node_modules/left-pad"] =
            serde_json::json!({ "version": "1.3.0", "license": "WTFPL" });
        workspace.write(lock, &packages.to_string());

        let output = workspace.script(&["--check"], NONE);

        let said = report(&output);
        assert!(!output.status.success(), "{said}");
        assert!(said.contains("left-pad v1.3.0"), "{said}");
    }

    #[test]
    fn the_notices_are_not_written_when_a_dependency_brings_another_licence() {
        if !can_write_the_notices() {
            return;
        }
        let workspace = Workspace::copy();
        workspace.write("crates/hide-tauri/notices.txt", "as they were\n");
        // Tauri's build uses cssparser, under MPL-2.0. The app must not.
        workspace.add_dependency("cssparser = \"=0.38.0\"");

        let output = workspace.script(&[], None);

        let said = report(&output);
        assert!(!output.status.success(), "{said}");
        assert!(
            said.contains("failed to satisfy license requirements"),
            "{said}"
        );
        assert!(said.contains("cssparser"), "{said}");
        assert_eq!(
            workspace.read("crates/hide-tauri/notices.txt"),
            "as they were\n"
        );
    }

    #[test]
    fn the_unicode_licence_is_accepted_only_for_the_crates_about_toml_names() {
        if !can_write_the_notices() {
            return;
        }
        let workspace = Workspace::copy();
        let config = "crates/hide-tauri/about.toml";
        let narrowed = workspace
            .read(config)
            .replace("[unicode-ident]\naccepted = [\"Unicode-3.0\"]\n", "");
        assert_ne!(narrowed, workspace.read(config));
        workspace.write(config, &narrowed);

        let output = workspace.script(&[], None);

        let said = report(&output);
        assert!(!output.status.success(), "{said}");
        assert!(
            said.contains("failed to satisfy license requirements"),
            "{said}"
        );
        assert!(said.contains("unicode-ident"), "{said}");
    }

    #[test]
    fn writing_the_notices_again_gives_the_committed_ones() {
        if !can_write_the_notices() {
            return;
        }
        let workspace = Workspace::copy();
        let record = workspace.read("crates/hide-tauri/notices.inputs");
        workspace.write("crates/hide-tauri/notices.txt", "");

        let output = workspace.script(&[], None);

        assert!(output.status.success(), "{}", report(&output));
        assert_eq!(
            workspace.read("crates/hide-tauri/notices.txt"),
            committed_notices()
        );
        assert_eq!(workspace.read("crates/hide-tauri/notices.inputs"), record);
    }
}
