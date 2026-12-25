//! Windows Hello quick unlock.
//!
//! A Hello-protected RSA key (TPM-backed when available) signs a fixed
//! challenge. PKCS#1 v1.5 signatures are deterministic, so the signature is
//! stable key material: the quick-unlock key is HKDF(signature). The private
//! key never leaves Windows, and every signature needs a Hello gesture.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use lp_core::crypto::{Key32, hkdf_sha256};
use windows::Security::Credentials::{
    KeyCredentialCreationOption, KeyCredentialManager, KeyCredentialRetrievalResult,
    KeyCredentialStatus,
};
use windows::Security::Cryptography::CryptographicBuffer;
use windows::core::{HSTRING, Interface, RuntimeType};
use windows_future::{IAsyncInfo, IAsyncOperation};

fn status_error(status: KeyCredentialStatus) -> String {
    match status {
        // The UI treats this exact text as "the user backed out" and stays quiet.
        KeyCredentialStatus::UserCanceled | KeyCredentialStatus::UserPrefersPassword => {
            "cancelled".into()
        }
        KeyCredentialStatus::NotFound => {
            "Windows Hello key not found; turn quick unlock off and on again".into()
        }
        KeyCredentialStatus::SecurityDeviceLocked => {
            "the security device is locked; try again later".into()
        }
        other => format!("Windows Hello failed ({})", other.0),
    }
}

pub fn available() -> bool {
    KeyCredentialManager::IsSupportedAsync()
        .and_then(|op| op.join())
        .unwrap_or(false)
}

fn credential_name(vault_id: &str) -> HSTRING {
    HSTRING::from(format!("LocalPass-{}", &vault_id[..vault_id.len().min(16)]))
}

/// The Windows Security dialogs on screen and the running checks they belong to. Several checks
/// can run at once (an unlock and a browser's passkey check), and cancelling one must not close
/// the dialog of another.
struct Dialogs {
    /// What was on screen at the last look.
    visible: Vec<isize>,
    /// The running checks, oldest first.
    checks: Vec<Check>,
    next_id: u64,
}

struct Check {
    id: u64,
    /// Its dialogs that are on screen, in the order they appeared.
    dialogs: Vec<isize>,
    /// Those of `dialogs` that its watcher has not raised yet.
    to_raise: Vec<isize>,
}

impl Dialogs {
    const fn new() -> Self {
        Self {
            visible: Vec::new(),
            checks: Vec::new(),
            next_id: 0,
        }
    }

    /// Takes in the dialogs on screen now. One that was not there at the last look (new, or gone
    /// and back) belongs to the check started last of those without a dialog, or, when all have
    /// one, to the check started last. Without a running check it is somebody else's.
    fn observe(&mut self, visible: Vec<isize>) {
        for check in &mut self.checks {
            check.dialogs.retain(|d| visible.contains(d));
            check.to_raise.retain(|d| visible.contains(d));
        }
        for &dialog in visible.iter().filter(|d| !self.visible.contains(d)) {
            let without = self.checks.iter().rposition(|c| c.dialogs.is_empty());
            if let Some(owner) = without.or(self.checks.len().checked_sub(1)) {
                self.checks[owner].dialogs.push(dialog);
                self.checks[owner].to_raise.push(dialog);
            }
        }
        self.visible = visible;
    }

    fn start(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.checks.push(Check {
            id,
            dialogs: Vec::new(),
            to_raise: Vec::new(),
        });
        id
    }

    fn end(&mut self, id: u64) {
        self.checks.retain(|c| c.id != id);
    }

    /// The dialogs of a check that appeared since the last call, each returned once per
    /// appearance. `None` when the check is over.
    fn take_appeared(&mut self, id: u64) -> Option<Vec<isize>> {
        let check = self.checks.iter_mut().find(|c| c.id == id)?;
        Some(std::mem::take(&mut check.to_raise))
    }

    /// The dialog to close when a check is cancelled. The oldest: one that appeared beside it
    /// later may be another program's Windows Security window.
    fn oldest(&self, id: u64) -> Option<isize> {
        let check = self.checks.iter().find(|c| c.id == id)?;
        check.dialogs.first().copied()
    }
}

static DIALOGS: Mutex<Dialogs> = Mutex::new(Dialogs::new());

/// [`DIALOGS`], brought up to date. The windows are listed under the lock, so that two watchers
/// cannot hand in their lists in the wrong order.
fn dialogs_now() -> MutexGuard<'static, Dialogs> {
    let mut dialogs = DIALOGS.lock().expect("hello dialogs");
    dialogs.observe(crate::focus::security_dialogs());
    dialogs
}

