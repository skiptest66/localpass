//! Issue #4: quick unlock only after the master password was entered in this boot, after an OS
//! lock (setting), after "Lock and require password", and in this app run (setting).

use std::path::Path;
use std::sync::Arc;

use lp_core::crypto::{KdfParams, Key32};
use lp_engine::{
    Engine, EngineConfig, EngineError, FileSecretStore, GrantPurpose, PasswordReason, UnlockPolicy,
    VaultStatus, provider,
};
use serde_json::{Value, json};

const PW: &str = "master pw";

fn engine(dir: &Path, boot: Option<&str>) -> Engine {
    let mut c = EngineConfig::new(dir, "test");
    c.kdf = KdfParams::insecure_for_tests();
    c.boot_id = boot.map(str::to_string);
    Engine::open(c, Arc::new(FileSecretStore::new(dir.join("device.key")))).unwrap()
}

/// A vault with quick unlock set up, locked; the password was last entered in boot "b1".
fn enrolled(dir: &Path) -> (Engine, Key32) {
    let e = engine(dir, Some("b1"));
    e.create_vault(PW, "Laptop").unwrap();
    let key = Key32::random().unwrap();
    let grant = e
        .confirm_password(PW, GrantPurpose::QuickUnlockEnable)
        .unwrap();
    e.quick_unlock_enable(&key, grant).unwrap();
    e.lock();
    (e, key)
}

fn refused(e: &Engine, key: &Key32, reason: PasswordReason) {
    assert_eq!(e.password_reason(), Some(reason));
    assert!(!e.quick_unlock_allowed_now());
    assert!(matches!(
        e.unlock_quick(key),
        Err(EngineError::PasswordRequired)
    ));
    assert_eq!(e.status(), VaultStatus::Locked);
}

fn quick_works(e: &Engine, key: &Key32) {
    assert_eq!(e.password_reason(), None);
    assert!(e.quick_unlock_allowed_now());
    e.unlock_quick(key).unwrap();
    assert_eq!(e.status(), VaultStatus::Unlocked);
    e.lock();
}

fn status(e: &Engine) -> Value {
    let reply: Value =
        serde_json::from_str(&provider::call(e, &json!({"op": "status"}).to_string())).unwrap();
    reply["ok"].clone()
}

#[test]
fn a_new_boot_needs_the_password_once() {
    let dir = tempfile::tempdir().unwrap();
    let (e, key) = enrolled(dir.path());
    // Creating the vault counts as entering the password in this boot.
    quick_works(&e, &key);
    drop(e);

    let e = engine(dir.path(), Some("b2"));
    assert!(
        e.quick_unlock_enabled(),
        "still set up, only not usable now"
    );
    refused(&e, &key, PasswordReason::Boot);
    assert!(matches!(
        e.unlock("wrong pw"),
        Err(EngineError::WrongPassword)
    ));
    refused(&e, &key, PasswordReason::Boot);
    e.unlock(PW).unwrap();
    e.lock();
    quick_works(&e, &key);
    drop(e);

    // The same boot again (the app restarted): still fine.
    let e = engine(dir.path(), Some("b2"));
    quick_works(&e, &key);
}

#[test]
fn an_unknown_boot_id_never_allows_quick_unlock() {
    let dir = tempfile::tempdir().unwrap();
    let (e, key) = enrolled(dir.path());
    drop(e);
    let e = engine(dir.path(), None);
    refused(&e, &key, PasswordReason::Boot);
    e.unlock(PW).unwrap();
    e.lock();
    refused(&e, &key, PasswordReason::Boot);
    drop(e);
    // A password unlock in a run without a boot id does not count for a known boot either.
    let e = engine(dir.path(), Some("b9"));
    refused(&e, &key, PasswordReason::Boot);
}

#[test]
fn os_lock_requires_the_password_only_with_the_setting_on() {
    let dir = tempfile::tempdir().unwrap();
    let (e, key) = enrolled(dir.path());
    e.note_os_lock().unwrap();
    quick_works(&e, &key);

    e.set_unlock_policy(
        UnlockPolicy {
            require_after_os_lock: true,
            memory_only: false,
        },
        None,
    )
    .unwrap();
    // Vault already locked when the OS locks.
    e.note_os_lock().unwrap();
    refused(&e, &key, PasswordReason::OsLock);
    // Signing back into the OS changes nothing; a relaunch keeps it.
    drop(e);
    let e = engine(dir.path(), Some("b1"));
    refused(&e, &key, PasswordReason::OsLock);
    e.unlock(PW).unwrap();
    // OS lock while unlocked.
    e.note_os_lock().unwrap();
    e.lock();
    refused(&e, &key, PasswordReason::OsLock);
    e.unlock(PW).unwrap();
    e.lock();
    quick_works(&e, &key);
}

