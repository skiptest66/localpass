Status: approved 2026-12-21, in progress (Sessions A and B up to Task 7 done, committed 88eeb2a and reviewed 2026-12-24, review fixes a67c5db; Session B done 2026-12-25: Tasks 8-9 and their review, Session C: Tasks 10-14 and their review done 2026-12-25; see the "Changes (2026-12-25)" sections; open: the owner's device checks).

# Plan: keep secret fields sealed in RAM while unlocked (KeePass-style), plus the remaining memory items

## Context
Follow-up to `docs/plans/2026-12-21-memory-secret-wiping.md` (Tasks 1-3 done, commit a5381b4 on `0.4.1`), its open
question 4. Today the unlocked `VaultState` holds every value ever written in plaintext: `ItemState.fields:
BTreeMap<String, Vec<FieldEntry>>` (`crates/lp-core/src/materialize.rs:77`), current + history + conflicts in one Vec.
A dump of the unlocked app yields all passwords and their history. Goal: secret values stay sealed in RAM under a fresh
per-unlock key and are opened one field at a time (reveal, copy, fill, TOTP, passkey signing), then wiped. On Windows
the sealing keys and the vault key (VK) are additionally wrapped with `CryptProtectMemory(SAME_PROCESS)`.

Fixed (not re-discussed): no per-record decryption (`OpHeader` has no item id; lists/search/`find_logins` need every
title and URL; VK stays resident for sync); on-disk format and sync protocol unchanged.

An independent Opus survey (read-only, 2026-12-21) mapped the read sites; the main session checked its core claims
against the code (materialize.rs types and `conflicts()` equality at :134, `crypto::seal/open/hmac_sha256/ct_eq`,
`windows-sys` 0.61 with `Win32_Security_Cryptography` already in lp-engine, card last-4 in `items::summary`, recovery
`Preview.snapshot` and survivor `Review.candidates` holding plaintext, notes in search at `items.rs:871`).

Owner decisions (2026-12-21):
- Sealed = `keys::is_secret` (password, totp, card number/cvv, passkey private key, file.key) + **notes** + **every
  `custom.*` value** (label included), and all history/conflict entries of those keys. Notes **leave search**.
- Old open questions 1, 2, 3, 5 all join this plan: webview reload on lock; crash-dump exclusion in **release builds
  only**; all of M7/M8 (fewer copies on broker/UI paths); README limits note as the last task.
- Linux and Android: no `CryptProtectMemory` equivalent is implemented now (memfd_secret is kernel/config dependent,
  Keystore needs a JNI round trip per open, keyctl likely blocked by Android seccomp). Write it in the README and open
  a GitHub issue to come back to it.

## Design
- New `crates/lp-core/src/sealed.rs`:
  - `MemSealer { enc: Key32, mac: Key32 }`, both `Key32::random()` per `VaultState` (so per unlock: `Unlocked::rebuild`
    makes a new state); dropped (ZeroizeOnDrop) on lock.
  - `Sealed { ct: Box<[u8]>, tag: [u8; 16], hint: Option<Box<str>> }`: `ct` = existing `crypto::seal` (XChaCha20-
    Poly1305, random nonce) of the value's CBOR built in a `Zeroizing` buffer, AAD = item id ‖ field key; `tag` =
    `hmac_sha256(mac, key ‖ 0 ‖ cbor)[..16]`, compared with `ct_eq`; `hint` = last 4 chars, only for `card.number`
    (list subtitle).
  - `FieldEntry.value` becomes private `StoredValue { Plain(FieldValue), Sealed(Sealed) }`. `Null`/`Bool`/`Unknown`
    stay plain, so presence checks need no opening.
  - `Revealed(FieldValue)`: Deref, `Drop` → `FieldValue::wipe()`, redacted `Debug`.
  - `should_seal(key)`: `is_secret(key) || key == NOTES || key.starts_with(CUSTOM_PREFIX)`.
- Accessors on `ItemState`/`VaultState`: `has(key)`, `reveal(item, key) -> Option<Revealed>`, `open_entry`,
  `value_is(key, &FieldValue)` (tag), `same_value`, `card_last4`. `conflicts()` compares tags. `text()` gets
  `debug_assert!(!should_seal(key))` to catch leftover readers.
- Equality across two states (survivor: two keys) opens both values; only fields changed since the baseline.
- Windows: `ProtectedKey32` (lp-core, `[target.'cfg(windows)']` windows-sys dep) wraps the sealer keys and VK in place;
  unwrapped **once per batch** (`rebuild`, `catch_up`, each `with_session`) into a `Zeroizing` guard, never per value.
- Cost estimate (unmeasured): ~1-2 µs per sealed value on desktop, 4-10 µs on a phone; 5,000 items × 20 ops ≈ +0.15-0.3 s
  desktop / +0.4-1.5 s phone at unlock, ~+70 B per entry. Task 7 adds an `#[ignore]` timing test to measure it.

## Execution rules
Each task goes to the `implementer` agent, **Opus at medium effort** (project rule; overrides the per-task tags below),
one task per agent, at most two at once on disjoint files. The main session re-reads the diff, re-runs the verify, and
a fresh `reviewer` pass runs after each session's batch. No commit or push unless the owner asks. 14 tasks → three
sessions with `/wrap` between them.

## Session A — accessors first, storage still plaintext

### Task 0 [haiku] — docs bookkeeping
- Files: `.agents/progress.md`, `docs/plans/2026-12-21-memory-secret-wiping.md`, `docs/plans/README.md`,
  new `docs/plans/2026-12-21-sealed-secret-fields.md`
- Goal: progress.md "Plan: … uncommitted" and the old plan's Status line → "committed a5381b4"; its index row status
  "done (uncommitted)" → "done (committed a5381b4)"; save this plan (exact copy + status line) and add its index row.
- Done when: the three lines say committed a5381b4; the new plan file and row exist.
- Verify: `git diff --stat` shows only these four files.

### Task 1 [sonnet] — sealed types
- Files: new `crates/lp-core/src/sealed.rs`, `crates/lp-core/src/lib.rs`
- Goal: `MemSealer`, `Sealed`, `StoredValue`, `Revealed`, `should_seal` as in Design; unit tests: round trip, AAD
  binding (swapped item/key fails), equal values → equal tags, different keys → different tags, `Debug` redacted.
- Done when: tests pass; nothing else uses the types yet.
- Verify: `cargo test -p lp-core sealed && cargo clippy -p lp-core --all-targets -- -D warnings`

### Task 2 [sonnet] — accessor API on the state (still plaintext)
- Files: `crates/lp-core/src/materialize.rs`, `crates/lp-core/src/snapshot.rs`
- Goal: `VaultState` owns a `MemSealer` (`VaultState::new() -> Result`; `Default` stays for tests); add the accessors
  from Design; `conflicts()` uses `same_value`; `VaultSnapshot::capture` (`snapshot.rs:604`) reads through `open_entry`.
- Done when: existing lp-core tests pass unchanged.
- Verify: `cargo test -p lp-core`

### Task 3 [sonnet] — items and lib read sites
- Files: `crates/lp-engine/src/items.rs`, `crates/lp-engine/src/lib.rs`, `crates/lp-engine/src/session.rs`
- Goal: `summary(state, item)` (card hint), `reveal` (returns `Zeroizing<String>`), `view`, `diff_fields`,
  `patch_fields`, `custom_fields`, `password_history`, `has_notes`, search **without notes**, `get_item`,
  `field_secret`, `totp_code` (open, compute, wipe), `resolve_conflict` go through the accessors; `session.rs` uses
  `VaultState::new()?`. Callers of `summary` in `credentials.rs`/`duplicates.rs` only change at `.map(summary)`.
- Done when: no direct `.value`/`text(secret key)` read left in these files.
- Verify: `scripts/verify`

### Task 4 [sonnet] — credentials and duplicates
- Files: `crates/lp-engine/src/credentials.rs`, `crates/lp-engine/src/duplicates.rs`
- Goal: `fill_login_checked`, `plan_save_login` (tag compare), `passkey_assert` (private key opened, used, wiped),
  `update_login_password` becomes a password-only patch (no whole-item `get_item`/`save_item`), duplicates keyed by tag.
  `LoginFill` zeroizes on drop and redacts `Debug`.
- Done when: broker and Android provider tests unchanged and passing.
- Verify: `scripts/verify && cargo build -p lp-broker --examples && cargo test -p lp-broker`

### Task 5 [sonnet] — import/export and survivor
- Files: `crates/lp-engine/src/import_export.rs`, `crates/lp-engine/src/survivor.rs`
- Goal: import duplicate signature uses the tag (no `BTreeSet` of passwords); `passkey_export_fields`, `export_items`
  open per field into `Zeroizing`; survivor comparisons (`:1232`, `:1339`) open both sides.
- Done when: import/export and survivor tests pass.
- Verify: `scripts/verify`

## Session B — switch sealing on, protect keys on Windows

### Task 6 [sonnet] — move lp-core tests off raw values
- Files: `crates/lp-core/src/materialize.rs` (tests), `crates/lp-core/src/snapshot_tests.rs`,
  `crates/lp-core/tests/logical_ordering.rs`, `crates/lp-core/tests/legacy_future_timestamp.rs`
- Goal: tests read through the accessors (survey: `materialize.rs:437-441,:460,:549`, `logical_ordering.rs:37,:67-69`,
  `legacy_future_timestamp.rs:48`, `snapshot_tests.rs:190,:383-387`).
- Done when: no lp-core test reads `FieldEntry.value` or `text()` of a sealed key directly.
- Verify: `cargo test -p lp-core`

### Task 7 [opus] — seal on apply
- Files: `crates/lp-core/src/materialize.rs`, `crates/lp-core/src/sealed.rs`, `crates/lp-engine/src/session.rs`,
  one lp-engine test module
- Goal: `apply` seals values whose key `should_seal`; `FieldEntry.value` private; canary tests: (a) lp-core — ops put a
  unique canary in every sealed class (password, totp, card number/cvv, passkey private key, notes, hidden and visible
  custom field), each with a history entry and a concurrent conflict; `format!("{state:?}")` contains no canary and
  does contain a title canary; (b) lp-engine — the same through the public API (save, patch, sync catch-up,
  `passkey_create`) and `with_session(|s, _| format!("{:?}", s.state))`; plus an `#[ignore]` timing test (5,000 items
  × 20 ops) that prints the unlock time with and without sealing.
- Done when: canary tests pass; timing numbers recorded in progress.md.
- Verify: `scripts/verify && cargo test -p lp-engine --release -- --ignored seal_timing --nocapture`

### Task 8 [opus] — Windows ProtectedKey32 for the sealer keys
- Files: `crates/lp-core/Cargo.toml`, `crates/lp-core/src/crypto.rs`, `crates/lp-core/src/sealed.rs`,
  `crates/lp-core/src/materialize.rs`, `crates/lp-engine/src/session.rs`
- Goal: `ProtectedKey32` (CryptProtectMemory SAME_PROCESS in place on Windows; plain elsewhere); batch-unwrap guard used
  by `rebuild`, `catch_up` and `with_session`. Test: raw bytes differ from the key on Windows, round trip everywhere.
- Done when: sealer keys are stored only wrapped on Windows; no per-value unwrap; Task 7 timing re-run recorded.
- Verify: `scripts/verify` (Windows host) and CI Windows job

### Task 9 [sonnet] — wrap the VK
- Files: `crates/lp-engine/src/session.rs`, `lib.rs`, `import_export.rs`, `snapshot.rs`, `survivor.rs`
- Goal: `Unlocked.vk` is a `ProtectedKey32`; the ~9 use sites (`lib.rs:901,:1017,:1814`, `import_export.rs:524`,
  `snapshot.rs:214,:222,:273`, `survivor.rs:987`, rebuild) open it for the call only.
- Done when: no field of `Unlocked` holds the VK unwrapped; sync, quick unlock, pairing hand-over tests pass.
- Verify: `scripts/verify`

## Session C — remaining copies, dumps, renderer, README

### Task 10 [sonnet] — long-lived plaintext outside VaultState
- Files: `crates/lp-engine/src/recovery.rs`, `crates/lp-engine/src/survivor.rs`, `crates/lp-engine/src/items.rs`
- Goal: recovery `Preview.snapshot` kept sealed with the existing `lp_core::snapshot::seal` and opened only when used;
  survivor `Review.candidates` hold `Sealed` values (or a sealed `FieldSet`); `ItemView` wipes on drop.
- Done when: an open recovery preview or survivor review holds no plaintext secret (canary check like Task 7).
- Verify: `scripts/verify`

### Task 11 [sonnet] — M7/M8: copies on broker and UI paths
- Files: `crates/lp-broker/src/server.rs`, `crates/lp-broker/src/clients.rs`, `crates/lp-broker/src/nmhost.rs`,
  `app/src-tauri/src/commands.rs`
- Goal: broker `FillLogin`/save replies wipe their serialized JSON buffers after writing; the client secret's b64u
  strings (serialize path, `open` message) are `Zeroizing`; Tauri `reveal_item_secret`/`copy_field` keep the value in
  `Zeroizing` until handed to IPC/clipboard. The IPC/webview copies themselves cannot be wiped: noted for Task 14.
- Done when: the listed buffers are wiped; stored client file and stdio protocol unchanged (existing tests).
- Verify: `scripts/verify && cargo build -p lp-broker --examples && cargo test -p lp-broker`

### Task 12 [sonnet] — crash-dump exclusion, release builds only
- Files: `Cargo.toml` (windows-sys feature `Win32_System_ErrorReporting`), `app/src-tauri/src/lib.rs`
- Goal: at the start of `run()` under `#[cfg(not(debug_assertions))]`: Linux `libc::prctl(PR_SET_DUMPABLE, 0)`,
  Windows `WerSetFlags(WER_FAULT_REPORTING_FLAG_NOHEAP)`; failures logged, not fatal. Not on the native-messaging
  helper path unless it already shares `run()`.
- Done when: release build on Linux shows `Dumpable: 0`-equivalent (`/proc/<pid>/status` is root-owned / `cat
  /proc/sys/...` check documented); debug build unchanged.
- Verify: `scripts/verify` + CI Windows job; manual Linux check by the owner

### Task 13 [sonnet] — reload the webview on lock
- Files: `app/src/App.tsx`
- Goal: when a `status` event reports `locked` (desktop and Android), `window.location.reload()` so revealed/edited
  values and the typed master password leave the renderer heap. Done when: every lock path (button, auto-lock,
  OS lock, browser) reloads once. Approvals are already closed on lock
  (`approvalsStayOpen` is `unlocked` only) and `Unlock` re-queries `brokerUnlockWaiting` on mount, so nothing is lost;
  check that Hello is not offered twice and a hidden window stays hidden.
- Verify: `cd app && bun run build && bun test`; `bun run e2e/app.ts` (Windows)

### Task 14 [haiku] — README limits + follow-up issue
- Files: `README.md` ("Security notes and limits")
- Goal: what is now sealed and what is not (titles, URLs, usernames, folders plaintext; notes out of search); Windows
  key wrapping and its limit (same-user injected code can call `CryptUnprotectMemory`); Linux/Android have no
  equivalent yet (key in ordinary RAM; Linux release core dumps disabled); master password copies in IPC/webview (M3),
  network/Noise/signing keys resident for sync and Android Java strings (M10).
- Then the main session shows the owner the text of a GitHub issue "Protect the in-RAM sealing key and vault key on
  Linux and Android" (options: memfd_secret, mlock + MADV_DONTDUMP, kernel keyring, Android Keystore) and creates it
  with `gh issue create` after the owner agrees; link it from progress.md.
- Done when: README section updated; issue created (after the owner's OK) and linked in progress.md.
- Verify: README renders; issue URL recorded.

## Open questions
None left: all decisions above were answered by the owner on 2026-12-21.

## Verification (end to end)
- `scripts/verify && (cd app && bun run build && bun test)`; `cargo build -p lp-broker --examples && cargo test -p lp-broker`.
- Canary tests (Task 7) are the proof that `VaultState` holds no plaintext of sealed fields.
- Windows: `bun run e2e/app.ts`, `bun run e2e/run.ts`, `bun run e2e/passkeys.ts` (fill, save, passkey sign through
  sealed values). Android: owner's device check (`e2e/android.ts`) as before; Android code stays uncompiled here.
- Owner device checks: unlock time on a large vault (desktop and phone), reveal/copy/TOTP/fill, lock flash.

Stop after: Task 14 and the issue created; report, update `.agents/progress.md`, suggest `/wrap`. Each session also
stops after its last task (A: Task 5, B: Task 9) with `/wrap`. Out of scope: per-record decryption, any
on-disk/sync format change, Linux/Android key protection (the issue), release/tag.

## Changes (2026-12-21, after Session A review)

Carried into Session B:

- (a) Task 7: `MemSealer::open` (and preferably `lp_core::cbor::from_slice`, used for op decode) decodes with
  `ciborium::de::from_reader_with_buffer` and a `Zeroizing` scratch buffer. Plain `from_reader` decodes strings
  through an unwiped 4 KiB stack array (`ciborium-0.2.2/src/de/mod.rs:829`), and longer strings are assembled in
  segments. The op-decode path already has this today.
- (b) Task 7: `ItemState::card_last4` still reads `text(CARD_NUMBER)`; switch it to `Sealed::hint()` and keep the
  empty-number filter (store sets `Some("")` for an empty number). Keep one copy of the last-4 logic (it is
  duplicated in `sealed.rs` `store`).
- (c) Task 7: remaining direct reads to switch (all in lp-core, marked `shortcut:`): `value_is`, `tag`,
  `open_entry`, `same_value`, `apply`. The `expected` copies in survivor.rs (~:934) stay for Task 10.
- (d) Not covered by a test: duplicates skipping an `Unknown` password (Engine cannot write one); covered only by
  the `has` unit test.

## Changes (2026-12-24, after the review of Tasks 6-7)

No critical or high findings. Fixed: an op whose sealing fails is no longer marked applied, so the next `catch_up`
retries it (`Unlocked::apply`/`fold`, `rebuild` sets `seen_version` last); `cbor::from_slice` uses an input-length
wiped scratch and `cbor::to_secret_vec` never reallocates; `diff_fields`, `patch_fields` and the snapshot replay wipe
their temporaries; the lp-core canary covers `file.key`; `Sealed`'s `Debug` no longer prints the card digits.

Known and left as is:

- A local save whose op is written but whose sealing then fails reports an error; the next call picks the op up, but
  saving a new item again would create a duplicate. The trigger is an OS random number generator failure.
- `save_item`, `patch_item` and `resolve_conflict` drop unwiped fields if `tick()` fails (exhausted clock only).
- `lp-engine/src/keys.rs:87` and `:134` encode key bundles with the growing `cbor::to_vec`; `to_secret_vec` is
  `pub(crate)` and would have to become public. Candidate for Task 9 (it handles the vault key).
- The `rebuild` half of the retry fix has no test: `fail_next_seal` is per `VaultState` and `rebuild` makes a new one.
- `Clear` on a field holding a value from a newer app version writes nothing (`has` is false for `Unknown`).

Notes for Task 8 (not a changed scope): reading sealed values goes through `VaultState::{reveal, open_entry, value_is,
tag, tag_of}` and `apply`. Survivor code and `Unlocked::load` use states outside `with_session` (`survivor.rs`
~:1224-1336, `:649`, `:1216`; `recovery.rs:1223`), so an accessor called without the batch guard must still work (a
temporary unwrap), and the guard must close the keys on panic and early return too.

## Changes (2026-12-25, Task 8)

Done as designed, with these differences from the task text:

- The keys are never unwrapped in place. `ProtectedKey32::open_into(&self, &mut Key32)` unwraps a copy into its final
  place; `MemSealer` shares the open keys through an `Arc` (`KeysOpen` is the batch guard, a `Weak` finds it), so
  nesting, early return and panic all close them, and an accessor without a guard does a temporary unwrap.
- More files than listed, for the guard: `with_ctx_session` is in `lp-engine/src/lib.rs`; `VaultSnapshot::capture`
  (`lp-core/src/snapshot.rs`) and `compute_review`/`verify_joined` (`survivor.rs`) read many values outside it.
- `crypto::seal`/`open` pass the key by reference instead of through an unwiped stack copy.
- Timing (`seal_timing`, which now holds the guard like `rebuild`): 170-178 ms plain, 920-946 ms sealed; before this
  task 155-177 and 774-866. About 0.5 us more per sealed value. Without a guard: about 2.6 s.

Known and left as is: every `with_session` call unwraps the keys, also one that reads no secret, and a long call (large
import) keeps them open throughout. On Linux and Android the keys stay plain in RAM (Task 14's issue).

Note for Task 9: `let mut vk = Key32::from_bytes([0; 32]); wrapped.open_into(&mut vk)?;` gives the VK for one call.

## Changes (2026-12-25, Task 9 and the review of Tasks 8-9)

Task 9 done: `Unlocked.vk` is a `ProtectedKey32`, opened with `open() -> Box<Key32>` for one call, or once per batch in
`rebuild` and `catch_up`. Every write opens it before it saves anything. `rebuild` reads the log and opens the key
before it clears the old state. The key bundles in `keys.rs` are encoded with `cbor::to_secret_vec`.

The independent review found nothing critical or high. Fixed, also outside the files Task 9 lists because these were
copies of the same keys:

- `lp-sync/src/channel.rs`: the send buffer and the receive buffer are wiped (pairing sends VK and NK through them).
- `Engine::join` and the survivor join wipe the received keys at once and keep no plain VK during the first sync.
- `zeroize` feature on `hmac` and `sha2` (hash state derived from the MAC key).
- The caller's VK is wiped in place right after `Unlocked::load`. Use `zeroize()` there, not `drop(keys.vk)`, which
  moves the key and leaves its bytes behind.
- `author_device_added` does everything that can fail before the `DeviceAdded` append, except `write_data`.
- `survivor_import` measures an op with `cbor::encoded_len` instead of building a plaintext copy.

Timing: no measurable cost from the review fixes (8 alternating runs of both builds: 1.01 s with, 1.02 s without).

For Task 10: `Review.kek` (`survivor.rs`) and `Preview.kek` (`recovery.rs`) stay plain while a review or preview is
open; store them as `ProtectedKey32`. The `expected` copies in `survivor_import` are not wiped on its error paths, nor
is `ops` when a `tick()` fails.

For Task 14 (README limits): XChaCha20 (`chacha20` crate, `hchacha`) and HMAC leave some key-derived state on the stack
that no crate feature wipes; `VaultKeys` is passed by value at unlock and join, which can leave stack copies.

Known and left as is: if `write_data` fails after `DeviceAdded` was appended, the device is listed but got no keys. No
test makes opening a key fail; those paths were checked by reading only.

## Changes (2026-12-25, Task 10)

Done, with another design than the task text: nothing is kept sealed, because no copy is kept at all.

- Recovery `Preview` holds the `SnapshotSource` (ids, revision, time) and no snapshot. `commit_blocking` captures it
  again after the revision check, dated with the preview's `taken_ms`, before anything is written. An equal revision
  means the same ops, so the same content. `lp_core::snapshot::seal` was not used: its 64 MiB cap would have been a new
  limit for recovering a very large vault.
- A survivor candidate names its source entry by item, key and `Stamp`; the import reads the value from the frozen
  source. `verify_joined` reads the selected values from the source again and does not look at the ops that were
  written, so a change lost while building them stops the import (tested with `Action::Tamper`).
- `Preview.kek` and `Review.kek` are `ProtectedKey32`; the import's ops wipe on drop on every path.
- `ItemView` wipes on drop, so its fields can no longer be moved out (`mem::take` in `export_items` and `lp-cli`).

Known and left as is: if a later value fails to open, `items::view`, `export_items` and `VaultSnapshot::capture` drop
the values they already opened without wiping them. No test makes the capture at commit time fail, or loses a folder or
the rejoin record in an import; those paths were checked by reading only.

## Changes (2026-12-25, Task 11)

Done. The stored client file and the wire formats are unchanged. Differences from the task text:

- More files than listed, because the same secrets pass through them: `framing.rs`, `client.rs` and `protocol.rs` in
  `lp-broker`, the app's `broker.rs` (client file), `lp-engine` (`lib.rs`, `credentials.rs`, `secret.rs`) and
  `lp-winauth/src/store.rs`.
- JSON that can hold a secret is encoded with `framing::to_secret_vec` into one exactly sized, wiped buffer: a growing
  one leaves pieces in freed memory. Answers still queued when a connection ends are wiped too.
- `framing::wipe` empties the strings of a `serde_json::Value` after its last use. The passwords in `SaveLogin` and
  `CheckLogin` and the secret in `Paired` are `Zeroizing<String>` (zeroize's `serde` feature).
- The helper's `res_frame` checks the app's answer and passes its bytes on without parsing the strings. The key order
  is now `t`, then `body`; the JSON is otherwise the same.
- `framing::read_body` grows its buffer by hand and wipes each outgrown one; tokio's `read_to_end` reallocates.
- Also wiped: DPAPI's output buffer before `LocalFree`, and the password of a browser save in `create_login` and
  `update_login_password`.

For Task 14 (README limits), copies that stay: serde_json's scratch buffer for escaped strings and serde's buffering of
tagged and flattened types; tokio's stdin/stdout buffers in the helper; snow's internals; Tauri IPC and the web view,
also incoming `ItemInput`/`ItemPatch`; arboard and the system clipboard; Android JNI/Kotlin and `lp_engine::provider`.

Known and left as is:

- `save_item` and `patch_item` drop the new values unwiped if they fail before the op is built (a later field is
  invalid, the vault was locked meanwhile, `value_is` or `tick()` fails).
- `Client::request`/`response` return a plain `Value`; only passkey requests use them.
- `Request`'s derived `Debug` prints the password, as before; nothing logs a `Request` today.
- `random_bytes` returns by value (possible stack copy); `b64u::decode` can leave a partly decoded buffer on bad input.

That the memory is wiped was checked by reading only; no test reads freed memory.

## Changes (2026-12-25, Task 12)

Done. `keep_memory_out_of_crash_dumps` in the app's `lib.rs` is called at the start of `run()`, right after logging is
set up, in release builds only. A failure is logged, not fatal. Differences from the task text:

- Linux writes `0` to `/proc/self/coredump_filter` instead of calling `prctl(PR_SET_DUMPABLE, 0)`. The prctl makes
  `/proc/<pid>` root-owned; xdg-desktop-portal opens `/proc/<pid>/root` of its caller and fails with EACCES, and "Scan
  QR on screen" goes through that portal. Measured in Fedora: another process of the same user cannot open
  `/proc/<pid>/root` after the prctl, and can after setting the filter.
- With the filter at 0 no memory mapping is dumped (core(5)). Child processes inherit it, also across `execve`, so
  WebKitGTK's processes are covered too.
- The approved "Done when" (`Dumpable: 0`) no longer applies.

Tests: one per platform calls the function and reads the state back (`WerGetFlags`; `/proc/self/coredump_filter`). The
Windows one passes, and fails when the function does nothing. The Linux one was not run on the Windows machine.

No real Linux core dump was inspected (WSL's core handler does not run there). Manual check for the owner, with a release
build on Linux: `cat /proc/$(pidof localpass)/coredump_filter` shows `00000000`, and "Scan QR on screen" still works.

For Task 14 (README limits):

- Registers can still appear in a dump, and on Windows thread stacks too (NOHEAP leaves out only the heap).
- Not covered: WebView2's own processes, the native-messaging helper, and dumps a user or an administrator takes on
  purpose (Task Manager, ProcDump, gcore run as root).
- The same user can still read `/proc/<pid>/mem` as far as the system's ptrace rules allow.

## Changes (2026-12-25, Task 13)

Done. A page that has seen the vault unlocked reloads itself once when it learns of a lock, from the `status` event or
from an `app_info` answer, whichever comes first (`leaveOnLock` in `App.tsx`). Differences from the task text:

- Not every `locked` event reloads: a new page can still get the event of the same lock, and then only refreshes.
- The old page changes nothing more once it is leaving. It never shows the unlock screen, which would ask for Windows
  Hello before the new page asks again.
- A running QR scan (Android) is cancelled first, for at most half a second (`closeScan` in `scan.ts`). The scanner
  plugin and Tauri's Back button listener have no page-load hook: the camera view would stay and Back would do nothing.
- `approvalsStayOpen` is gone; the reload closes the approval dialogs.

Tests: `e2e/app-recovery.ts` locks with the command and with the Lock button, and checks one reload, no unlock screen in
the old page, and a window that stays hidden. These checks fail without the reload. `closeScan` has unit tests.

Not tested: auto-lock, OS lock, a browser's lock request and "Lock and require password" (they send the same event), a
real Windows Hello prompt, Android and Linux. `e2e/app.ts` was adapted by reading only.

What stays:

- Tauri drops a page's event listeners only with the window, so each reload leaves one small entry in Rust.
- A message shown at the moment of the lock is lost with the page.
- The new page is light until the theme is applied, as at app start: about 35 ms in a hidden debug window.

Found on the way, not fixed: `app-recovery.ts` deletes the owner's LocalPass autostart entry. All profiles share the
entry name, and onboarding with "Sync in the background" off removes it.

For Task 14 (README limits): a reload lets the page's old memory go, it does not wipe it. When it is really freed is up
to WebView2, WebKitGTK or Android WebView.

Fixed 2026-12-25: a profile instance no longer touches autostart.

## Changes (2026-12-25, Task 14 and the review of Tasks 10-14)

Task 14 done: two new bullets in the README's "Security notes and limits" (memory while unlocked, crash dumps). The issue
is https://github.com/skiptest66/localpass/issues/10. Differences from the task text, because the code differs:

- Linux release builds can still write a core dump; it leaves out the app's memory, not the registers.
- Only the network key and the Noise key stay in memory while locked. The signing key is dropped on lock.

The independent review (e0c4d04^..ff3c024, with the pairing fix a0f1265, and the README text) found nothing critical, high
or medium. Its five README points are fixed. Three low findings in pairing, checked in the code and not fixed:

- An attempt that began under an invite the user then cancelled or replaced can still ask for approval, because
  `invite_cancel` refuses only requests already waiting. The joiner had the right code, and approving still needs the
  master password; only `lp invite --yes` asks nobody. Older than a0f1265.
- A new invite cannot be used while an older attempt still runs (`pairing.try_lock()`): up to 175 s when that one waits
  for approval, about 15 s for a host that connects and sends nothing. Older than a0f1265.
- An old attempt that ends as declined sends no event when a newer invite is open. No way to reach this in the UI is known.

The first two were fixed the same day (approved by the owner). Cancelling or replacing an invite, and stopping sync, now ends
every attempt that began under it, up to and including the wait for approval. An attempt whose approval was given runs on:
`DeviceAdded` is written by then, and the device would never get its keys. Expiry ends nothing. Each invite has its own
one-attempt slot. `invite_respond` returns an error for a request that has ended. An independent review of the fix found
nothing critical, high or medium; its point about stopping sync is included.

Known and left as is:

- If the approval dialog is open when the invite expires (5 minutes), the "invite expired" event closes the dialog and the
  new device is refused. Older than these fixes.
- Replacing an invite sends no event for the old request, so its dialog would stay; approving there gives an error. No way to
  reach this in the UI is known.
- A cancel in the very instant `approve` is called can come too late: with `lp invite --yes` the device is then added.
