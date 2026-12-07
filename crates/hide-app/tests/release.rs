//! `scripts/release.sh`, which archives `origin/main`, signs it for the Mac App Store and uploads
//! it, run without credentials: on a copy of the repository with a bare `origin`, a fake `asc`
//! that answers what App Store Connect would, and a fake `xcodebuild` and `security` that write
//! down what they were asked and make an archive of nothing. HOME is the sandbox as well, so the
//! real `~/.appstoreconnect` is never read.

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

fn run(command: &mut Command) -> Output {
    let output = command.output().unwrap();
    assert!(output.status.success(), "{command:?}: {}", report(&output));
    output
}

/// Git in the sandbox's `directory`. Without the GIT_ variables a hook exports (GIT_DIR in a
/// worktree's pre-push), which would point it at the real repository instead.
fn git(directory: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    let output = run(command
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args(args)
        .current_dir(directory));
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

fn write_executable(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A Mach-O with both architectures at `binary`, the stand-in for HIDE's in the fake archive.
fn universal_binary(binary: &Path) {
    let source = binary.with_extension("c");
    fs::write(&source, "int main(void) { return 0; }\n").unwrap();
    run(Command::new("cc")
        .args(["-arch", "arm64", "-arch", "x86_64", "-o"])
        .arg(binary)
        .arg(&source));
}

/// The fake `asc`: the builds of the Mac and, apart, those of the iPhone, whose numbers are higher.
const ASC: &str = r#"#!/bin/bash
echo "$@" >> "$FAKE_LOG/asc.log"
[ -z "${FAKE_ASC_FAILS:-}" ] || { echo "no answer" >&2; exit 1; }
case "$2" in
  *platform*MAC_OS*) echo '{"data":[{"attributes":{"version":"3"}},{"attributes":{"version":"12"}},{"attributes":{"version":"9"}}]}' ;;
  *platform*) echo '{"data":[]}' ;;
  *) echo '{"data":[{"attributes":{"version":"40"}}]}' ;;
esac
"#;

/// The fake `xcodebuild`: an archive is a folder with an app of the build number it was given, and
/// an export keeps the options it was given beside the log.
const XCODEBUILD: &str = r#"#!/bin/bash
echo "$@" >> "$FAKE_LOG/xcodebuild.log"
while [ $# -gt 0 ]; do
  case "$1" in
    archive) mode=archive ;;
    -exportArchive) mode=export ;;
    -archivePath) archive=$2; shift ;;
    -exportOptionsPlist) options=$2; shift ;;
    -exportPath) export=$2; shift ;;
    CURRENT_PROJECT_VERSION=*) number=${1#*=} ;;
  esac
  shift
done
case "$mode" in
  archive)
    app="$archive/Products/Applications/HIDE.app/Contents"
    mkdir -p "$app/MacOS"
    cp "$FAKE_BINARY" "$app/MacOS/HIDE"
    plutil -create xml1 "$app/Info.plist"
    plutil -insert CFBundleVersion -string "${FAKE_BUNDLE_VERSION:-$number}" "$app/Info.plist"
    plutil -insert CFBundleShortVersionString -string 1.0 "$app/Info.plist"
    plutil -insert LSMinimumSystemVersion -string "${FAKE_MINIMUM:-12.0}" "$app/Info.plist"
    echo "ARCHIVE SUCCEEDED" ;;
  export)
    cp "$options" "$FAKE_LOG/export-options.plist"
    mkdir -p "$export"
    echo "Upload succeeded"
    echo "EXPORT SUCCEEDED" ;;
esac
"#;

/// A copy of the repository's release script in a repository of its own, with the project file,
/// and everything the script reaches outside it faked.
struct Sandbox {
    base: PathBuf,
}