/// Watches for the Hello dialog of one check, until dropped, and brings it in front of
/// everything each time it appears: it sometimes opens behind the window the user was in, with
/// only its taskbar button flashing, and it comes back after a wrong PIN. Only once per
/// appearance, so the user can go to another program while it stays open. Logs, for the prompt
/// log, what had the foreground when the check started and 300 ms later, and whether and when
/// the dialog appeared.
struct Watch {
    check: u64,
}

impl Watch {
    fn start(why: &'static str) -> Arc<Self> {
        let started = Instant::now();
        let (check, already_open) = {
            let mut dialogs = dialogs_now();
            (dialogs.start(), dialogs.visible.len())
        };
        tracing::info!(
            target: "lp_prompt",
            "{why}: Windows Hello starting; foreground: {}; Windows Security windows already open: \
             {already_open}",
            crate::focus::foreground_description(),
        );
        std::thread::spawn(move || {
            let (mut raised, mut reported, mut missed) = (false, false, false);
            loop {
                // A dialog can stay unanswered for hours: look less often after a while.
                let early = started.elapsed() < Duration::from_secs(5);
                std::thread::sleep(Duration::from_millis(if early { 25 } else { 100 }));
                let appeared = dialogs_now().take_appeared(check);
                let Some(appeared) = appeared else {
                    return;
                };
                let elapsed = started.elapsed();
                for dialog in appeared {
                    tracing::info!(
                        target: "lp_prompt",
                        "{why}: Hello dialog appeared{} after {} ms ({})",
                        if raised { " again" } else { "" },
                        elapsed.as_millis(),
                        crate::focus::describe_raw(dialog)
                    );
                    raised = true;
                    let in_front = crate::focus::bring_to_front(dialog, why);
                    tracing::info!(target: "lp_prompt", "{why}: Hello dialog in front: {in_front}");
                }
                if !reported && elapsed >= Duration::from_millis(300) {
                    reported = true;
                    tracing::info!(
                        target: "lp_prompt",
                        "{why}: 300 ms after Windows Hello started: foreground {}; dialog found: \
                         {raised}",
                        crate::focus::foreground_description(),
                    );
                }
                if !raised && !missed && elapsed >= Duration::from_secs(5) {
                    missed = true;
                    tracing::info!(
                        target: "lp_prompt",
                        "{why}: no Hello dialog appeared within 5 s"
                    );
                }
            }
        });
        Arc::new(Self { check })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        DIALOGS.lock().expect("hello dialogs").end(self.check);
    }
}

/// Derives the quick-unlock key, prompting for Windows Hello. With `create`,
/// a new Hello key replaces any previous one for this vault. `why` says who asked (for the log).
pub fn derive_key(
    vault_id: &str,
    create: bool,
    cancel: &CancelHandle,
    why: &'static str,
) -> Result<Key32, String> {
    let name = credential_name(vault_id);
    let watch = Watch::start(why);
    let retrieved: KeyCredentialRetrievalResult = cancel.wait(&watch, || {
        if create {
            KeyCredentialManager::RequestCreateAsync(
                &name,
                KeyCredentialCreationOption::ReplaceExisting,
            )
        } else {
            KeyCredentialManager::OpenAsync(&name)
        }
    })?;
    let status = retrieved.Status().map_err(|e| e.message().to_string())?;
    if status != KeyCredentialStatus::Success {
        return Err(status_error(status));
    }
    let credential = retrieved
        .Credential()
        .map_err(|e| e.message().to_string())?;
    let challenge = CryptographicBuffer::CreateFromByteArray(
        format!("localpass-hello-v1:{vault_id}").as_bytes(),
    )
    .map_err(|e| e.message().to_string())?;
    let signed = cancel.wait(&watch, || credential.RequestSignAsync(&challenge))?;
    let status = signed.Status().map_err(|e| e.message().to_string())?;
    if status != KeyCredentialStatus::Success {
        return Err(status_error(status));
    }
    let buffer = signed.Result().map_err(|e| e.message().to_string())?;
    let mut sig = windows::core::Array::<u8>::new();
    CryptographicBuffer::CopyToByteArray(&buffer, &mut sig).map_err(|e| e.message().to_string())?;
    let key = hkdf_sha256(&sig, b"localpass/hello", b"quick-unlock-v1");
    // The signature is deterministic, so it is as good as the key: wipe it before it is freed.
    zeroize::Zeroize::zeroize(&mut *sig);
    // The WinRT `buffer` still holds a copy of the signature until WinRT frees it; not wiped.
    Ok(key)
}

