# Progress (updated 2026-12-24)
Goal: keep secret fields sealed in RAM while unlocked (plus remaining memory items), on branch `0.4.1`; release only on request.
Plan: docs/plans/2026-12-21-sealed-secret-fields.md (approved 2026-12-21; read both "Changes" sections first)
Done:
- Tasks 0-7 committed as 88eeb2a (local, not pushed; a5381b4 is not pushed either). Secret fields, notes, custom
  fields and their history are sealed in RAM; every reader goes through the `VaultState` accessors.
- 2026-12-24: independent review of Tasks 6-7: no critical or high; 1 medium and 4 low findings fixed. The fixes are
  committed separately from 88eeb2a, on top of it (not pushed). What was fixed and what was left as is: plan, "Changes (2026-12-24)".
- Checks after the last code change: `scripts/verify` and `cargo test -p lp-broker` pass (re-run by the main session).
  `app/`: `bun run build` and `bun test` (55) pass. Not run: browser e2e, Android, device checks.
- Timing (`cargo test -p lp-engine --release --lib -- --ignored seal_timing --nocapture`): 155-177 ms plain,
  774-866 ms sealed (agent run, 4 rounds alternated with 88eeb2a: no slowdown). Baseline for Task 8.
In progress: nothing half-done.
Next step: Task 8 (Windows `ProtectedKey32` for the sealer
  keys): read the plan's Task 8 and its "Notes for Task 8", brief one Opus agent, check the diff, re-run verify and
  seal_timing. Then Task 9 (wrap VK), a fresh review of 8-9, and Session C (Tasks 10-14).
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