impl Sandbox {
    fn new() -> Sandbox {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let base = std::env::temp_dir().join(format!(
            "hide-release-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&base);
        // Removed when dropped, also if the setup below fails.
        let sandbox = Sandbox { base: base.clone() };
        let origin = base.join("origin.git");
        let work = base.join("work");
        fs::create_dir_all(&work).unwrap();
        git(&base, &["init", "-q", "--bare", "-b", "main", "origin.git"]);
        git(&work, &["init", "-q", "-b", "main"]);
        git(
            &work,
            &["remote", "add", "origin", origin.to_str().unwrap()],
        );
        fs::create_dir_all(work.join("HIDE.xcodeproj")).unwrap();
        fs::copy(
            repository().join("HIDE.xcodeproj/project.pbxproj"),
            work.join("HIDE.xcodeproj/project.pbxproj"),
        )
        .unwrap();
        write_executable(
            &work.join("scripts/release.sh"),
            &fs::read_to_string(repository().join("scripts/release.sh"))
                .expect("scripts/release.sh"),
        );
        git(&work, &["add", "-A"]);
        git(&work, &["commit", "-q", "-m", "HIDE"]);
        git(&work, &["push", "-q", "-u", "origin", "main"]);

        let asc_home = base.join("asc");
        fs::create_dir_all(asc_home.join("private_keys")).unwrap();
        fs::create_dir_all(asc_home.join("signing")).unwrap();
        fs::write(
            asc_home.join("env"),
            "ASC_KEY_ID=KEYFAKE\nASC_ISSUER_ID=ISSUERFAKE\nASC_APP_ID=4242\n",
        )
        .unwrap();
        fs::write(asc_home.join("signing/keychain.pass"), "fake-password\n").unwrap();
        write_executable(&asc_home.join("tools/asc"), ASC);
        write_executable(&base.join("bin/xcodebuild"), XCODEBUILD);
        write_executable(
            &base.join("bin/security"),
            "#!/bin/bash\necho \"$@\" >> \"$FAKE_LOG/security.log\"\n",
        );
        fs::create_dir_all(base.join("log")).unwrap();
        universal_binary(&base.join("HIDE"));
        sandbox
    }

    fn work(&self) -> PathBuf {
        self.base.join("work")
    }

    /// The script of the sandbox's repository, as someone runs it from there.
    fn release(&self, args: &[&str]) -> Command {
        let mut command = Command::new("/bin/bash");
        command
            .arg(self.work().join("scripts/release.sh"))
            .args(args)
            .current_dir(self.work())
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap())
            .env("LC_ALL", "en_US.UTF-8")
            // Nothing of the real ~/.appstoreconnect, even if the script forgot the variables.
            .env("HOME", &self.base)
            .env("ASC_HOME", self.base.join("asc"))
            .env("XCODEBUILD", self.base.join("bin/xcodebuild"))
            .env("SECURITY", self.base.join("bin/security"))
            .env("RELEASE_DIR", self.base.join("out"))
            .env("FAKE_LOG", self.base.join("log"))
            .env("FAKE_BINARY", self.base.join("HIDE"));
        command
    }

    fn log(&self, name: &str) -> String {
        fs::read_to_string(self.base.join("log").join(name)).unwrap_or_default()
    }

    fn export_option(&self, key: &str) -> String {
        let plist = self.base.join("log/export-options.plist");
        let output = run(Command::new("plutil")
            .args(["-extract", key, "raw"])
            .arg(&plist));
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn a_dry_run_only_prints_the_number_the_mac_would_get() {
    let sandbox = Sandbox::new();
    let output = run(&mut sandbox.release(&["--dry-run"]));
    // The Mac's highest is 12, compared as a number (9 is last as text); the iPhone's 40 is not the Mac's.
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "HIDE for Mac 1.0 (13); App Store Connect has up to 12 for the Mac\n"
    );
    assert_eq!(
        sandbox.log("xcodebuild.log"),
        "",
        "a dry run archives and uploads nothing"
    );
    assert_eq!(
        sandbox.log("security.log"),
        "",
        "a dry run unlocks no keychain"
    );
}

#[test]
fn the_first_build_of_the_mac_is_number_one() {
    let sandbox = Sandbox::new();
    // An app record with no build of the Mac yet: the iPhone's do not count.
    let asc = sandbox.base.join("asc/tools/asc");
    write_executable(&asc, "#!/bin/bash\necho '{\"data\":[]}'\n");
    let output = run(&mut sandbox.release(&["--dry-run"]));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "HIDE for Mac 1.0 (1); App Store Connect has up to 0 for the Mac\n"
    );
}

#[test]
fn without_an_answer_from_app_store_connect_nothing_is_archived() {
    let sandbox = Sandbox::new();
    let output = sandbox
        .release(&[])
        .env("FAKE_ASC_FAILS", "1")
        .output()
        .unwrap();
    assert!(!output.status.success(), "{}", report(&output));
    assert!(String::from_utf8_lossy(&output.stderr).contains("App Store Connect"));
    assert_eq!(sandbox.log("xcodebuild.log"), "");
}

#[test]
fn only_a_dry_run_is_asked_for_by_a_flag() {
    let sandbox = Sandbox::new();
    let output = sandbox.release(&["--now"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2), "{}", report(&output));
    assert_eq!(
        sandbox.log("asc.log"),
        "",
        "it does not even ask App Store Connect"
    );
}

#[test]
fn a_tree_that_differs_from_origin_main_is_refused() {
    // A change not committed, and a commit not pushed.
    type Change = fn(&Path);
    let changes: [(&str, Change); 2] = [
        ("an edit", |work| {
            fs::write(work.join("HIDE.xcodeproj/project.pbxproj"), "edited").unwrap()
        }),
        ("a commit", |work| {
            fs::write(work.join("novo.txt"), "x").unwrap();
            git(work, &["add", "-A"]);
            git(work, &["commit", "-q", "-m", "local"]);
        }),
    ];
    for (what, change) in changes {
        let sandbox = Sandbox::new();
        change(&sandbox.work());
        let output = sandbox.release(&[]).output().unwrap();
        assert!(!output.status.success(), "{what}: {}", report(&output));
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("origin/main"),
            "{what}: {}",
            report(&output)
        );
        assert_eq!(
            sandbox.log("xcodebuild.log"),
            "",
            "{what}: nothing is archived"
        );
        assert_eq!(
            sandbox.log("security.log"),
            "",
            "{what}: no keychain is unlocked"
        );
    }
}

