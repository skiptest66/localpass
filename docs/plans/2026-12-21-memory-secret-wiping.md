Status: approved 2026-12-21, done 2026-12-21 (Tasks 1-3; committed a5381b4). Open questions 1-5 moved into docs/plans/2026-12-21-sealed-secret-fields.md.

# Plan: reduce plaintext secrets left in memory (dump exposure)

## Context
Owner asked whether a memory dump of the unlocked app leaks data. By design the whole vault is decrypted into RAM while
unlocked (one vault key, every op decrypted at unlock); the README already scopes out same-user malware. An independent
Opus review (2026-12-21) found copies that are never wiped and survive `lock()`, plus crypto crates built without their
`zeroize` features. Main session checked M1, M2, M5, M6, M9 against the code: confirmed. Goal: after lock, a dump should
hold no vault plaintext and nothing that yields the KEK/VK; while unlocked, fewer stray copies.

Execution: each task goes to the `implementer` agent (one task per agent, at most two at once on disjoint files); the main
session re-reads the diff, re-runs the verify, then a fresh `reviewer` pass on the batch.

## Task 1 [sonnet] — wipe decoded and written ops (M1)
- Files: `crates/lp-engine/src/session.rs`, `crates/lp-engine/src/lib.rs`
- Goal: after `state.apply`, wipe the plaintext op with `lp_core::snapshot::wipe_ops(std::slice::from_mut(&mut op))`
  in `Unlocked::apply` (`session.rs:124`) and in `write_data_with_meta` (`lib.rs:1014`; `op` is owned there).
- Done when: both sites wipe; no behaviour change.
- Verify: `scripts/verify`

## Task 2 [sonnet] — zeroize inside the crypto crates (M2, M5)
- Files: `Cargo.toml` (root `[workspace.dependencies]`), `Cargo.lock`, `crates/lp-core/src/crypto.rs`
- Goal: enable `features = ["zeroize"]` on `argon2` and `chacha20poly1305`; in `derive_kek` call
  `hash_password_into_with_memory` with a `Zeroizing` block buffer (argon2 0.6 does not wipe its own `Blocks` on drop);
  reserve the NFKC string's capacity up front so it does not reallocate.
- Done when: features show in `cargo tree -e features -p lp-core -i argon2` / `-i chacha20poly1305`; KDF output unchanged
  (existing vaults still unlock: existing lp-core/lp-engine tests).
- Verify: `scripts/verify`

## Task 3 [sonnet] — Hello signature and broker pairing secret (M6, M9)
- Files: `app/src-tauri/src/hello.rs`, `crates/lp-broker/src/clients.rs` (+ the few callers that build `ClientRecord`)
- Goal: zeroize `sig` right after `hkdf_sha256` (`hello.rs:147-149`); make `ClientRecord.secret` a
  `Zeroizing<Vec<u8>>` keeping the same JSON (b64u) on disk.
- Done when: stored client file format unchanged (existing broker tests pass); Windows build compiles.
- Verify: `scripts/verify` and `cargo build -p lp-broker --examples && cargo test -p lp-broker`

## Open questions (owner decides; not tasks yet)
1. M4: reload the webview on lock so revealed/edited values and the typed master password leave the renderer heap
   (`App.tsx`). Costs a reload flash on every lock.
2. Crash-dump exclusion: Linux `prctl(PR_SET_DUMPABLE, 0)` (stops systemd-coredump keeping a full core; also blocks
   ptrace by same-user processes) and Windows `WerSetFlags(WER_FAULT_REPORTING_FLAG_NOHEAP)`.
3. M7/M8: fewer copies on broker reply paths and UI read paths (`reveal` returning `Zeroizing`, search lowercasing notes,
   TOTP re-parse every second, `export_items` history). Several small edits across ~6 files: a second session.
4. Why not decrypt one record at a time: `OpHeader` (`op.rs:101`) has no item id (it is inside the sealed body), so
   finding one record's ops means decrypting every op; a plaintext item id would leak edit metadata and change the op
   format and sync. The list, search and `find_logins` need every record's title/URL anyway, and VK must stay resident
   for sync. The workable form is per-field: Q6: keep secret fields sealed in RAM (KeePass-style). ~800-1500 lines over ~12 files; little gain against a full dump
   unless VK is also protected with `CryptProtectMemory`. Separate plan if wanted, after tasks 1-3.
5. M3 (master password copies in IPC/webview) and M10 (network/Noise keys stay resident for sync, Android Java strings):
   accept and note in README "Security notes and limits"?

## Owner decision (2026-12-21)
Tasks 1-3 first. Then, in a new session, a separate plan for item 4 (secret fields sealed in RAM, session key and VK
wrapped with `CryptProtectMemory` on Windows). Items 1, 2, 3, 5 stay open questions for that planning round.
On approval: save this plan to `docs/plans/2026-12-21-memory-secret-wiping.md` with a status line and add its row to
`docs/plans/README.md` (project rule; done by an agent, the main session writes no project docs).

## Stop after: Task 3 verified and reviewed; report and update `.agents/progress.md`.
Out of scope: open questions above until the owner answers, any release/tag, Android-only changes.
