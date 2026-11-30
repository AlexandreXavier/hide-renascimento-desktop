//! What the UI tests may do to the Keychain: an item of their own, removed when they finish, and
//! never the person's identity (service `uk.hideapp.hide.identidade`, account `v1`). The Keychain
//! itself needs the signed app, so the UI test exercises it.

use hide_macos::KeychainIdentityStorage;

#[test]
fn a_ui_test_has_an_item_of_its_own_and_never_the_identitys() {
    assert!(KeychainIdentityStorage::for_ui_test("ui-test-1234").is_some());
    for account in ["v1", "", "ui-test-", "teste", "V1"] {
        assert!(
            KeychainIdentityStorage::for_ui_test(account).is_none(),
            "{account:?}"
        );
    }
}

#[test]
fn the_identitys_own_item_is_never_removed() {
    assert!(
        KeychainIdentityStorage::new()
            .forget_ui_test_item()
            .is_err()
    );
}
