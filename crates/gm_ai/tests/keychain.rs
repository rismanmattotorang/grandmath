//! The real keychain of this computer. Not run by default, because it writes there:
//! `cargo test -p gm_ai --test keychain -- --ignored`.
#![allow(clippy::unwrap_used, reason = "a failed step is a failed test")]

use gm_ai::{KeyStore, ProviderId, Secret, SystemKeys};

#[test]
#[ignore = "writes to the keychain of this computer"]
fn a_key_is_kept_and_removed() {
    let keys = SystemKeys;
    let provider = ProviderId::OpenRouter;
    assert!(
        keys.get(provider).unwrap().is_none(),
        "there is a real key here; it is left alone"
    );
    let key = Secret::new("not-a-real-key").unwrap();
    keys.set(provider, &key).unwrap();
    let found = keys.get(provider).unwrap();
    keys.remove(provider).unwrap();
    assert_eq!(found, Some(key));
    assert!(keys.get(provider).unwrap().is_none());
    keys.remove(provider).unwrap();
}
