//! When quick unlock (Windows Hello, Android biometrics) may stand in for the master password
//! (issue #4). Someone who knows the device's PIN or account password can get into the OS
//! session; quick unlock then only works after the master password was entered on this device:
//!
//! - after every boot (the front end passes the boot id in [`crate::EngineConfig::boot_id`]);
//! - after an OS lock, when [`UnlockPolicy::require_after_os_lock`] is on ([`Engine::note_os_lock`]);
//!   then also after every start of the engine, since a lock while nothing watched cannot be seen;
//! - after "Lock and require password" ([`Engine::lock_require_password`]);
//! - after every start of the app, when [`UnlockPolicy::memory_only`] is on.
//!
//! The state is local to this device (store meta [`meta::UNLOCK_POLICY`], never an op, never
//! synced) and survives restarts. Anyone who can edit the data folder can clear it. A requirement
//! noted during a run is also kept in memory, so a failed write does not drop it.

use std::sync::atomic::Ordering;

use lp_core::cbor;
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use crate::keys::meta;
use crate::{Engine, EngineError, GrantPurpose, PasswordGrant, Result};

/// Why the next unlock needs the master password (shown on the unlock screen).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PasswordReason {
    /// The device started since the last master-password unlock (or its boot id is unknown).
    Boot,
    /// The OS session was locked (or the device slept) with "require after OS lock" on.
    OsLock,
    /// The user chose "Lock and require password".
    Manual,
    /// In-memory mode: no master-password unlock in this run of the app yet.
    AppRestart,
}

/// The two settings, shown in Settings > Security.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnlockPolicy {
    /// Locking the OS session (or sleep) makes the next unlock password-only.
    pub require_after_os_lock: bool,
    /// Quick unlock only after a master-password unlock in this run of the app.
    pub memory_only: bool,
}

/// The stored value. A missing or unreadable one is the default: no password unlock on record,
/// so the master password is needed (the safe side).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct UnlockState {
    #[serde(default)]
    require_after_os_lock: bool,
    #[serde(default)]
    memory_only: bool,
    /// The boot id at the last master-password unlock.
    #[serde(default)]
    last_password_boot: Option<String>,
    #[serde(default)]
    os_lock_pending: bool,
    #[serde(default)]
    manual_pending: bool,
}

impl Engine {
    /// The stored state. A missing record is the default (no password unlock on record). So is
    /// a damaged one, which a later write replaces; a failed read is an error.
    fn try_read_unlock_state(store: &lp_store::Store) -> Result<UnlockState> {
        Ok(match store.meta_get(meta::UNLOCK_POLICY)? {
            Some(bytes) => cbor::from_slice(&bytes).unwrap_or_else(|e| {
                warn!(error = %e, "unlock policy damaged; the master password is required");
                UnlockState::default()
            }),
            None => UnlockState::default(),
        })
    }

    /// For decisions only: a failed read gives the default, which requires the password.
    fn read_unlock_state(store: &lp_store::Store) -> UnlockState {
        Self::try_read_unlock_state(store).unwrap_or_else(|e| {
            warn!(error = %e, "unlock policy unreadable; the master password is required");
            UnlockState::default()
        })
    }

    /// Reads, changes and writes the state under one store lock; an unchanged state is not
    /// written. A failed read writes nothing, so it cannot turn the settings off.
    pub(crate) fn update_unlock_state(&self, f: impl FnOnce(&mut UnlockState)) -> Result<()> {
        self.with_store(|s| {
            let old = Self::try_read_unlock_state(s)?;
            let mut state = old.clone();
            f(&mut state);
            if state != old {
                s.meta_set(meta::UNLOCK_POLICY, &cbor::to_vec(&state)?)?;
            }
            Ok(())
        })
    }

