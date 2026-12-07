//! The release workflow's checks of the installers, run anywhere but on a CI runner: they refuse,
//! and touch nothing. Each installs HIDE, fakes a HIDE 4.x and writes an identity and contacts of
//! its own, which on a person's PC would replace theirs. On Windows, check-installer.ps1; on Linux,
//! check-packages.sh.
//!
//! The runner sets GITHUB_ACTIONS=true; these tests run the scripts without it, in a home of their
//! own, as a person's PC would.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A home of the test's own, removed when dropped.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Home {
        let home = std::env::temp_dir().join(format!("hide-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(&home).unwrap();
        Home(home)
    }

    /// Every file under the home, as paths relative to it.
    fn files(&self) -> Vec<PathBuf> {
        fn under(folder: &std::path::Path, base: &std::path::Path, into: &mut Vec<PathBuf>) {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    under(&path, base, into);
                } else {
                    into.push(path.strip_prefix(base).unwrap().to_owned());
                }
            }
        }
        let mut files = Vec::new();
        under(&self.0, &self.0, &mut files);
        files
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn report(output: &Output) -> String {
    format!(
        "{}\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// What a check says when it is not on a CI runner.
const REFUSAL: &str = "runs only on a CI runner (GITHUB_ACTIONS=true)";

#[cfg(target_os = "linux")]
#[test]
fn the_check_of_the_linux_packages_refuses_to_run_outside_ci() {
    let home = Home::new("check-packages");
    let image = repository().join("crates/hide-macos/tests/fixtures/web/aberta.png");
    let output = Command::new("bash")
        .arg(repository().join("crates/hide-tauri/linux/check-packages.sh"))
        .args(["hide.deb", "hide.rpm"])
        .arg(&image)
        .arg("6.0.0")
        .env_remove("GITHUB_ACTIONS")
        .env("HOME", &home.0)
        .env_remove("XDG_DATA_HOME")
        .output()
        .unwrap();

    let said = report(&output);
    assert!(!output.status.success(), "{said}");
    assert!(said.contains(REFUSAL), "{said}");
    assert_eq!(home.files(), Vec::<PathBuf>::new(), "nothing is written");
}

#[cfg(windows)]
#[test]
fn the_check_of_the_windows_installer_refuses_to_run_outside_ci() {
    let home = Home::new("check-installer");
    let image = repository().join("crates/hide-macos/tests/fixtures/web/aberta.png");
    let output = Command::new("pwsh")
        .args(["-NoProfile", "-File"])
        .arg(repository().join("crates/hide-tauri/windows/check-installer.ps1"))
        .arg("HIDE_6.0.0_x64-setup.exe")
        .arg(&image)
        .arg("6.0.0")
        .env_remove("GITHUB_ACTIONS")
        .env("APPDATA", home.0.join("Roaming"))
        .env("LOCALAPPDATA", home.0.join("Local"))
        .output()
        .unwrap();

    let said = report(&output);
    assert!(!output.status.success(), "{said}");
    assert!(said.contains(REFUSAL), "{said}");
    assert_eq!(home.files(), Vec::<PathBuf>::new(), "nothing is written");
}
