# Progress (updated 2026-12-25)
Goal: finish and release 0.4.1 from branch `0.4.1` (PR #9 merged; the release fix de29455 is not in `main` yet).
Plan: docs/plans/2026-12-25-finish-and-release-0-4-1.md (approved 2026-12-25; read its "Changes" section too)
Done: Tasks 0-4 (2026-12-25), merged with PR #9:
- Task 1 (a6a7162) and Task 4: the Windows Hello dialog comes back in front after a wrong PIN, and an unanswered quick
  unlock dialog is closed when it no longer applies. Checked with the owner and on the real app, see "Results of Tasks 1-4".
- Task 2 (9aa2fc8): the change-password and backup dialogs say what a new password needs.
- Task 3 (ad27eb8): Android checked on the emulator, with the new `extension/e2e/android-unlock-policy.ts`.
Task 5 is done (full check passed: `scripts/verify`, lp-broker 150, app 57; CI green). PR #9 is merged (fe5f6de, CI on `main` green).
In progress: Task 6. The old v0.4.1 tag (1a715f8) was deleted and a new one pushed (2c60631, still never published). Its Release run
  51804931389 built the installer, APK and RPM, but the Arch job, which had never run before, failed: no `unzip` in the image. Behind it,
  makepkg's debug option needed more than 11 GB of memory. Both are fixed in de29455 on `0.4.1`; the whole job then passed in the same
  container image (podman in the Fedora WSL). No draft release exists yet.
Next steps:
1. Owner's OK needed: merge de29455 into `main` through a new PR, delete the v0.4.1 tag at 2c60631 and cut it again
   (`bun scripts/release.ts 0.4.1`, `git push origin main v0.4.1`).
2. Task 7: check the draft release. The owner presses **Publish**. `smoke-installer.ps1` refuses to run on the owner's PC while LocalPass
   is installed there: do not work around it. Done instead on the files of run 51804931389: installer unpacked, all files there, the
   release exe starts in a throwaway profile; the APK installs and starts on the emulator. Do the same for the final files.
Local `main`: a stale Git record of a deleted Codex worktree holds it; switch with `git switch --ignore-other-worktrees main`.
Waiting on: the owner's OK for step 1.
Optional, owner to decide, not in the plan: the approval dialog closes when the invite expires under it (sealed plan, last section).
Verify: scripts/verify && cargo test -p lp-broker && (cd app && bun run build && bun test)

Results of Tasks 1-4 (2026-12-25, Windows 11, throwaway profile, removed afterwards with its Hello key):
- After a wrong PIN Windows opens a new dialog window (new handle, new CredentialUIBroker process). The owner entered a wrong PIN
  while turning Hello on; each new window was in front within about 0.15 s, without a click. Not tried at unlock, which uses the
  same watcher (`Watch` in `hello.rs`).
- An unanswered dialog is gone after a posted WTS_SESSION_LOCK, a master-password unlock, "Lock and require password" and
  quitting (window closed with close-to-tray off; the tray's Quit was not clicked, it ends in the same exit event). A second quick
  unlock replaces the first one's dialog. Windows' `Cancel()` alone never closed it (5 of 5): LocalPass closes it 400 ms later.
- Known, left alone: a browser that disconnects during its quick unlock does not cancel that dialog (`verify_user` does). On quit
  only the quick unlock's dialog is closed, not one of a passkey check or of turning Hello on.
- Task 2: screenshots of both dialogs with a 5-character password.
- Android, audit APK from 9aa2fc8 on `lp_api37`: `android.ts` 25 ok, `android-save.ts` 17, `android-setup.ts` 18,
  `android-unlock-policy.ts` 12, all 0 FAIL; Kotlin unit tests 62, 0 failures. `android.ts` and `android-save.ts` failed once each
  on the freshly started emulator (the app's web view never answered after the first install; Chrome's one-time "Chrome
  notifications" screen covered its menu) and passed in full on the rerun. The open harness issue "Empty provider cleanup"
  (`docs/handoff-phase9.md`) hid the first error.
- `e2e/app.ts`, `app-recovery.ts`, `app-pairing.ts`: 92 ok, 0 FAIL. Extension tests 523, app tests 57, `cargo test -p localpass` 78.
- Not tested in 0.4.1: a real phone (its fingerprint sensor, or an SELinux policy that hides the boot id); on Windows a real
  sleep, a sign-out without a reboot, and Fast Startup.

Earlier: secret fields sealed in RAM (docs/plans/2026-12-21-sealed-secret-fields.md, done; its "Changes" sections have the details):
- Tasks 0-7 committed as 88eeb2a (pushed, like a5381b4). Secret fields, notes, custom
  fields and their history are sealed in RAM; every reader goes through the `VaultState` accessors.
- 2026-12-24: independent review of Tasks 6-7: no critical or high; 1 medium and 4 low findings fixed. The fixes are
  committed as a67c5db. What was fixed and what was left as is: plan, "Changes (2026-12-24)".
- 2026-12-25: Task 8 (Windows `ProtectedKey32` for the sealer keys, one unwrap per batch) done, checked by the main
  session, committed on top of a67c5db. Details and differences: plan, "Changes (2026-12-25)".
- 2026-12-25: Task 9 (`Unlocked.vk` wrapped) and the fixes from the independent review of Tasks 8-9 (nothing critical or
  high) done, checked by the main session, committed on top of a0e8542.
- 2026-12-25: Task 10 (no plaintext in an open recovery preview or survivor review, KEK protected, `ItemView` wiped) done,
  checked by the main session, committed as e0c4d04. It keeps no copies instead of sealed ones: plan, "Changes (2026-12-25, Task 10)".
- 2026-12-25: Task 11 (copies on the broker, helper and UI paths wiped) done, checked by the main session, committed
  as cd7ae1f. Differences and what stays: plan, "Changes (2026-12-25, Task 11)".
- 2026-12-25: Task 12 (release builds keep memory out of crash dumps) done, checked by the main session, committed as
  7a0d293. Linux uses `coredump_filter`, not the prctl: plan, "Changes (2026-12-25, Task 12)".
- 2026-12-25: Task 13 (the web view reloads once on every lock) done, checked by the main session,
  committed on top of 7a0d293. Details: plan, "Changes (2026-12-25, Task 13)".
- Checks after the last code change (Task 13, by the main session): `app/` `bun run build` and `bun test` (57), extension
  type-check and tests (523), `e2e/app-recovery.ts` and `e2e/app-pairing.ts` pass. No Rust change since the main
  session's `scripts/verify` of Task 12 (751 Rust tests, 6 ignored), so the Rust tests were not re-run then.
- Timing (`cargo test -p lp-engine --release --lib -- --ignored seal_timing --nocapture`): about 200 ms plain, 1.0 s
  sealed on a loaded machine; 170-178 and 920-946 ms on a quieter one. Compare builds only in alternating runs: low
  memory (WSL) once tripled the numbers.
- 2026-12-25: Task 14: README "Security notes and limits" has two new bullets (memory while unlocked, crash dumps), checked
  against the code by the main session, committed on top of ff3c024. The follow-up issue, created after the owner's OK:
  https://github.com/skiptest66/localpass/issues/10 (protect the in-RAM keys on Linux and Android).
- 2026-12-25: independent review of Tasks 10-14 and a0f1265: nothing critical, high or medium. README points fixed. Two
  of three low pairing findings fixed too (an attempt ends when its invite is cancelled or replaced, or sync stops): plan, "Changes (2026-12-25, Task 14 and the review of Tasks 10-14)".
Running the checks: the cargo steps in one sequence, with the extension type-check and tests beside them; `seal_timing`
  alone afterwards. Never two cargo builds at once: memory is short on this machine (WSL).
Autostart: the first `e2e/app-recovery.ts` run on 2026-12-25 removed the installed app's Run key entry; the owner turned it on again.
  Fixed 2026-12-25 (committed on top of 272515d): an instance with `LOCALPASS_PROFILE` never touches autostart,
  so the e2e scripts are safe with autostart on. Checked by the main session: fmt, clippy, `cargo test -p localpass`
  (72), extension tests (523), both app e2e scripts.
Do not commit `audit/localpass-phase9-windows/` or its zip (transfer copy from 2026-11-19).
Results of the Windows session (2026-12-25, Windows 11, at 05086ff, debug build, throwaway profiles; the installed 0.4.0 and its
vault were not used, the Chrome and Edge keys were put back):
- #2: Cancel, Esc and the window's X end a waiting browser unlock (real app, headless Chrome); vault stays locked, a later unlock
  fills nothing.
- #6: approving a device: wrong password, cancel or lock adds none, the right one does. Owner: a wrong password at enrolment starts no
  Hello; cancelled exports wrote no file (JSON and backup), the right password did.
- #4: "Lock and require password", in-memory mode, "after OS lock" across app restarts, turning them off needs the password, a
  browser's Unlock gets the password form and no Hello. Real Win+L with the setting on: password only. Setting off, and sleep:
  checked by posting Windows' own messages (WTS_SESSION_LOCK, PBT_APMSUSPEND) to the test app, not with a real lock or sleep.
- `e2e/app.ts`, `app-pairing.ts`, `app-recovery.ts` pass.
- #4 reboot (real): Hello refused with the reason "boot", allowed again after the password. A sign-out without a reboot was not
  tested. Fast Startup cannot run on this PC (hibernation is off). The test vault and its Hello key were removed.
Gotcha for e2e: a paired browser's helper starts LocalPass by itself when it is not running, so close the test browser before
  stopping a test app, or a second copy shares the profile.
Results of the Linux session (2026-12-25, CachyOS, at dbffa9d; built in `target/linux-checks`, because the owner's running app
and Brave Origin use `target/debug/localpass`):
- Core dump of a small C program: heap marker found once with the default filter, 0 times with filter 0.
- `scripts/verify`, app build and tests pass (Rust 630, extension 518, app 48), after the test fixes below.
- Lock and auto-lock (1 min), window hidden and shown: one reload each, the unlock screen, window state kept.
- Browser e2e with Brave Origin: `run.ts` 85 ok, `passkeys.ts` 33 ok.
- Task 12: the release build, its WebKitNetworkProcess and WebKitWebProcess all show 00000000.
- Owner, release build: "Scan QR on screen" works; no screenshot file was left.
- Owner: Devices hide/unhide (release build); Cancel and Esc on a Brave Origin unlock (debug build, throwaway
  browser profile): cancelled, vault locked, window hidden again, a later unlock fills nothing.
- Test profiles, vaults and keyring entries were removed. `target/linux-checks` (8.6 GB) is kept for the next run.
Rules from the owner:
- Fixes go on `0.4.1`. Tag/release ONLY on request (for 0.4.1: given with the plan above). Firefox is unmaintained (decision 0001).
- Agents: Opus at medium effort, at most two at once; main session briefs, checks, re-runs verify. Run coding agents
  one at a time when they share the cargo workspace (parallel verifies see each other's half-done edits).
Fixed 2026-12-25 (56a3bb0): the `snapshot_tests` flake (6 of 80 runs, three tests found 0 conflicts instead of 1). A
  test race, not a product bug: background sync delivered the phone's edit before the laptop made its own. The tests now
  stop the phone's sync between the two edits (`edit_password_on_both`). With a forced 1 s delay the old tests failed 21 of
  24, the new ones 0 of 24; 150 normal runs passed, and `scripts/verify` passes.
Fixed 2026-12-25 (lp-sync `service.rs`): an old pairing attempt that ended closed whatever invite was open, also a newer one, so
  the new device was dropped (flaky `approving_a_join_needs_a_grant_for_that_request_in_that_session`: 23 of 1200 runs, 24 at a
  time; 0 of 1200 after the fix). Invites now have an id; an attempt closes and counts wrong codes only for its own. Same for an
  expired invite and the mDNS advertisement (that part has no test: mDNS is off in tests). `scripts/verify` passes.
Fixed 2026-12-25 (test races in `crates/lp-engine/tests/scenario.rs`): `phone_home_work_story` failed 30 of 2604 runs (24 at a
  time) because `stop_sync()` does not wait for a running session, and once because sync ran between the "concurrent" edits.
  It and `format_2_devices_pair_edit_and_converge` now use `Engine::stop_sync_and_wait_for_tests` (behind `test-utils`): 0 of 3785
  and 0 of 2600 runs failed, `scripts/verify` passes. In tests, use it whenever a device must really be offline.
On the CachyOS laptop always build with `CARGO_TARGET_DIR=$PWD/target/linux-checks`: the owner's real app autostarts from
  `target/debug/localpass`. Run the app there only with a test profile and its own `XDG_DATA_HOME`.
Gotcha: copies of this repo that share a CARGO_TARGET_DIR also share test binaries: touch the sources before each build.
Flake seen once (2026-12-25): one extension test of 523, name not recorded, while cargo was compiling beside it; six more
  runs passed (three of them at the same time). Keep the whole output of `bun run test`, so the next one has a name.
Gotcha: local makepkg keeps a mirror in packaging/arch/localpass/ (git-ignored); delete it after switching branches.
