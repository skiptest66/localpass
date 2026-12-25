# Progress (updated 2026-12-25)
Goal: keep secret fields sealed in RAM while unlocked (plus remaining memory items), on branch `0.4.1`; release only on request.
Plan: docs/plans/2026-12-21-sealed-secret-fields.md (approved 2026-12-21; read its "Changes" sections first)
Done:
- Tasks 0-7 committed as 88eeb2a (pushed, like a5381b4). Secret fields, notes, custom
  fields and their history are sealed in RAM; every reader goes through the `VaultState` accessors.
- 2026-12-24: independent review of Tasks 6-7: no critical or high; 1 medium and 4 low findings fixed. The fixes are
  committed as a67c5db. What was fixed and what was left as is: plan, "Changes (2026-12-24)".
- 2026-12-25: Task 8 (Windows `ProtectedKey32` for the sealer keys, one unwrap per batch) done, checked by the main
  session, committed on top of a67c5db. Details and differences: plan, "Changes (2026-12-25)".
- 2026-12-25: Task 9 (`Unlocked.vk` wrapped) and the fixes from the independent review of Tasks 8-9 (nothing critical or
  high) done, checked by the main session, committed on top of a0e8542. Session B is complete.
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
  session's `scripts/verify` of Task 12 (751 Rust tests, 6 ignored), so the Rust tests were not re-run. Not run: CI on the
  new commits, Android builds, the Windows and Android device checks. Linux: done, see "Results of the Linux session".
- Timing (`cargo test -p lp-engine --release --lib -- --ignored seal_timing --nocapture`): about 200 ms plain, 1.0 s
  sealed on a loaded machine; 170-178 and 920-946 ms on a quieter one. Compare builds only in alternating runs: low
  memory (WSL) once tripled the numbers.
- 2026-12-25: Task 14: README "Security notes and limits" has two new bullets (memory while unlocked, crash dumps), checked
  against the code by the main session, committed on top of ff3c024. The follow-up issue, created after the owner's OK:
  https://github.com/skiptest66/localpass/issues/10 (protect the in-RAM keys on Linux and Android).
- 2026-12-25: independent review of Tasks 10-14 and a0f1265: nothing critical, high or medium. README points fixed. Two
  of three low pairing findings fixed too (an attempt ends when its invite is cancelled or replaced, or sync stops): plan, "Changes (2026-12-25, Task 14 and the review of Tasks 10-14)".
In progress: nothing half-done. CI on PR #9 is green at 05086ff; the commits after it are docs only and not pushed.
Next step: **`docs/plans/2026-12-25-finish-and-release-0-4-1.md`** (approved 2026-12-25, in progress; Task 0 done), Task 1: three Windows fixes, Android on the emulator, release.
  Optional, owner to decide, not in that plan: the approval dialog closes when the invite expires under it (sealed plan, last section).
Running the checks: the cargo steps in one sequence, with the extension type-check and tests beside them; `seal_timing`
  alone afterwards. Never two cargo builds at once: memory is short on this machine (WSL).
Waiting on: nothing. The plan needs the owner twice (Windows Hello check, Publish).
Autostart: the first `e2e/app-recovery.ts` run on 2026-12-25 removed the installed app's Run key entry; the owner turned it on again.
  Fixed 2026-12-25 (committed on top of 272515d): an instance with `LOCALPASS_PROFILE` never touches autostart,
  so the e2e scripts are safe with autostart on. Checked by the main session: fmt, clippy, `cargo test -p localpass`
  (72), extension tests (523), both app e2e scripts.
Do not commit `audit/localpass-phase9-windows/` or its zip (transfer copy from 2026-11-19).
Verify: scripts/verify && cargo test -p lp-broker && (cd app && bun run build && bun test)

Still open from 0.4.1 (PR #9 draft, last pushed commit 272515d: Linux, Windows and web jobs green, the
advisory job failed on RUSTSEC-2026-0717 (tao 0.37.1), fixed by tao 0.37.3, pushed right after; issues #2 #4 #5 #6 #7 close
on merge):
- Owner device checks: Windows done (see "Results of the Windows session"). Left:
  fingerprint + reboot/screen-off password and `e2e/android.ts`, on the emulator only (owner, 2026-12-25: no real phone). Android clippy
  for aarch64 passes at 05086ff. The Linux ones are done (below). Then set plan statuses in docs/plans/README.md.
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
Found on Windows, to be fixed (Tasks 1 and 2 of the plan above):
- After a wrong Hello PIN the dialog comes back behind the window (owner saw it). `focus_hello_dialog` (`hello.rs`) raises only the
  first dialog it sees; that a new window opens after a wrong PIN is likely, not measured. Old code (same in 0.4.0).
- Backup password: under 8 characters "Save backup..." is only greyed out, with no hint (`Settings.tsx`, `BackupModal`). The change
  master password dialog has the same gap.
- A Hello dialog the unlock screen opened by itself after auto-lock stays open when nobody answers: a later lock opened a second one
  and it was still there after the app ended. The engine refuses its answer when the password is required.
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
- Fixes go on `0.4.1`. Tag/release ONLY on request; re-releasing 0.4.1 means deleting the pushed v0.4.1 tag
  (1a715f8): confirm first. Firefox is unmaintained (decision 0001).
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
