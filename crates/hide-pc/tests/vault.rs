//! The identity in the system's vault (ADR-0008), through the engine's `Identity`, as the app keeps
//! it: the Credential Manager on Windows, the Secret Service on Linux.
//!
//! These tests keep their identities in items of their own, `ui-test-…`, and remove them when they
//! end. They never read, write or remove the person's identity (`uk.hideapp.hide.identidade/v1` on
//! Windows, `service=uk.hideapp.hide.identidade` `account=v1` on Linux), nor anything on the Mac.
//!
//! Where they run:
//! - Windows: always; the Credential Manager is the account's.
//! - Linux: with `HIDE_TEST_SECRET_SERVICE=1`, inside a session bus whose Secret Service is a test
//!   one, unlocked (CI: `dbus-run-session` and `gnome-keyring-daemon --unlock`). Without it, they
//!   would use the person's keyring, and might ask for its password.
//! - Linux without a Secret Service: `HIDE_TEST_NO_SECRET_SERVICE=1`, inside a bus where nobody
//!   offers one; and always, in a child process given no session bus.
//! - Mac: hide-pc keeps no identity there, and never touches the Keychain.
mod support;

use std::time::{SystemTime, UNIX_EPOCH};

use hide_core::{Identity, IdentityStorage};
use hide_pc::VaultIdentityStorage;

/// A name for a test's item no other test, nor an earlier run, has used.
fn test_name(test: &str) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    format!("ui-test-{test}-{}-{}", std::process::id(), now.as_nanos())
}

/// A test's own item, removed when the test ends, whether it passed or not.
struct TestItem(VaultIdentityStorage);

impl TestItem {
    fn new(test: &str) -> Self {
        let storage = VaultIdentityStorage::for_ui_test(&test_name(test)).expect("a ui-test- name");
        TestItem(storage)
    }

    /// The same item, opened again as the app opens it when it starts.
    fn reopened(&self) -> VaultIdentityStorage {
        VaultIdentityStorage::for_ui_test(self.0.name()).unwrap()
    }
}

impl Drop for TestItem {
    fn drop(&mut self) {
        if let Err(error) = self.0.forget_ui_test_item() {
            eprintln!("the test's item {} was not removed: {error}", self.0.name());
        }
    }
}

/// Whether this system offers a vault the tests may write in.
fn has_test_vault() -> bool {
    if cfg!(windows) {
        return true;
    }
    if cfg!(target_os = "linux")
        && std::env::var_os("HIDE_TEST_SECRET_SERVICE").is_some_and(|v| v == "1")
    {
        return true;
    }
    eprintln!("no vault to test here: the test does nothing");
    false
}

#[test]
fn only_the_ui_tests_items_are_ever_removed() {
    assert!(VaultIdentityStorage::for_ui_test("v1").is_none());
    assert!(VaultIdentityStorage::for_ui_test("ui-test-").is_none());
    assert!(VaultIdentityStorage::for_ui_test("identidade-ui-test-x").is_none());
    let test = VaultIdentityStorage::for_ui_test("ui-test-x").expect("a ui-test- name");
    assert_eq!(test.name(), "ui-test-x");
    // The person's identity is refused before anything is asked of the system.
    let person = VaultIdentityStorage::new();
    assert_eq!(person.name(), "v1");
    assert!(person.forget_ui_test_item().is_err());
}

#[test]
fn the_identity_is_created_once_and_survives_reopening_the_storage() {
    if !has_test_vault() {
        return;
    }
    let item = TestItem::new("created-once");
    assert!(item.0.exists(), "the system's vault is there");
    let identity = Identity::new(item.reopened());
    assert_eq!(
        identity.code().unwrap(),
        None,
        "no identity before it is created"
    );

    let code = identity.create().unwrap();
    assert!(code.starts_with("npub1") && code.len() == 63, "{code}");
    assert_eq!(identity.code().unwrap().as_deref(), Some(code.as_str()));
    assert_eq!(
        identity.create().unwrap(),
        code,
        "creating again keeps the identity"
    );

    // As after the app is closed and opened again.
    let reopened = Identity::new(item.reopened());
    assert_eq!(reopened.code().unwrap(), Some(code.clone()));
    assert_eq!(reopened.create().unwrap(), code, "never replaced");
}

#[test]
fn the_first_key_kept_wins() {
    if !has_test_vault() {
        return;
    }
    let item = TestItem::new("first-wins");
    let storage = item.reopened();
    assert_eq!(storage.secret_key().unwrap(), None);
    let first = [7u8; 32];
    let second = [9u8; 32];
    assert_eq!(storage.keep(&first).unwrap(), first);
    assert_eq!(
        storage.keep(&second).unwrap(),
        first,
        "a second key is not kept"
    );
    assert_eq!(item.reopened().secret_key().unwrap(), Some(first.to_vec()));
}

#[test]
fn each_item_keeps_its_own_identity() {
    if !has_test_vault() {
        return;
    }
    let one = TestItem::new("one");
    let other = TestItem::new("other");
    let first = Identity::new(one.reopened()).create().unwrap();
    assert_eq!(Identity::new(other.reopened()).code().unwrap(), None);
    let second = Identity::new(other.reopened()).create().unwrap();
    assert_ne!(first, second);
    assert_eq!(Identity::new(one.reopened()).code().unwrap(), Some(first));
}

/// What a storage with no vault behind it does: it says so, has no identity and keeps none, and
/// Extrair still gives open messages. An addressed one is not for this PC. Windows always has one.
#[cfg(not(windows))]
fn says_it_does_not_exist() {
    use hide_core::{HideError, Kind};

    let storage = VaultIdentityStorage::for_ui_test(&test_name("absent")).unwrap();
    assert!(!storage.exists(), "there is no vault");
    let identity = Identity::new(storage);
    assert_eq!(identity.code(), Ok(None));
    assert_eq!(identity.create(), Err(HideError::IdentityUnavailable));

    let hide = support::hide();
    let open = hide
        .extract_as(&support::fixture("web/aberta.png"), &identity)
        .unwrap();
    assert_eq!(open.kind, Kind::Open);
    assert_eq!(
        open.text,
        "Mensagem aberta — ação, coração 🌿\nsegunda linha"
    );
    let addressed = hide.extract_as(&support::fixture("web/destinada.png"), &identity);
    assert_eq!(addressed.err(), Some(HideError::NotForYou));
}

#[cfg(target_os = "macos")]
#[test]
fn on_the_mac_hide_pc_keeps_no_identity() {
    says_it_does_not_exist();
}

/// On a Linux with no Secret Service the storage says that it does not exist, instead of failing
/// when the identity is kept. In CI this also runs inside a bus where nobody offers one; elsewhere
/// it runs itself again in a child process that has no session bus at all.
#[cfg(target_os = "linux")]
#[test]
fn without_a_secret_service_the_storage_does_not_exist() {
    if std::env::var_os("HIDE_TEST_NO_SECRET_SERVICE").is_some_and(|v| v == "1") {
        says_it_does_not_exist();
        return;
    }
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "without_a_secret_service_the_storage_does_not_exist",
            "--exact",
            "--nocapture",
        ])
        .env("HIDE_TEST_NO_SECRET_SERVICE", "1")
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            "unix:path=/nonexistent/hide-test-bus",
        )
        .status()
        .unwrap();
    assert!(status.success(), "{status}");
}