#[test]
fn a_tree_that_differs_still_gives_its_number_in_a_dry_run() {
    let sandbox = Sandbox::new();
    fs::write(sandbox.work().join("novo.txt"), "x").unwrap();
    git(&sandbox.work(), &["add", "-A"]);
    let output = run(&mut sandbox.release(&["--dry-run"]));
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("HIDE for Mac 1.0 (13)"));
}

#[test]
fn a_commit_that_is_on_origin_main_since_the_checkout_is_refused() {
    // origin/main moved on: what is checked out is no longer what is on main.
    let sandbox = Sandbox::new();
    let other = sandbox.base.join("other");
    git(&sandbox.base, &["clone", "-q", "origin.git", "other"]);
    fs::write(other.join("novo.txt"), "x").unwrap();
    git(&other, &["add", "-A"]);
    git(&other, &["commit", "-q", "-m", "later"]);
    git(&other, &["push", "-q", "origin", "main"]);
    let output = sandbox.release(&[]).output().unwrap();
    assert!(!output.status.success(), "{}", report(&output));
    assert_eq!(sandbox.log("xcodebuild.log"), "");
}

#[test]
fn origin_main_is_archived_as_a_universal_mac_app_with_the_next_number_and_uploaded() {
    let sandbox = Sandbox::new();
    let output = run(&mut sandbox.release(&[]));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("HIDE for Mac 1.0 (13)"), "{stdout}");
    assert!(
        stdout
            .trim_end()
            .ends_with("uploaded HIDE for Mac 1.0 (13): next steps in docs/release.md"),
        "{stdout}"
    );

    let calls = sandbox.log("xcodebuild.log");
    let archive = calls
        .lines()
        .find(|l| l.starts_with("archive"))
        .expect(&calls);
    for expected in [
        "-scheme HIDE",
        "-configuration Release",
        "-destination generic/platform=macOS",
        "CURRENT_PROJECT_VERSION=13",
    ] {
        assert!(archive.contains(expected), "{expected}: {archive}");
    }
    let export = calls
        .lines()
        .find(|l| l.starts_with("-exportArchive"))
        .expect(&calls);
    // The API key goes to the upload; the key's file is the one in the folder of the settings.
    assert!(export.contains("-authenticationKeyID KEYFAKE"), "{export}");
    assert!(
        export.contains("-authenticationKeyIssuerID ISSUERFAKE"),
        "{export}"
    );
    assert!(
        export.contains("private_keys/AuthKey_KEYFAKE.p8"),
        "{export}"
    );
    assert!(
        sandbox.log("security.log").starts_with("unlock-keychain"),
        "the keychain of the certificates is unlocked before the export"
    );
}

