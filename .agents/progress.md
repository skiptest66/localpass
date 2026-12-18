# Progress (updated 2026-12-18)
Goal: 0.4.1 = fix the five open GitHub issues (#2, #7, #6, #4, #5) on branch `0.4.1`; release only when the owner asks.
Plan: docs/plans/2026-12-18-0-4-1-open-issues.md (approved 2026-12-18; all five tasks implemented)
Done this session:
- Closed the 0.4.1 release work until more fixes land (b594836). PR #9 CI green on b594836.
- All five issues implemented by agents and checked by the main session, UNCOMMITTED (40 files):
  #2 Cancel/Esc/close ends a browser-triggered unlock; #7 change-password text + "Replace the vault…" shortcut;
  #6 `confirm_password` -> single-use `PasswordGrant` gates exports, join approval and quick-unlock enable;
  #4 `unlock_policy.rs`: password after a boot (Windows: plus logon LUID), after an OS lock (setting), after
  "Lock and require password", and in-memory mode; #5 hide stale devices locally ("older"/"newer").
- Reviewer passes on #6 (ship) and #4 (6 findings, all fixed). README "Security notes and limits" updated.
- Decision drafted: .agents/decisions/0002-quick-unlock-password-rules.md (uncommitted, for review).
In progress: nothing half-done; the whole change waits for the owner's commit decision.
Next step: ask the owner to commit the tree on `0.4.1` (proposed message below) and push to draft PR #9; then check CI.
Waiting on: owner (commit/push; then Windows and Android device checks below; release only on request).
Verify: scripts/verify && (cd app && bun run build && bun test)

Proposed commit: "feat: master password for sensitive actions and after boot/OS lock; cancel browser unlock;
hide stale devices" (body: closes #2 #4 #5 #6 #7). Include crates/lp-engine/tests/provider_props.proptest-regressions
(the repo commits these; its seeds pass).
Owner's device checks (this host has no Windows target and no Android NDK; that code is uncompiled):
- Windows: build + clippy. #2 Cancel/Esc/close with a browser waiting (window back to hidden/minimized).
  #6 export/approve/enable quick unlock ask for the password after a Hello unlock. #4 reboot, Fast Startup
  Shut down, sign-out/in -> password; Win+L with the setting on (vault locked too, via extension);
  "Lock and require password"; in-memory mode across an app restart.
- Android: `cargo clippy -p localpass --target aarch64-linux-android`; fingerprint still offered normally
  (boot id log line); reboot and screen-off -> password; passkey/autofill activities show the reason note; `e2e/android.ts`.
- Linux: Devices hide/unhide with a real re-joined device; Cancel on a Brave Origin-triggered unlock.
Then: set the plan status in docs/plans/README.md, and close the GitHub issues when the owner agrees.
Flake seen once (Task 3 verify, passed 9 reruns since): lp-engine
`snapshot_tests::source_devices_are_provenance_and_never_members` (assert_eq left 0 right 1); find which assert if it recurs.
Rules from the owner:
- Every fix goes on branch `0.4.1`. Tag/release ONLY when the owner asks. Releasing as 0.4.1 means deleting the
  pushed v0.4.1 tag (points at 1a715f8) and re-tagging: confirm with the owner first.
- Firefox is unmaintained (.agents/decisions/0001-firefox-unmaintained.md).
- Agents: Opus at medium effort, at most two at once; the main session briefs, checks and re-runs the checks.
Gotcha: local makepkg keeps a mirror in packaging/arch/localpass/ (git-ignored); delete it after switching branches.