    /// Why quick unlock may not be used right now, whether or not it is set up; `None` when
    /// it may. The first reason that applies, in the order of [`PasswordReason`].
    pub fn password_reason(&self) -> Option<PasswordReason> {
        let state = self.with_store(|s| Self::read_unlock_state(s));
        let inner = &*self.inner;
        if state.memory_only {
            inner.memory_only_latch.store(true, Ordering::SeqCst);
        }
        let boot = inner.config.boot_id.as_deref();
        if boot.is_none() || boot != state.last_password_boot.as_deref() {
            Some(PasswordReason::Boot)
        } else if state.os_lock_pending || inner.os_lock_pending_mem.load(Ordering::SeqCst) {
            Some(PasswordReason::OsLock)
        } else if state.manual_pending || inner.manual_pending_mem.load(Ordering::SeqCst) {
            Some(PasswordReason::Manual)
        } else if inner.memory_only_latch.load(Ordering::SeqCst)
            && !inner.password_unlocked_this_run.load(Ordering::SeqCst)
        {
            Some(PasswordReason::AppRestart)
        } else {
            None
        }
    }

    /// Quick unlock is set up and may be used now. Callers that decide whether to offer quick
    /// unlock use this; [`Engine::quick_unlock_enabled`] only says it is set up.
    pub fn quick_unlock_allowed_now(&self) -> bool {
        self.quick_unlock_state().0
    }

    /// (quick unlock may be used now, why the password is needed). The reason is given only
    /// when quick unlock is set up: otherwise the password is the only way anyway.
    pub fn quick_unlock_state(&self) -> (bool, Option<PasswordReason>) {
        if !self.quick_unlock_enabled() {
            return (false, None);
        }
        let reason = self.password_reason();
        (reason.is_none(), reason)
    }

    /// Refuses with [`EngineError::PasswordRequired`] unless quick unlock may be used now.
    pub(crate) fn check_quick_unlock_allowed(&self) -> Result<()> {
        match self.password_reason() {
            None => Ok(()),
            Some(reason) => {
                info!(target: "lp_prompt", ?reason, "quick unlock refused: password required");
                Err(EngineError::PasswordRequired)
            }
        }
    }

    /// The OS-lock count to pass to [`Engine::record_password_unlock`], read before the
    /// password is checked.
    pub(crate) fn os_locks_seen(&self) -> u64 {
        self.inner.os_locks.load(Ordering::SeqCst)
    }

    /// The master password was just entered and accepted (an unlock, a new or joined vault):
    /// clears the pending reasons for this boot and this run. `os_locks_before` is
    /// [`Engine::os_locks_seen`] from before the password check: an OS lock noted since then
    /// stays pending.
    pub(crate) fn record_password_unlock(&self, os_locks_before: u64) {
        self.inner
            .password_unlocked_this_run
            .store(true, Ordering::SeqCst);
        let boot = self.inner.config.boot_id.clone();
        if let Err(e) = self.update_unlock_state(|s| {
            s.last_password_boot = boot;
            // Compared under the store lock that `note_os_lock` writes under.
            if self.os_locks_seen() == os_locks_before {
                s.os_lock_pending = false;
                self.inner
                    .os_lock_pending_mem
                    .store(false, Ordering::SeqCst);
            }
            s.manual_pending = false;
            self.inner.manual_pending_mem.store(false, Ordering::SeqCst);
        }) {
            // Only quick unlock stays refused until the next password unlock: the safe side.
            warn!(error = %e, "could not record the password unlock");
        }
    }

    /// Locks and makes the next unlock password-only, also across restarts. Works when the
    /// vault is already locked.
    pub fn lock_require_password(&self) -> Result<()> {
        self.lock();
        // Before the read, so a failed read or write keeps it.
        self.inner.manual_pending_mem.store(true, Ordering::SeqCst);
        self.update_unlock_state(|s| s.manual_pending = true)
    }

    /// The OS session was locked or the device is going to sleep: with
    /// [`UnlockPolicy::require_after_os_lock`] on, the next unlock is password-only, whether
    /// the vault is unlocked now or not. Does not lock the vault (auto-lock does that).
    pub fn note_os_lock(&self) -> Result<()> {
        if self.inner.vault.read().expect("vault").is_none() {
            return Ok(());
        }
        self.update_unlock_state(|s| {
            // Under the store lock, so a password unlock's comparison sees it or its write.
            self.inner.os_locks.fetch_add(1, Ordering::SeqCst);
            if s.require_after_os_lock {
                s.os_lock_pending = true;
                self.inner.os_lock_pending_mem.store(true, Ordering::SeqCst);
            }
        })
    }