/// Lets another thread abandon a check that is waiting for the Windows Hello dialog (the client
/// that asked for it went away, or the unlock no longer applies). Cancelling asks Windows to
/// cancel the pending operation and closes the dialog if that leaves it open; the check then
/// fails with "cancelled".
#[derive(Default)]
pub struct CancelHandle {
    state: Mutex<CancelState>,
}

#[derive(Default)]
struct CancelState {
    cancelled: bool,
    /// The Windows operation currently being waited for.
    current: Option<Pending>,
}

/// A running Windows async operation, seen as `IAsyncInfo` so it can be cancelled, and the
/// watch that knows its dialog.
struct Pending(IAsyncInfo, Arc<Watch>);

// SAFETY: `windows-future` marks `IAsyncOperation<T>` Send and Sync because WinRT async
// operations are agile objects; this is the same object seen through another of its interfaces,
// and `Cancel` may be called from any thread. `Watch` is Send and Sync by itself.
unsafe impl Send for Pending {}

/// How many cancelled checks still have their dialog to close.
static CLOSING: AtomicUsize = AtomicUsize::new(0);

/// Waits (at most about 400 ms) until the dialogs of all cancelled checks were told to close.
pub fn wait_for_closing_dialogs() {
    while CLOSING.load(Ordering::SeqCst) > 0 {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Cancelling the Windows operation does not always take its dialog down. Measured: after
/// `IAsyncInfo::Cancel()` on a pending Hello check the dialog stayed on screen (even after the
/// whole app had been killed) until it was closed by hand. So, a moment after cancelling, the
/// dialog of that check is closed, if there is one. It is looked up only then, because the
/// cancel can come before the dialog is on screen; `watch` keeps the check known until then.
fn close_dialog_if_left_open(watch: Arc<Watch>) {
    CLOSING.fetch_add(1, Ordering::SeqCst);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        let dialog = dialogs_now().oldest(watch.check);
        let closed = dialog.is_some_and(crate::focus::close_security_dialog);
        tracing::info!(
            target: "lp_prompt",
            "Hello dialog still open 400 ms after Cancel(): {closed}{}",
            if closed { " (closed it)" } else { "" }
        );
        drop(watch);
        CLOSING.fetch_sub(1, Ordering::SeqCst);
    });
}

impl CancelHandle {
    /// Cancels the check now, or before it starts if it has not yet. Does not wait for the
    /// dialog to close (see [`wait_for_closing_dialogs`]).
    pub fn cancel(&self) {
        let mut state = self.state.lock().expect("hello cancel");
        state.cancelled = true;
        // Only a check that is still waiting for the user is really cancelled; this is also
        // called after a finished one, when there is nothing to do.
        if let Some(Pending(op, watch)) = state.current.take() {
            let result = op.Cancel();
            tracing::info!(
                target: "lp_prompt",
                "Windows Hello check cancelled by the caller; Cancel() -> {}",
                if result.is_ok() { "ok" } else { "failed" }
            );
            close_dialog_if_left_open(watch);
        }
    }

    /// Starts a Windows operation and waits for it, unless the check was cancelled.
    fn wait<T: RuntimeType + 'static>(
        &self,
        watch: &Arc<Watch>,
        start: impl FnOnce() -> windows::core::Result<IAsyncOperation<T>>,
    ) -> Result<T, String> {
        let op = {
            // Started under the lock: a cancel comes either before it, and no dialog opens, or
            // after it, and finds the operation to cancel.
            let mut state = self.state.lock().expect("hello cancel");
            if state.cancelled {
                return Err("cancelled".into());
            }
            let op = start().map_err(|e| e.message().to_string())?;
            let info = op.cast().map_err(|e| e.message().to_string())?;
            state.current = Some(Pending(info, watch.clone()));
            op
        };
        let result = op.join();
        let cancelled = {
            let mut state = self.state.lock().expect("hello cancel");
            state.current = None;
            state.cancelled
        };
        if cancelled {
            return Err("cancelled".into());
        }
        result.map_err(|e| e.message().to_string())
    }
}

