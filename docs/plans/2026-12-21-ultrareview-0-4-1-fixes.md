Status: done 2026-12-25 (approved 2026-12-21; Tasks 1-3 committed 0eacf21, device checks 2026-12-25). Not tested for the unlock policy: a sign-out without a reboot, Fast Startup, a real phone.

# 0.4.1: fix the ultrareview findings on the unlock policy

Approved by the owner on 2026-12-21 ("tôi cấp quyền cho phép bạn preview và xử lý các báo cáo trên"). Branch `0.4.1`.
Source: ultrareview of `0.4.1` → `main` (2026-12-21). The memory-dump audit is deferred to a later review.

## Tasks

1. [sonnet] In-memory latches for the unlock policy (findings A and C, plus the no-op write).
   Files: `crates/lp-engine/src/unlock_policy.rs`, `crates/lp-engine/src/lib.rs` (`Inner` fields), `README.md` (one sentence).
   - `memory_only` latched in memory: once read as on (or turned on) in this run it stays on until `set_unlock_policy` turns it off with a grant; `unlock_policy()` and `password_reason()` use stored OR latched.
   - `os_lock_pending` / `manual_pending` also kept in memory, set before the store write, cleared by `record_password_unlock` (same `os_locks` rule); `password_reason()` uses stored OR in-memory. A failed write or a disk edit during the run no longer lets quick unlock through.
   - `update_unlock_state` skips `meta_set` when the state did not change.
   - Module doc and README say what is true: in-run state does not depend on the disk; an edit of the data folder while LocalPass is not running is not covered.
   Done when: tests show (a) a disk rewrite of `unlock.policy` during the run does not clear memory_only / OS-lock / manual, (b) a failed write still requires the password, (c) no write when nothing changed.
   Verify: `cargo test -p lp-engine unlock_policy` then `scripts/verify`.

2. [sonnet] Carry `unlock.policy` into the staged generation before it becomes Prepared/active (finding B).
   Files: `crates/lp-engine/src/recovery.rs`, `crates/lp-engine/src/survivor.rs` (and the existing recovery/survivor tests).
   Done when: a test that stops after activation / after Prepared (existing crash points) and reopens the engine finds the policy (settings and pending flags) in the new generation.
   Verify: `cargo test -p lp-engine recovery survivor` then `scripts/verify`.

3. [sonnet] One engine helper for "quick unlock allowed now + reason"; Firefox text.
   Files: `crates/lp-engine/src/unlock_policy.rs`, `crates/lp-engine/src/provider.rs`, `app/src-tauri/src/commands.rs`, `app/src/screens/BrowserExtension.tsx`.
   - `Engine::quick_unlock_state() -> (bool, Option<PasswordReason>)` (reason only when set up), used by `quick_unlock_allowed_now`, provider `Status` and `quick_unlock_info`; one store read.
   - The Firefox fallback line no longer points at a release `.xpi`: say Firefox is no longer maintained and v0.4.0's add-on was the last.
   Done when: the three call sites use the helper; text changed.
   Verify: `scripts/verify` and `cd app && bun run build`.

Skipped: `lp export` running Argon2 twice (CLI-only cost; needs a new engine API).

Stop after: Task 3. Out of scope: the memory-dump findings (Argon2 memory not wiped, broker/FieldValue copies, PR_SET_DUMPABLE), commits and pushes (only when the owner asks).