    /// At start and after a vault replacement: with "require after OS lock" on, an OS lock
    /// may have happened while nothing watched (LocalPass not running; on Android the process
    /// is stopped often), so one is assumed.
    pub(crate) fn assume_unseen_os_lock(&self) {
        if self.inner.vault.read().expect("vault").is_none() {
            return;
        }
        if let Err(e) = self.update_unlock_state(|s| {
            if s.require_after_os_lock {
                s.os_lock_pending = true;
                self.inner.os_lock_pending_mem.store(true, Ordering::SeqCst);
            }
        }) {
            // Quick unlock then stays allowed only if nothing else requires the password.
            warn!(error = %e, "could not record an assumed OS lock");
        }
    }

    pub fn unlock_policy(&self) -> UnlockPolicy {
        let s = self.with_store(|s| Self::read_unlock_state(s));
        if s.memory_only {
            self.inner.memory_only_latch.store(true, Ordering::SeqCst);
        }
        UnlockPolicy {
            require_after_os_lock: s.require_after_os_lock,
            memory_only: self.inner.memory_only_latch.load(Ordering::SeqCst),
        }
    }

    /// Changes the settings. Turning one on needs nothing; turning one off weakens the
    /// protection and needs a [`GrantPurpose::WeakenUnlockPolicy`] grant from this session.
    pub fn set_unlock_policy(
        &self,
        policy: UnlockPolicy,
        grant: Option<PasswordGrant>,
    ) -> Result<()> {
        let current = self.unlock_policy();
        let weakens = (current.require_after_os_lock && !policy.require_after_os_lock)
            || (current.memory_only && !policy.memory_only);
        let session = if weakens {
            let grant = grant.ok_or(EngineError::PasswordCheckExpired)?;
            self.check_grant(&grant, GrantPurpose::WeakenUnlockPolicy)?;
            // Held so no lock or unlock lands between the check and the write.
            let guard = self.session();
            self.check_grant(&grant, GrantPurpose::WeakenUnlockPolicy)?;
            Some(guard)
        } else {
            None
        };
        let result = self.update_unlock_state(|s| {
            s.require_after_os_lock = policy.require_after_os_lock;
            s.memory_only = policy.memory_only;
            if policy.memory_only {
                self.inner.memory_only_latch.store(true, Ordering::SeqCst);
            }
        });
        if result.is_ok() && !policy.memory_only {
            self.inner.memory_only_latch.store(false, Ordering::SeqCst);
        }
        drop(session);
        result
    }
}

#[cfg(test)]
impl Engine {
    /// (OS lock pending, manual pending) as stored in the active generation.
    pub(crate) fn pending_for_tests(&self) -> (bool, bool) {
        let s = self.with_store(|s| Self::read_unlock_state(s));
        (s.os_lock_pending, s.manual_pending)
    }

    pub(crate) fn set_pending_for_tests(&self, os_lock: bool, manual: bool) {
        self.update_unlock_state(|s| {
            s.os_lock_pending = os_lock;
            s.manual_pending = manual;
        })
        .unwrap();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use lp_core::crypto::KdfParams;

    use super::*;
    use crate::{EngineConfig, FileSecretStore};

    const PW: &str = "master password";

    fn engine(dir: &std::path::Path) -> Engine {
        let mut c = EngineConfig::new(dir, "test");
        c.kdf = KdfParams::insecure_for_tests();
        c.boot_id = Some("boot".into());
        Engine::open(c, Arc::new(FileSecretStore::new(dir.join("device.key")))).unwrap()
    }

    #[test]
    fn an_os_lock_during_a_password_unlock_stays_pending() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        e.create_vault(PW, "Laptop").unwrap();
        let on = UnlockPolicy {
            require_after_os_lock: true,
            memory_only: false,
        };
        e.set_unlock_policy(on, None).unwrap();
        e.note_os_lock().unwrap();
        assert_eq!(e.password_reason(), Some(PasswordReason::OsLock));

        // The lock lands after the unlock read the count (during Argon2, say).
        let before = e.os_locks_seen();
        e.note_os_lock().unwrap();
        e.record_password_unlock(before);
        assert_eq!(e.password_reason(), Some(PasswordReason::OsLock));

        // No lock in between: cleared.
        let before = e.os_locks_seen();
        e.record_password_unlock(before);
        assert_eq!(e.password_reason(), None);
    }

