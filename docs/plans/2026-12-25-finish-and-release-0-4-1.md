Status: approved 2026-12-25 (the owner set it as the session goal), in progress. State: `.agents/progress.md`.

# Finish and release 0.4.1

## Context

Everything planned for 0.4.1 is on branch `0.4.1` (draft PR #9). Linux and Windows device checks are done
(`.agents/progress.md`, "Results of the Windows session"). Left: three small Windows problems, an Android check, the release.

Owner decisions (2026-12-25): no test on a real phone, the emulator is enough. Decision 0003 is accepted.

Rules: the ones in `CLAUDE.md` and `.agents/progress.md`. Code is written by agents (Opus, medium effort, one at a time in the
cargo workspace); the main session briefs, reads the diff and runs the checks itself. Never two cargo builds at once.

The owner is needed twice: Task 4 (about 2 minutes, Windows Hello) and Task 7 (press Publish).

## Task 0: start

- Files: this file's status line, a row in `docs/plans/README.md`, `.agents/progress.md`.
- Commit them together with the 0003 change that is already in the working tree.
- Shows it worked: `git status --short` lists only `audit/localpass-phase9-windows*`.

## Task 1: Windows Hello dialogs (two problems, one change)

**Seen.** (a) After a wrong PIN the dialog comes back behind the window (owner, 2026-12-25). `focus_hello_dialog` raises the
first dialog it sees and its thread then ends. Whether Windows opens a new window or shows the old one again was not measured.
(b) The dialog that the unlock screen opens after auto-lock stays open when nobody answers. A later lock opened a second one
(`prompts.log`: "Windows Security windows already open: 1"). `derive_key` waits with a plain `join()`, so nothing can cancel it.

**Change.** Files: `app/src-tauri/src/hello.rs`, `commands.rs`, `lib.rs`.
- The watcher lives as long as the check it belongs to, not until the first dialog or 5 s. It raises a dialog each time one
  *becomes visible* (a new window, or the same one shown again), once per appearance. It must not pull the focus back when the
  user goes to another program while the dialog stays open.
- The `WATCHING` flag makes a second check go without a watcher. With a longer-lived watcher that would matter: each check gets
  its own. Dialogs already open when a check starts still belong to somebody else and are left alone.
- `derive_key` takes a `CancelHandle` and waits through it, as `verify_user` does. Its `Cancel()` also closes a dialog that stays.
- One slot for the running quick unlock. It is cancelled when another quick unlock starts, the vault is unlocked with the master
  password, the password becomes required (session lock, sleep, "Lock and require password"), or the app quits. A cancelled check
  answers `"cancelled"`, which the unlock screen already treats as quiet.
- Enrolment (`quick_unlock_enable`) gets the watcher but does not use the slot.

**Shows it worked.**
- Unit test for "which dialogs to raise" as a pure function over successive lists of visible dialogs: new, gone and back, same,
  already open at the start.
- `cargo test -p localpass`, `cargo clippy --workspace --all-targets -- -D warnings`, and
  `cargo clippy -p localpass --target aarch64-linux-android -- -D warnings` (env below; it passed on 2026-12-25 at `05086ff`).
- `extension/e2e/app.ts` and `app-recovery.ts` pass, one after the other.
- The real dialog: Task 4.

## Task 2: say what a new password needs

- File: `app/src/screens/Settings.tsx`, `BackupModal` and `ChangePasswordModal`.
- "Backup password" and "New master password" get the hint "At least 8 characters." (`PasswordInput` has a `hint`). The change
  dialog also shows the onboarding line "Choose a stronger master password to continue." while the score is under 2
  (`Onboarding.tsx:174`). The limits themselves do not change.
- Shows it worked: `cd app && bun run build && bun test`; a screenshot of both dialogs from the debug app with a 5-character password.

## Task 3: Android on the emulator (replaces the phone test)

- Files: `extension/e2e/android.ts:128`, `extension/e2e/android-save.ts:88`, one new script `extension/e2e/android-unlock-policy.ts`.
- **Known before starting:** both scripts call `quick_unlock_enable` without `password`. Since #6 the command needs it, so they
  fail until they pass `{ password: MASTER_PASSWORD }`.
- Build the audit APK (never the production id) with Task 1 and 2 in it: `docs/handoff-phase9.md`, "Audit Android setup" and
  "9.5c-1 audit APK and emulator suites". Env: `JAVA_HOME` = `C:\Program Files\Android\Android Studio\jbr`, `ANDROID_HOME` =
  `%LOCALAPPDATA%\Android\Sdk`, `NDK_HOME` = `%ANDROID_HOME%\ndk\27.3.13750724`, `ORG_GRADLE_PROJECT_localpass.audit=true`.
  Developer Mode is on, so `bun run tauri android build --debug --target x86_64 --apk` works.
- Emulator `lp_api37`, `-no-snapshot-save`; enter its PIN 1234 once after a cold boot. Env for the scripts:
  `LOCALPASS_PROFILE=audit`, `LP_ADB_SERIAL=emulator-5554`, `LP_ANDROID_PACKAGE=app.localpass.audit`.
- The new script checks issue #4 on Android, reading `app_info.quickUnlock`:
  1. fingerprint on, "after screen lock" off: screen off and on, fingerprint is still allowed;
  2. setting on: screen off and on, reason `osLock`; a passkey request from Chrome shows the password form with "the screen was
     locked" (`Unlocker.kt`, never run so far) and no fingerprint prompt;
  3. master password, lock: fingerprint allowed again;
  4. `adb reboot`: reason `boot`, then as in 3.
- Shows it worked: `android.ts`, `android-save.ts`, `android-setup.ts` and the new script end with 0 FAIL, and
  `./gradlew.bat :app:testX86_64DebugUnitTest -x rustBuildX86_64Debug` has 0 failures. Known flakes are in `docs/handoff-phase9.md`
  ("Open emulator harness issues"): rerun those once, and report it.
- Not covered by this: a real phone's fingerprint sensor, and phones whose SELinux policy hides the boot id.

## Task 4: owner check of Windows Hello (stop here and ask)

Start the debug app with `LOCALPASS_PROFILE=w041check` (new throwaway vault) and record the dialogs. Record until the owner says
done: on 2026-12-25 a recorder that stopped after 45 minutes missed the steps. The owner:
1. turns on "Unlock with Windows Hello";
2. locks, enters a wrong PIN once: the dialog must come back in front without a click in the taskbar; then the right PIN.

Then, without the owner: lock with the window visible, leave the dialog alone, post `WTS_SESSION_LOCK` to the app's
`LocalPassSessionWatch` window: no `Credential Dialog Xaml Host` window may be left. The same for a password unlock and for Quit.
Afterwards remove the Hello key (`quick_unlock_disable`) and the profile folder.

## Task 5: full check, docs, push

- Files: `.agents/progress.md`, the status lines and rows of the three open 0.4.1 plans (open issues, ultrareview fixes, sealed
  fields), "Current work" in `CLAUDE.md`, the title and text of PR #9 (it still says only "stop building the Firefox add-on").
- `scripts/verify && cargo test -p lp-broker && (cd app && bun run build && bun test)`, then commit and push `0.4.1`.
- Shows it worked: all four CI jobs of PR #9 are green on the pushed commit, and its text has "Closes" for #2, #4, #5, #6, #7.

## Task 6: merge and tag

1. `gh pr ready 9`, `gh pr merge 9 --merge` (as PR #8), `git switch main && git pull`. CI on `main` is green.
2. `scripts/release.ts` refuses untracked files: add `/audit/localpass-phase9-windows/` and its `.zip` to `.git/info/exclude`.
   Do not delete or commit them.
3. **Delete the old tag** (`1a715f8`, 2026-12-18, never published; its build failed only at signing the Firefox add-on, which is
   gone since `760db42`): `git tag -d v0.4.1`, `git push origin :refs/tags/v0.4.1`. Needs the owner's OK in that session.
4. `bun scripts/release.ts 0.4.1`. Read `CHANGELOG.md`: one 0.4.1 section with the work since 0.4.0. Then `git push origin main v0.4.1`.
- Shows it worked: the Release workflow is green and there is a draft "LocalPass 0.4.1".

## Task 7: check the draft; the owner publishes

- The draft has the installer, the extension zip, the RPM, the Arch package, the APK and `SHA256SUMS.txt`, and no `.xpi`.
- Every file matches `SHA256SUMS.txt` and passes `gh attestation verify <file> --repo skiptest66/localpass`.
- `powershell -File app/scripts/smoke-installer.ps1 -Installer <setup.exe>` passes. The APK installs and starts on the emulator.
- Record the result in `.agents/progress.md`. The owner reads the notes and presses **Publish**.

## Out of scope

- A real phone; a real sleep, a sign-out without a reboot and Fast Startup on Windows (this PC has hibernation off).
- Issue #10 (in-RAM keys on Linux and Android), Firefox, closing the approval dialog when an invite expires, the open items of
  Phases 5, 8 and 9.
- Upgrading the owner's installed 0.4.0. That is the owner's step after publishing.

## Open questions

None.

## Changes (2026-12-25)

Tasks 1-4 are done (a6a7162, 9aa2fc8, ad27eb8). What differed from the plan:

- Task 1, measured: after a wrong PIN Windows opens a new dialog window each time (new handle, new CredentialUIBroker process).
- Task 1: the running quick unlock is cancelled on every session lock and sleep, whatever the "after OS lock" setting says:
  nobody is there to answer the dialog.
- Task 1: the checks do not each keep their own list of dialogs. One shared tracker (`Dialogs` in `hello.rs`) gives a new
  dialog to the check started last of those without one, or, when all have one, to the check started last. So cancelling one
  check does not close the dialog of another. Each check still has its own watcher thread.
- Task 3: `android.ts` and `android-save.ts` failed once each on the freshly started emulator (the app's web view never answered
  after the first install; Chrome's one-time "Chrome notifications" screen covered its menu). Both passed in full on the rerun.
- Task 4: the owner entered the wrong PIN while turning Windows Hello on, not at an unlock. Both use the same watcher.
- Task 4: Quit was checked by closing the window with close-to-tray off. The tray's Quit was not clicked; it ends in the same
  exit event.
- Task 6: the owner approved deleting the old v0.4.1 tag in the session goal of 2026-12-25.
