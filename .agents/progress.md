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
- Checks after the last code change: all steps of `scripts/verify` (740 Rust and 523 extension tests),
  `cargo test -p lp-broker` (144) and `cargo clippy -p lp-core --target aarch64-linux-android -- -D warnings` pass (run by
  the main session). `app/`: `bun run build` and `bun test` (55) passed on 2026-12-24, not re-run (no change there).
  Not run: browser e2e, Android and Linux builds, CI, device checks.
- Timing (`cargo test -p lp-engine --release --lib -- --ignored seal_timing --nocapture`): about 200 ms plain, 1.0 s
  sealed on a loaded machine; 170-178 and 920-946 ms on a quieter one. Compare builds only in alternating runs: low
  memory (WSL) once tripled the numbers.
In progress: nothing half-done.
Next step: Session C, Task 10 (plaintext outside `VaultState`): read the plan's
  Task 10 and "For Task 10" in its last "Changes" section, brief one Opus agent, check the diff, re-run the checks.
Waiting on: owner device checks for 0.4.1 (below).
Do not commit `audit/localpass-phase9-windows/` or its zip (transfer copy from 2026-11-19).
Verify: scripts/verify && cargo test -p lp-broker && (cd app && bun run build && bun test)

Still open from 0.4.1 (PR #9 draft, CI green on 0eacf21, the last pushed commit; issues #2 #4 #5 #6 #7 close on merge):
- Owner device checks: Windows #2 Cancel with a browser waiting, #6 password after Hello for export/approve/quick
  unlock, #4 reboot / Fast Startup / sign-out / Win+L setting / "Lock and require password" / in-memory mode;
  Android clippy for aarch64, fingerprint + reboot/screen-off password, `e2e/android.ts`; Linux Devices hide/unhide,
  Cancel on a Brave Origin unlock. Then set plan statuses in docs/plans/README.md.
- Owner to review decisions 0002 (quick-unlock password rules) and 0003 (notes sealed, out of search; draft).
Rules from the owner:
- Fixes go on `0.4.1`. Tag/release ONLY on request; re-releasing 0.4.1 means deleting the pushed v0.4.1 tag
  (1a715f8): confirm first. Firefox is unmaintained (decision 0001).
- Agents: Opus at medium effort, at most two at once; main session briefs, checks, re-runs verify. Run coding agents
  one at a time when they share the cargo workspace (parallel verifies see each other's half-done edits).
Flake seen once: lp-engine `snapshot_tests::source_devices_are_provenance_and_never_members` (left 0 right 1).
Gotcha: local makepkg keeps a mirror in packaging/arch/localpass/ (git-ignored); delete it after switching branches.