#[test]
fn the_export_is_signed_for_the_mac_app_store_with_the_certificates_and_the_profile() {
    let sandbox = Sandbox::new();
    run(&mut sandbox.release(&[]));
    assert_eq!(sandbox.export_option("method"), "app-store-connect");
    assert_eq!(sandbox.export_option("destination"), "upload");
    assert_eq!(sandbox.export_option("teamID"), "635BWCCT3R");
    assert_eq!(sandbox.export_option("signingStyle"), "manual");
    assert_eq!(
        sandbox.export_option("signingCertificate"),
        "Apple Distribution"
    );
    assert_eq!(
        sandbox.export_option("installerSigningCertificate"),
        "3rd Party Mac Developer Installer"
    );
    assert_eq!(
        sandbox.export_option("provisioningProfiles.uk\\.hideapp\\.hide"),
        "HIDE para Mac App Store"
    );
    assert_eq!(
        sandbox.export_option("manageAppVersionAndBuildNumber"),
        "false"
    );
}

#[test]
fn the_certificates_and_the_profile_are_settings_with_the_names_above_as_defaults() {
    let sandbox = Sandbox::new();
    let env = sandbox.base.join("asc/env");
    let mut settings = fs::read_to_string(&env).unwrap();
    settings.push_str(
        "MAC_APP_CERTIFICATE=\"Apple Distribution: Someone (ABCDE12345)\"\n\
         MAC_INSTALLER_CERTIFICATE=\"3rd Party Mac Developer Installer\"\n\
         MAC_APP_PROFILE=\"HIDE Mac App Store 2027\"\n",
    );
    fs::write(&env, settings).unwrap();
    run(&mut sandbox.release(&[]));
    assert_eq!(
        sandbox.export_option("signingCertificate"),
        "Apple Distribution: Someone (ABCDE12345)"
    );
    assert_eq!(
        sandbox.export_option("installerSigningCertificate"),
        "3rd Party Mac Developer Installer"
    );
    assert_eq!(
        sandbox.export_option("provisioningProfiles.uk\\.hideapp\\.hide"),
        "HIDE Mac App Store 2027"
    );
}

#[test]
fn an_archive_that_is_not_the_build_asked_for_is_not_exported() {
    let sandbox = Sandbox::new();
    let output = sandbox
        .release(&[])
        .env("FAKE_BUNDLE_VERSION", "1")
        .output()
        .unwrap();
    assert!(!output.status.success(), "{}", report(&output));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("expected 13"),
        "{}",
        report(&output)
    );
    assert!(!sandbox.log("xcodebuild.log").contains("-exportArchive"));
}

#[test]
fn an_archive_for_a_newer_macos_than_12_is_not_exported() {
    let sandbox = Sandbox::new();
    let output = sandbox
        .release(&[])
        .env("FAKE_MINIMUM", "13.0")
        .output()
        .unwrap();
    assert!(!output.status.success(), "{}", report(&output));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("macOS 12.0"),
        "{}",
        report(&output)
    );
    assert!(!sandbox.log("xcodebuild.log").contains("-exportArchive"));
}

/// The version of the Mac is the project's MARKETING_VERSION, and the first is 1.0 (ADR-0002).
#[test]
fn the_version_of_the_mac_is_1_0() {
    let project = fs::read_to_string(repository().join("HIDE.xcodeproj/project.pbxproj")).unwrap();
    let versions: Vec<&str> = project
        .lines()
        .filter_map(|line| line.trim().strip_prefix("MARKETING_VERSION = "))
        .collect();
    // The app and the UI tests, Debug and Release.
    assert_eq!(versions, ["1.0;"; 4]);
}