    #[test]
    fn a_damaged_record_requires_the_password_and_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        e.create_vault(PW, "Laptop").unwrap();
        assert_eq!(e.password_reason(), None);
        e.with_store(|s| s.meta_set(meta::UNLOCK_POLICY, b"\xff not cbor"))
            .unwrap();
        assert_eq!(e.password_reason(), Some(PasswordReason::Boot));
        e.lock();
        e.unlock(PW).unwrap();
        assert_eq!(e.password_reason(), None);
    }

    /// Stands in for a failed write: the stored record does not show what the run noted.
    fn clear_stored_record(e: &Engine) {
        let cleared = UnlockState {
            require_after_os_lock: true,
            last_password_boot: Some("boot".into()),
            ..UnlockState::default()
        };
        e.with_store(|s| s.meta_set(meta::UNLOCK_POLICY, &cbor::to_vec(&cleared).unwrap()))
            .unwrap();
    }

    #[test]
    fn memory_only_survives_a_rewrite_of_the_stored_record() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        e.create_vault(PW, "Laptop").unwrap();
        let on = UnlockPolicy {
            require_after_os_lock: false,
            memory_only: true,
        };
        e.set_unlock_policy(on, None).unwrap();
        drop(e);

        // A new run of the app: no password unlock yet.
        let e = engine(dir.path());
        assert_eq!(e.password_reason(), Some(PasswordReason::AppRestart));
        clear_stored_record(&e);
        assert_eq!(e.password_reason(), Some(PasswordReason::AppRestart));
        assert!(e.unlock_policy().memory_only);
        // Turning it off still needs the password grant.
        let off = UnlockPolicy {
            require_after_os_lock: true,
            memory_only: false,
        };
        assert!(matches!(
            e.set_unlock_policy(off, None),
            Err(EngineError::PasswordCheckExpired)
        ));
    }

    #[test]
    fn an_os_lock_survives_a_rewrite_of_the_stored_record() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        e.create_vault(PW, "Laptop").unwrap();
        let on = UnlockPolicy {
            require_after_os_lock: true,
            memory_only: false,
        };
        e.set_unlock_policy(on, None).unwrap();
        e.note_os_lock().unwrap();
        // Same as a write that failed: the stored record does not show the lock.
        clear_stored_record(&e);
        assert_eq!(e.password_reason(), Some(PasswordReason::OsLock));

        e.lock();
        e.unlock(PW).unwrap();
        assert_eq!(e.password_reason(), None);
    }

    #[test]
    fn a_manual_lock_survives_a_rewrite_of_the_stored_record() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        e.create_vault(PW, "Laptop").unwrap();
        e.lock_require_password().unwrap();
        clear_stored_record(&e);
        assert_eq!(e.password_reason(), Some(PasswordReason::Manual));

        e.unlock(PW).unwrap();
        assert_eq!(e.password_reason(), None);
    }

    #[test]
    fn an_unchanged_state_is_not_written() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        e.create_vault(PW, "Laptop").unwrap();
        // A damaged record reads as the default, so a no-op update leaves its bytes alone.
        e.with_store(|s| s.meta_set(meta::UNLOCK_POLICY, b"\xff not cbor"))
            .unwrap();
        e.update_unlock_state(|s| s.manual_pending = false).unwrap();
        let raw = e.with_store(|s| s.meta_get(meta::UNLOCK_POLICY)).unwrap();
        assert_eq!(raw.as_deref(), Some(&b"\xff not cbor"[..]));
    }
}