/// Asks the user to confirm with Windows Hello (PIN, fingerprint or face) without unlocking or
/// deriving anything. Used before signing in with a passkey. Succeeds only if the user passed
/// the check. The first use creates a Hello-protected key just for this.
pub fn verify_user(cancel: &CancelHandle, why: &'static str) -> Result<(), String> {
    let name = HSTRING::from("LocalPass-verify");
    let watch = Watch::start(why);
    let opened = cancel.wait(&watch, || KeyCredentialManager::OpenAsync(&name))?;
    let retrieved = match opened.Status().map_err(|e| e.message().to_string())? {
        KeyCredentialStatus::NotFound => cancel.wait(&watch, || {
            KeyCredentialManager::RequestCreateAsync(
                &name,
                KeyCredentialCreationOption::ReplaceExisting,
            )
        })?,
        _ => opened,
    };
    let status = retrieved.Status().map_err(|e| e.message().to_string())?;
    if status != KeyCredentialStatus::Success {
        return Err(status_error(status));
    }
    let credential = retrieved
        .Credential()
        .map_err(|e| e.message().to_string())?;
    let challenge = CryptographicBuffer::CreateFromByteArray(b"localpass-verify-v1")
        .map_err(|e| e.message().to_string())?;
    let signed = cancel.wait(&watch, || credential.RequestSignAsync(&challenge))?;
    match signed.Status().map_err(|e| e.message().to_string())? {
        KeyCredentialStatus::Success => Ok(()),
        other => Err(status_error(other)),
    }
}

pub fn delete(vault_id: &str) {
    let _ = try_delete(vault_id);
}

/// [`delete`] with the outcome (a missing credential is an error too), for the log.
pub fn try_delete(vault_id: &str) -> Result<(), String> {
    KeyCredentialManager::DeleteAsync(&credential_name(vault_id))
        .and_then(|op| op.join())
        .map_err(|e| e.message().to_string())
}

#[cfg(test)]
mod tests {
    use super::Dialogs;

    /// The dialogs to raise for `check` after a look at the screen.
    fn look(dialogs: &mut Dialogs, visible: &[isize], check: u64) -> Vec<isize> {
        dialogs.observe(visible.to_vec());
        dialogs.take_appeared(check).expect("a running check")
    }

    #[test]
    fn a_dialog_is_raised_once_per_appearance() {
        let mut d = Dialogs::new();
        let check = d.start();
        assert!(look(&mut d, &[], check).is_empty());
        assert_eq!(look(&mut d, &[1], check), [1]);
        assert!(look(&mut d, &[1], check).is_empty(), "still the same one");
        assert!(look(&mut d, &[], check).is_empty());
        assert_eq!(look(&mut d, &[1], check), [1], "gone and back");
        assert_eq!(look(&mut d, &[2], check), [2], "a new window instead");
    }

    #[test]
    fn a_dialog_open_at_the_start_is_left_alone_until_it_comes_back() {
        let mut d = Dialogs::new();
        d.observe(vec![1]);
        let check = d.start();
        assert!(look(&mut d, &[1], check).is_empty());
        assert_eq!(d.oldest(check), None);
        assert_eq!(look(&mut d, &[2, 1], check), [2]);
        assert_eq!(d.oldest(check), Some(2));
        assert!(look(&mut d, &[2], check).is_empty());
        assert_eq!(look(&mut d, &[1, 2], check), [1]);
    }

    #[test]
    fn a_dialog_gone_before_it_was_raised_is_not_raised() {
        let mut d = Dialogs::new();
        let check = d.start();
        d.observe(vec![1]);
        assert!(look(&mut d, &[], check).is_empty());
    }

    #[test]
    fn a_new_dialog_belongs_to_the_latest_check_without_one() {
        let mut d = Dialogs::new();
        let (first, second) = (d.start(), d.start());
        d.observe(vec![1]);
        assert_eq!((d.oldest(first), d.oldest(second)), (None, Some(1)));
        d.observe(vec![2, 1]);
        assert_eq!((d.oldest(first), d.oldest(second)), (Some(2), Some(1)));
        // Both have one: the latest check gets it, and its older dialog is still the one to close.
        d.observe(vec![3, 2, 1]);
        assert_eq!(d.take_appeared(first), Some(vec![2]));
        assert_eq!(d.take_appeared(second), Some(vec![1, 3]));
        assert_eq!(d.oldest(second), Some(1));
        d.observe(vec![3, 2]);
        assert_eq!((d.oldest(first), d.oldest(second)), (Some(2), Some(3)));
    }

    #[test]
    fn a_dialog_that_comes_back_goes_to_the_check_that_lost_it() {
        let mut d = Dialogs::new();
        let first = d.start();
        d.observe(vec![1]);
        let second = d.start();
        d.observe(vec![2, 1]);
        d.observe(vec![2]);
        d.observe(vec![2, 1]);
        assert_eq!((d.oldest(first), d.oldest(second)), (Some(1), Some(2)));
    }

    #[test]
    fn an_ended_check_owns_nothing() {
        let mut d = Dialogs::new();
        let (first, second) = (d.start(), d.start());
        d.observe(vec![1]);
        d.end(second);
        assert_eq!((d.take_appeared(second), d.oldest(second)), (None, None));
        d.observe(vec![2, 1]);
        assert_eq!(d.oldest(first), Some(2), "1 was not handed over");
    }
}