#[test]
fn lock_and_require_password_survives_a_relaunch() {
    let dir = tempfile::tempdir().unwrap();
    let (e, key) = enrolled(dir.path());
    e.unlock_quick(&key).unwrap();
    e.lock_require_password().unwrap();
    assert_eq!(e.status(), VaultStatus::Locked);
    refused(&e, &key, PasswordReason::Manual);
    // Also when already locked.
    e.lock_require_password().unwrap();
    drop(e);
    let e = engine(dir.path(), Some("b1"));
    refused(&e, &key, PasswordReason::Manual);
    // Confirming the password for an action does not clear it; only an unlock does.
    e.unlock(PW).unwrap();
    e.lock_require_password().unwrap();
    e.unlock(PW).unwrap();
    let _ = e.confirm_password(PW, GrantPurpose::ExportJson).unwrap();
    e.lock();
    quick_works(&e, &key);
}

#[test]
fn memory_only_needs_a_password_unlock_in_every_run() {
    let dir = tempfile::tempdir().unwrap();
    let (e, key) = enrolled(dir.path());
    e.set_unlock_policy(
        UnlockPolicy {
            require_after_os_lock: false,
            memory_only: true,
        },
        None,
    )
    .unwrap();
    quick_works(&e, &key);
    drop(e);
    let e = engine(dir.path(), Some("b1"));
    refused(&e, &key, PasswordReason::AppRestart);
    e.unlock(PW).unwrap();
    e.lock();
    quick_works(&e, &key);
}

#[test]
fn turning_a_setting_off_needs_the_password() {
    let dir = tempfile::tempdir().unwrap();
    let (e, _key) = enrolled(dir.path());
    let on = UnlockPolicy {
        require_after_os_lock: true,
        memory_only: true,
    };
    e.set_unlock_policy(on, None).unwrap();
    assert_eq!(e.unlock_policy(), on);
    let off = UnlockPolicy::default();
    assert!(matches!(
        e.set_unlock_policy(off, None),
        Err(EngineError::PasswordCheckExpired)
    ));
    e.unlock(PW).unwrap();
    let wrong = e
        .confirm_password(PW, GrantPurpose::QuickUnlockEnable)
        .unwrap();
    assert!(matches!(
        e.set_unlock_policy(off, Some(wrong)),
        Err(EngineError::PasswordCheckExpired)
    ));
    // A grant from before a lock is worthless.
    let stale = e
        .confirm_password(PW, GrantPurpose::WeakenUnlockPolicy)
        .unwrap();
    e.lock();
    e.unlock(PW).unwrap();
    assert!(matches!(
        e.set_unlock_policy(off, Some(stale)),
        Err(EngineError::PasswordCheckExpired)
    ));
    assert_eq!(e.unlock_policy(), on);
    let grant = e
        .confirm_password(PW, GrantPurpose::WeakenUnlockPolicy)
        .unwrap();
    e.set_unlock_policy(off, Some(grant)).unwrap();
    assert_eq!(e.unlock_policy(), off);
    // Turning on again needs nothing, also while locked.
    e.lock();
    e.set_unlock_policy(on, None).unwrap();
    assert_eq!(e.unlock_policy(), on);
}

#[test]
fn provider_status_offers_quick_unlock_only_when_allowed() {
    let dir = tempfile::tempdir().unwrap();
    let (e, key) = enrolled(dir.path());
    assert_eq!(status(&e)["quickUnlock"], true);
    assert_eq!(status(&e)["passwordReason"], Value::Null);
    e.lock_require_password().unwrap();
    assert_eq!(status(&e)["quickUnlock"], false);
    assert_eq!(status(&e)["passwordReason"], "manual");
    let reply: Value = serde_json::from_str(&provider::call(
        &e,
        &json!({"op": "unlockQuick", "key": data_encoding::BASE64.encode(key.as_bytes())})
            .to_string(),
    ))
    .unwrap();
    assert_eq!(reply["error"]["code"], "passwordRequired");
    drop(e);
    let e = engine(dir.path(), Some("b2"));
    assert_eq!(status(&e)["quickUnlock"], false);
    assert_eq!(status(&e)["passwordReason"], "boot");
}

#[test]
fn an_os_lock_while_no_engine_ran_is_assumed() {
    let dir = tempfile::tempdir().unwrap();
    let (e, key) = enrolled(dir.path());
    e.set_unlock_policy(
        UnlockPolicy {
            require_after_os_lock: true,
            memory_only: false,
        },
        None,
    )
    .unwrap();
    e.unlock(PW).unwrap();
    e.lock();
    quick_works(&e, &key);
    drop(e);
    // Quit, OS lock, relaunch in the same boot: the lock could not be seen.
    let e = engine(dir.path(), Some("b1"));
    refused(&e, &key, PasswordReason::OsLock);
    e.unlock(PW).unwrap();
    e.lock();
    quick_works(&e, &key);
}
