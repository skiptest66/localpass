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
In progress: nothing half-done. Not pushed: 56a3bb0, a0f1265 and the commit with this note (push only when the owner asks; then
  look at CI on PR #9).
Next step: Task 14, in a fresh chat (the owner says "start Task 14"). It changes only `README.md`, "Security notes and limits":
1. Read the plan's "Task 14" and the four "For Task 14" notes: `rg -n "Task 14" docs/plans/2026-12-21-sealed-secret-fields.md`.
   Read the README section first: correct what it already says, do not repeat it. Keep it short and for users.
2. Differs from the task text: Linux release builds do not disable core dumps, they keep the memory out of them
   (`coredump_filter` 0; measured 2026-12-25: registers and the kernel's vdso pages stay).
3. An agent writes the text (owner's agent rule below; the plan's "[haiku]" is older); the main session checks each claim against
   the code.
4. Show the owner the text of the GitHub issue "Protect the in-RAM sealing key and vault key on Linux and Android" and create it
   with `gh issue create` only after their OK. Link it here.
5. Then a fresh, read-only review of Tasks 10-14 (commits e0c4d04^..HEAD), a0f1265 (pairing fix in lp-sync, outside the plan) included.
Running the checks: the cargo steps in one sequence, with the extension type-check and tests beside them; `seal_timing`
  alone afterwards. Never two cargo builds at once: memory is short on this machine (WSL).
Waiting on: owner device checks for 0.4.1 (below). Owner: turn "start at login" on again in the installed LocalPass.
  The first `e2e/app-recovery.ts` run on 2026-12-25 (14:30) removed its autostart entry from the Run key.
  Fixed 2026-12-25 (committed on top of 272515d): an instance with `LOCALPASS_PROFILE` never touches autostart,
  so the e2e scripts are safe with autostart on. Checked by the main session: fmt, clippy, `cargo test -p localpass`
  (72), extension tests (523), both app e2e scripts.
Do not commit `audit/localpass-phase9-windows/` or its zip (transfer copy from 2026-11-19).
Verify: scripts/verify && cargo test -p lp-broker && (cd app && bun run build && bun test)

Still open from 0.4.1 (PR #9 draft, last pushed commit 272515d: Linux, Windows and web jobs green, the
advisory job failed on RUSTSEC-2026-0717 (tao 0.37.1), fixed by tao 0.37.3, pushed right after; issues #2 #4 #5 #6 #7 close
on merge):
- Owner device checks: Windows #2 Cancel with a browser waiting, #6 password after Hello for export/approve/quick
  unlock, #4 reboot / Fast Startup / sign-out / Win+L setting / "Lock and require password" / in-memory mode;
  Android clippy for aarch64, fingerprint + reboot/screen-off password, `e2e/android.ts`. The Linux ones are done (below). Then set plan statuses in docs/plans/README.md.
- Owner to review decisions 0002 (quick-unlock password rules) and 0003 (notes sealed, out of search; draft).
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
