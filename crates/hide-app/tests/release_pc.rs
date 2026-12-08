//! `scripts/release-pc.sh`, which sends the installers of HIDE para Windows and HIDE para Linux
//! that the release workflow built to the private Vercel Blob of the site, run without a token: on
//! a folder of stand-in installers with their SHA256SUMS, as the workflow's artifact has them, and
//! a fake `vercel` that writes down what it was asked. It lives with the Mac's own release test
//! because the person who releases runs it on the Mac.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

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

fn write_executable(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The fake `vercel`: one line per call, and a failure when asked for one.
const VERCEL: &str = r#"#!/bin/bash
echo "$@" >> "$FAKE_LOG/vercel.log"
[ -z "${FAKE_VERCEL_FAILS:-}" ] || { echo "no store" >&2; exit 1; }
"#;

const SETUP: &str = "HIDE_6.0.0_x64-setup.exe";
const DEB: &str = "HIDE_6.0.0_amd64.deb";
const RPM: &str = "HIDE-6.0.0-1.x86_64.rpm";

/// A Windows executable of nothing but its headers (PE32+), with an Authenticode signature block
/// in the certificate table when `signed`: what the script looks for in the setup.exe.
fn executable(signed: bool) -> Vec<u8> {
    let mut bytes = vec![0u8; 0x200];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
    // The optional header follows the 20 bytes of the COFF header.
    let optional = 0x80 + 24;
    bytes[optional..optional + 2].copy_from_slice(&0x20bu16.to_le_bytes());
    // Sixteen data directories, the fifth of which is the certificate table.
    bytes[optional + 108..optional + 112].copy_from_slice(&16u32.to_le_bytes());
    if signed {
        let table = bytes.len() as u32;
        let mut certificate = Vec::new();
        certificate.extend_from_slice(&16u32.to_le_bytes()); // dwLength
        certificate.extend_from_slice(&0x0200u16.to_le_bytes()); // WIN_CERT_REVISION_2_0
        certificate.extend_from_slice(&0x0002u16.to_le_bytes()); // WIN_CERT_TYPE_PKCS_SIGNED_DATA
        certificate.extend_from_slice(&[0x30, 0x82, 0, 0, 0, 0, 0, 0]);
        let entry = optional + 112 + 4 * 8;
        bytes[entry..entry + 4].copy_from_slice(&table.to_le_bytes());
        bytes[entry + 4..entry + 8].copy_from_slice(&(certificate.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&certificate);
    }
    bytes
}

/// The SHA-256 of `bytes`, in hexadecimal, from the system's own `shasum`.
fn sha256(bytes: &[u8]) -> String {
    use std::io::Write;
    use std::process::Stdio;
    let mut shasum = Command::new("shasum")
        .args(["-a", "256"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    shasum.stdin.take().unwrap().write_all(bytes).unwrap();
    let output = shasum.wait_with_output().unwrap();
    assert!(output.status.success());
    String::from_utf8_lossy(&output.stdout)[..64].to_string()
}

/// A copy of the script and of the app's tauri.conf.json, a folder of installers as the release
/// workflow leaves them, and the fake `vercel`.
struct Sandbox {
    base: PathBuf,
}

impl Sandbox {
    fn new() -> Sandbox {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let base = std::env::temp_dir().join(format!(
            "hide-release-pc-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&base);
        let sandbox = Sandbox { base: base.clone() };
        let work = base.join("work");
        write_executable(
            &work.join("scripts/release-pc.sh"),
            &fs::read_to_string(repository().join("scripts/release-pc.sh"))
                .expect("scripts/release-pc.sh"),
        );
        fs::create_dir_all(work.join("crates/hide-tauri")).unwrap();
        fs::copy(
            repository().join("crates/hide-tauri/tauri.conf.json"),
            work.join("crates/hide-tauri/tauri.conf.json"),
        )
        .unwrap();
        write_executable(&base.join("bin/vercel"), VERCEL);
        fs::create_dir_all(base.join("log")).unwrap();
        sandbox.installers(&executable(true));
        sandbox
    }

    fn folder(&self) -> PathBuf {
        self.base.join("hide-pc-6.0.0")
    }

    /// The three installers, the setup.exe being `setup`, and their SHA256SUMS.
    fn installers(&self, setup: &[u8]) {
        let folder = self.folder();
        fs::create_dir_all(&folder).unwrap();
        let files: [(&str, &[u8]); 3] = [
            (SETUP, setup),
            (DEB, b"!<arch>\ndebian-binary"),
            (RPM, b"\xed\xab\xee\xdbrpm"),
        ];
        let mut sums = String::new();
        for (name, bytes) in files {
            fs::write(folder.join(name), bytes).unwrap();
            sums.push_str(&format!("{}  {name}\n", sha256(bytes)));
        }
        fs::write(folder.join("SHA256SUMS"), sums).unwrap();
    }

    /// The script, as someone runs it from the repository with the token of the site's Blob.
    fn release(&self, args: &[&str]) -> Command {
        let mut command = Command::new("/bin/bash");
        command
            .arg(self.base.join("work/scripts/release-pc.sh"))
            .args(args)
            .current_dir(self.base.join("work"))
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap())
            .env("LC_ALL", "en_US.UTF-8")
            .env("HOME", &self.base)
            .env("VERCEL", self.base.join("bin/vercel"))
            .env("BLOB_READ_WRITE_TOKEN", "vercel_blob_rw_fake")
            .env("FAKE_LOG", self.base.join("log"));
        command
    }

    fn release_folder(&self, flags: &[&str]) -> Output {
        let folder = self.folder();
        let mut args: Vec<&str> = flags.to_vec();
        args.push(folder.to_str().unwrap());
        self.release(&args).output().unwrap()
    }

    fn uploads(&self) -> String {
        fs::read_to_string(self.base.join("log/vercel.log")).unwrap_or_default()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn a_dry_run_lists_the_keys_sizes_and_sha256_the_site_needs_and_uploads_nothing() {
    let sandbox = Sandbox::new();
    let output = sandbox
        .release(&["--dry-run", sandbox.folder().to_str().unwrap()])
        .env_remove("BLOB_READ_WRITE_TOKEN")
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", report(&output));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let setup = fs::read(sandbox.folder().join(SETUP)).unwrap();
    for line in [
        "HIDE para Windows and HIDE para Linux 6.0.0".to_string(),
        format!(
            "desktop/windows/{SETUP}  0.0 MB  {}  signed",
            sha256(&setup)
        ),
        format!(
            "desktop/linux/{DEB}  0.0 MB  {}",
            sha256(b"!<arch>\ndebian-binary")
        ),
        format!(
            "desktop/linux/{RPM}  0.0 MB  {}",
            sha256(b"\xed\xab\xee\xdbrpm")
        ),
    ] {
        assert!(
            stdout.lines().any(|l| l == line),
            "{line}\nnot in:\n{stdout}"
        );
    }
    assert_eq!(sandbox.uploads(), "", "a dry run uploads nothing");
}

#[test]
fn each_installer_goes_to_its_private_key_and_none_replaces_one_already_there() {
    let sandbox = Sandbox::new();
    let output = sandbox.release_folder(&[]);
    assert!(output.status.success(), "{}", report(&output));
    let uploads = sandbox.uploads();
    let calls: Vec<&str> = uploads.lines().collect();
    assert_eq!(calls.len(), 3, "{uploads}");
    let folder = sandbox.folder();
    for (name, key, content_type) in [
        (
            SETUP,
            "desktop/windows/HIDE_6.0.0_x64-setup.exe",
            "application/vnd.microsoft.portable-executable",
        ),
        (
            DEB,
            "desktop/linux/HIDE_6.0.0_amd64.deb",
            "application/vnd.debian.binary-package",
        ),
        (
            RPM,
            "desktop/linux/HIDE-6.0.0-1.x86_64.rpm",
            "application/x-rpm",
        ),
    ] {
        let call = calls
            .iter()
            .find(|c| c.contains(&format!("--pathname {key} ")))
            .unwrap_or_else(|| panic!("{key}: {uploads}"));
        assert!(
            call.starts_with(&format!("blob put {}", folder.join(name).display())),
            "{call}"
        );
        for expected in [
            "--access private".to_string(),
            format!("--content-type {content_type}"),
            "--rw-token vercel_blob_rw_fake".to_string(),
        ] {
            assert!(call.contains(&expected), "{expected}: {call}");
        }
        // A version once on the site is never replaced: the site shows its SHA-256.
        assert!(!call.contains("--force"), "{call}");
        assert!(!call.contains("--add-random-suffix"), "{call}");
    }
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .ends_with("uploaded HIDE para Windows and HIDE para Linux 6.0.0: next steps in docs/release-pc.md"),
        "{}",
        report(&output)
    );
}

#[test]
fn an_installer_that_is_not_the_one_the_workflow_summed_is_refused() {
    let sandbox = Sandbox::new();
    fs::write(sandbox.folder().join(DEB), b"another deb").unwrap();
    let output = sandbox.release_folder(&[]);
    assert!(!output.status.success(), "{}", report(&output));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(DEB),
        "{}",
        report(&output)
    );
    assert_eq!(sandbox.uploads(), "", "not even the others are uploaded");
}

#[test]
fn a_folder_without_one_of_the_three_installers_is_refused() {
    for missing in [SETUP, DEB, RPM, "SHA256SUMS"] {
        let sandbox = Sandbox::new();
        fs::remove_file(sandbox.folder().join(missing)).unwrap();
        let output = sandbox.release_folder(&["--dry-run"]);
        assert!(!output.status.success(), "{missing}: {}", report(&output));
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(missing),
            "{missing}: {}",
            report(&output)
        );
        assert_eq!(sandbox.uploads(), "");
    }
}

#[test]
fn installers_of_another_version_than_the_apps_are_refused() {
    let sandbox = Sandbox::new();
    let folder = sandbox.folder();
    fs::rename(folder.join(DEB), folder.join("hide_5.9.0_amd64.deb")).unwrap();
    let output = sandbox.release_folder(&["--dry-run"]);
    assert!(!output.status.success(), "{}", report(&output));
    assert_eq!(sandbox.uploads(), "");
}

#[test]
fn an_unsigned_setup_exe_is_refused_unless_asked_for() {
    let sandbox = Sandbox::new();
    sandbox.installers(&executable(false));
    let output = sandbox.release_folder(&[]);
    assert!(!output.status.success(), "{}", report(&output));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("not signed"),
        "{}",
        report(&output)
    );
    assert_eq!(sandbox.uploads(), "", "nothing is uploaded");

    // Asked for, as HIDE 6.0 ships unsigned (ADR-0006): said in the listing, and uploaded.
    let output = sandbox.release_folder(&["--unsigned"]);
    assert!(output.status.success(), "{}", report(&output));
    let setup = fs::read(sandbox.folder().join(SETUP)).unwrap();
    assert!(
        String::from_utf8_lossy(&output.stdout).contains(&format!(
            "desktop/windows/{SETUP}  0.0 MB  {}  NOT SIGNED",
            sha256(&setup)
        )),
        "{}",
        report(&output)
    );
    assert_eq!(sandbox.uploads().lines().count(), 3);
}

#[test]
fn a_file_that_is_not_a_windows_executable_is_not_signed() {
    let sandbox = Sandbox::new();
    sandbox.installers(b"MZ, and nothing more");
    let output = sandbox.release_folder(&[]);
    assert!(!output.status.success(), "{}", report(&output));
    assert!(String::from_utf8_lossy(&output.stderr).contains("not signed"));
}

#[test]
fn without_the_token_of_the_sites_blob_nothing_is_uploaded() {
    let sandbox = Sandbox::new();
    let output = sandbox
        .release(&[sandbox.folder().to_str().unwrap()])
        .env_remove("BLOB_READ_WRITE_TOKEN")
        .output()
        .unwrap();
    assert!(!output.status.success(), "{}", report(&output));
    assert!(String::from_utf8_lossy(&output.stderr).contains("BLOB_READ_WRITE_TOKEN"));
    assert_eq!(sandbox.uploads(), "");
}

#[test]
fn a_failed_upload_stops_the_release() {
    let sandbox = Sandbox::new();
    let output = sandbox
        .release(&[sandbox.folder().to_str().unwrap()])
        .env("FAKE_VERCEL_FAILS", "1")
        .output()
        .unwrap();
    assert!(!output.status.success(), "{}", report(&output));
    assert_eq!(
        sandbox.uploads().lines().count(),
        1,
        "it stops at the first"
    );
}

#[test]
fn the_folder_is_the_one_argument() {
    let sandbox = Sandbox::new();
    for args in [&[][..], &["--now", "x"][..], &["a", "b"][..]] {
        let output = sandbox.release(args).output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?}: {}",
            report(&output)
        );
    }
    assert_eq!(sandbox.uploads(), "");
}
