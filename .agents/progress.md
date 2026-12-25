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
  session's `scripts/verify` of Task 12 (751 Rust tests, 6 ignored), so the Rust tests were not re-run. The Linux
  branch and test of Task 12 were not compiled for Linux. Not run: browser e2e
  (`e2e/run.ts` is worth running, the helper's relay changed; it temporarily changes the real Chrome registry entry and
  restores it), release, Android and Linux builds, CI, device checks.
- Timing (`cargo test -p lp-engine --release --lib -- --ignored seal_timing --nocapture`): about 200 ms plain, 1.0 s
  sealed on a loaded machine; 170-178 and 920-946 ms on a quieter one. Compare builds only in alternating runs: low
  memory (WSL) once tripled the numbers.
In progress: nothing half-done. Tasks 0-13 were pushed to `0.4.1` on 2026-12-25 (look at CI on PR #9).
Next step: the Linux session below (the owner says "run the Linux checks"; write its results here, commit only when asked), then Task 14 and a fresh, read-only review of Tasks 10-14. For Task 14 see also "For Task 14" in the plan's changes.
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
  Android clippy for aarch64, fingerprint + reboot/screen-off password, `e2e/android.ts`; Linux Devices hide/unhide,
  Cancel on a Brave Origin unlock, and with a release build `cat /proc/$(pidof localpass)/coredump_filter` shows
  00000000 and "Scan QR on screen" still works (Task 12). Then set plan statuses in docs/plans/README.md.
- Owner to review decisions 0002 (quick-unlock password rules) and 0003 (notes sealed, out of search; draft).
Linux session on the owner's CachyOS laptop (after the push), in this order:
1. `git switch 0.4.1 && git pull`
2. `scripts/verify`, then `cd app && bun install && bun run build && bun test`
3. Core dump comparison: a small C program with a marker string on its heap that aborts, once with the default filter
   and once after writing 0 to `/proc/self/coredump_filter`; count the marker with grep in `coredumpctl dump`.
4. A release build, started with the owner's OK: `cat /proc/$(pidof localpass)/coredump_filter` shows 00000000, for the
   app and for its WebKitWebProcess children.
5. "Scan QR on screen" (the owner clicks the picker).
6. Lock and auto-lock return to the unlock screen with one reload, and a hidden window stays hidden.
7. `cd extension && bun install`, then `cargo build -p lp-broker --examples && bun run build --e2e && bun run e2e/run.ts`
   and `bun run e2e/passkeys.ts` (on Linux they use a throwaway home and profile).
8. Owner: Devices hide/unhide, and Cancel on a Brave Origin unlock.
Rules from the owner:
- Fixes go on `0.4.1`. Tag/release ONLY on request; re-releasing 0.4.1 means deleting the pushed v0.4.1 tag
  (1a715f8): confirm first. Firefox is unmaintained (decision 0001).
- Agents: Opus at medium effort, at most two at once; main session briefs, checks, re-runs verify. Run coding agents
  one at a time when they share the cargo workspace (parallel verifies see each other's half-done edits).
Flake seen once: lp-engine `snapshot_tests::source_devices_are_provenance_and_never_members` (left 0 right 1).
Flake seen once (2026-12-25): one extension test of 523, name not recorded, while cargo was compiling beside it; six more
  runs passed (three of them at the same time). Keep the whole output of `bun run test`, so the next one has a name.
Gotcha: local makepkg keeps a mirror in packaging/arch/localpass/ (git-ignored); delete it after switching branches.
