# Progress (updated 2026-12-21)
Goal: 0.4.1 = fix the five open GitHub issues (#2, #7, #6, #4, #5) on branch `0.4.1`; release only when the owner asks.
Plan: docs/plans/2026-12-18-0-4-1-open-issues.md (approved 2026-12-18; all five tasks implemented)
Done:
- All five issues committed as 9a810ef on `0.4.1` (owner approved) and pushed to draft PR #9. Local verify passed
  before the commit; PR #9 CI green on 9a810ef (all four jobs, including the Windows Rust job: fmt, clippy, tests).
  #2 Cancel/Esc/close ends a browser-triggered unlock; #7 change-password text + "Replace the vault…" shortcut;
  #6 `confirm_password` -> single-use `PasswordGrant` gates exports, join approval and quick-unlock enable;
  #4 `unlock_policy.rs`: password after a boot (Windows: plus logon LUID), after an OS lock (setting), after
  "Lock and require password", and in-memory mode; #5 hide stale devices locally ("older"/"newer").
- Reviewer passes on #6 (ship) and #4 (6 findings, all fixed). README "Security notes and limits" updated.
- Decision drafted: .agents/decisions/0002-quick-unlock-password-rules.md (committed; owner still to review it).
- The commit body says "Closes #2 … #7": GitHub closes the issues when PR #9 merges into main.
In progress: nothing half-done.
Next step: the owner's device checks below.
Waiting on: owner (device checks; review of decision 0002; release only on request).
Verify: scripts/verify && (cd app && bun run build && bun test)

Owner's device checks (this host has no Windows target and no Android NDK; Windows now compiles and passes clippy in CI,
Android code is still uncompiled):
- Windows: #2 Cancel/Esc/close with a browser waiting (window back to hidden/minimized).
  #6 export/approve/enable quick unlock ask for the password after a Hello unlock. #4 reboot, Fast Startup
  Shut down, sign-out/in -> password; Win+L with the setting on (vault locked too, via extension);
  "Lock and require password"; in-memory mode across an app restart.
- Android: `cargo clippy -p localpass --target aarch64-linux-android`; fingerprint still offered normally
  (boot id log line); reboot and screen-off -> password; passkey/autofill activities show the reason note; `e2e/android.ts`.
- Linux: Devices hide/unhide with a real re-joined device; Cancel on a Brave Origin-triggered unlock.
Then: set the plan status in docs/plans/README.md.
Flake seen once (Task 3 verify, passed every run since, including this commit's verify and CI): lp-engine
`snapshot_tests::source_devices_are_provenance_and_never_members` (assert_eq left 0 right 1); find which assert if it recurs.
Rules from the owner:
- Every fix goes on branch `0.4.1`. Tag/release ONLY when the owner asks. Releasing as 0.4.1 means deleting the
  pushed v0.4.1 tag (points at 1a715f8) and re-tagging: confirm with the owner first.
- Firefox is unmaintained (.agents/decisions/0001-firefox-unmaintained.md).
- Agents: Opus at medium effort, at most two at once; the main session briefs, checks and re-runs the checks.
Gotcha: local makepkg keeps a mirror in packaging/arch/localpass/ (git-ignored); delete it after switching branches.

## Memory secret wiping (2026-12-21)
Plan: docs/plans/2026-12-21-memory-secret-wiping.md (approved and done 2026-12-21, uncommitted).
Done:
- Task 1: decoded/written DataOps are wiped (`session.rs` `Unlocked::apply`; `lib.rs` `write_data_with_meta` -> `write_op`, all exit paths).
- Task 2: `zeroize` enabled on argon2 and chacha20poly1305; `derive_kek` uses a caller-owned zeroized Argon2 block buffer and a
  pre-reserved (fallible, 11x UAX #15) zeroized NFKC string; test `kek_known_answer` pins the KDF output.
- Task 3: Windows Hello signature wiped after HKDF (the WinRT IBuffer copy is not wiped); `ClientRecord.secret` is
  `Zeroizing<Vec<u8>>`, on-disk JSON unchanged (test `stored_record_format_is_unchanged`).
- Reviewer pass: ship; its one important finding (unbounded NFKC allocation) is fixed. `scripts/verify` and
  `cargo clippy -p localpass --all-targets -- -D warnings` pass on Windows.
Waiting on: owner to commit. Then a separate plan (new session): secret fields sealed in RAM with the session key, VK wrapped by
`CryptProtectMemory` on Windows. Open questions are in the plan: webview reload on lock, crash-dump exclusion (Linux
`PR_SET_DUMPABLE`, Windows `WerSetFlags`), fewer copies on broker/UI paths (incl. base64 strings of the client secret, IPC copies),
README limits note.
Not checked: Android build (no NDK target run); no heap scan was done.
