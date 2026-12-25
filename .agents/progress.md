# Progress (updated 2026-12-25)
Goal: keep secret fields sealed in RAM while unlocked (plus remaining memory items), on branch `0.4.1`; release only on request.
Plan: docs/plans/2026-12-21-sealed-secret-fields.md (approved 2026-12-21; read its "Changes" sections first)
Done:
- Tasks 0-7 committed as 88eeb2a (local, not pushed; a5381b4 is not pushed either). Secret fields, notes, custom
  fields and their history are sealed in RAM; every reader goes through the `VaultState` accessors.
- 2026-12-24: independent review of Tasks 6-7: no critical or high; 1 medium and 4 low findings fixed. The fixes are
  committed as a67c5db (not pushed). What was fixed and what was left as is: plan, "Changes (2026-12-24)".
- 2026-12-25: Task 8 (Windows `ProtectedKey32` for the sealer keys, one unwrap per batch) done, checked by the main
  session, committed on top of a67c5db (not pushed). Details and differences: plan, "Changes (2026-12-25)".
- 2026-12-25: Task 9 (`Unlocked.vk` wrapped) and the fixes from the independent review of Tasks 8-9 (nothing critical or
  high) done, checked by the main session, committed on top of a0e8542 (not pushed). Session B is complete.
- 2026-12-25: Task 10 (no plaintext in an open recovery preview or survivor review, KEK protected, `ItemView` wiped) done,
  checked by the main session, committed as e0c4d04 (not pushed). It keeps no copies instead of sealed ones: plan, "Changes (2026-12-25, Task 10)".
- 2026-12-25: Task 11 (copies on the broker, helper and UI paths wiped) done, checked by the main session, committed
  as cd7ae1f (not pushed). Differences and what stays: plan, "Changes (2026-12-25, Task 11)".
- 2026-12-25: Task 12 (release builds keep memory out of crash dumps) done, checked by the main session, committed
  on top of cd7ae1f (not pushed). Linux uses `coredump_filter`, not the prctl: plan, last "Changes" section.
- Checks after the last code change: all steps of `scripts/verify` pass (run by the main session, 2026-12-25): 751
  Rust tests (6 ignored) and 523 extension tests. The Linux branch and test of Task 12 were not compiled for Linux.
  `app/`: `bun run build` and `bun test` (55) passed on 2026-12-24, not re-run (no frontend change). Not run: browser e2e
  (`e2e/run.ts` is worth running, the helper's relay changed; it temporarily changes the real Chrome registry entry and
  restores it), release, Android and Linux builds, CI, device checks.
- Timing (`cargo test -p lp-engine --release --lib -- --ignored seal_timing --nocapture`): about 200 ms plain, 1.0 s
  sealed on a loaded machine; 170-178 and 920-946 ms on a quieter one. Compare builds only in alternating runs: low
  memory (WSL) once tripled the numbers.
In progress: nothing half-done.
Next step: Task 13 (reload the web view on lock, `app/src/App.tsx`): read the
  plan's Task 13, brief one Opus agent (medium effort), check the diff, re-run the checks. Then Task 14 and a
  fresh, read-only review of Tasks 10-14. For Task 14 see also "For Task 14" in the plan's changes.
Running the checks: the cargo steps in one sequence, with the extension type-check and tests beside them; `seal_timing`
  alone afterwards. Never two cargo builds at once: memory is short on this machine (WSL).
Waiting on: owner device checks for 0.4.1 (below).
Do not commit `audit/localpass-phase9-windows/` or its zip (transfer copy from 2026-11-19).
Verify: scripts/verify && cargo test -p lp-broker && (cd app && bun run build && bun test)

Still open from 0.4.1 (PR #9 draft, CI green on 0eacf21, the last pushed commit; issues #2 #4 #5 #6 #7 close on merge):
- Owner device checks: Windows #2 Cancel with a browser waiting, #6 password after Hello for export/approve/quick
  unlock, #4 reboot / Fast Startup / sign-out / Win+L setting / "Lock and require password" / in-memory mode;
  Android clippy for aarch64, fingerprint + reboot/screen-off password, `e2e/android.ts`; Linux Devices hide/unhide,
  Cancel on a Brave Origin unlock, and with a release build `cat /proc/$(pidof localpass)/coredump_filter` shows
  00000000 and "Scan QR on screen" still works (Task 12). Then set plan statuses in docs/plans/README.md.
- Owner to review decisions 0002 (quick-unlock password rules) and 0003 (notes sealed, out of search; draft).
Rules from the owner:
- Fixes go on `0.4.1`. Tag/release ONLY on request; re-releasing 0.4.1 means deleting the pushed v0.4.1 tag
  (1a715f8): confirm first. Firefox is unmaintained (decision 0001).
- Agents: Opus at medium effort, at most two at once; main session briefs, checks, re-runs verify. Run coding agents
  one at a time when they share the cargo workspace (parallel verifies see each other's half-done edits).
Flake seen once: lp-engine `snapshot_tests::source_devices_are_provenance_and_never_members` (left 0 right 1).
Flake seen once (2026-12-25): one extension test of 523, name not recorded, while cargo was compiling beside it; six more
  runs passed (three of them at the same time). Keep the whole output of `bun run test`, so the next one has a name.
Gotcha: local makepkg keeps a mirror in packaging/arch/localpass/ (git-ignored); delete it after switching branches.
