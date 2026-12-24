# Progress (updated 2026-12-21)
Goal: keep secret fields sealed in RAM while unlocked (plus remaining memory items), on branch `0.4.1`; release only on request.
Plan: docs/plans/2026-12-21-sealed-secret-fields.md (approved 2026-12-21; 3 sessions; read its "Changes" section first)
Done this session (all uncommitted, `scripts/verify` + `cargo test -p lp-broker` pass):
- Session A, Tasks 0-5: `lp-core/src/sealed.rs` (MemSealer, Sealed, StoredValue, Revealed, should_seal); accessors on
  VaultState/ItemState (`has`, `card_last4`, `reveal`, `open_entry`, `value_is`, `tag`, `tag_of`, `same_value`);
  every lp-engine reader of a sealed key goes through them.
- Behaviour changes: notes left search; `update_login_password` is a password-only patch; `LoginFill` wipes on drop;
  duplicates/import duplicate check key on the 16-byte tag. Reviewer pass: no critical, findings 3-7 fixed.
- Session B, Task 6: lp-core tests read sealed keys only through the accessors.
- Session B, Task 7: storage is now SEALED. `FieldEntry.value` is a private `StoredValue`; `VaultState::apply` returns
  `Result` (fails only if the OS RNG fails; the op is then half applied and `Unlocked.applied` already counts it, so
  catch_up won't retry it: a known limit, review it). `MemSealer::open` and `cbor::from_slice` decode with a Zeroizing
  scratch; `card_last4` comes from `Sealed::hint()`; `debug_assert` in `get`/`text` against sealed keys. Canary tests:
  lp-core materialize.rs (CANARY), lp-engine `snapshot_tests::the_unlocked_state_holds_no_plaintext_secret`.
  Timing (`cargo test -p lp-engine --release --lib -- --ignored seal_timing --nocapture`, `apply` only, 5,000 items
  x 20 ops, 200k sealed values): 160 ms plain vs 786 ms sealed (~3 us per sealed value, desktop release).
  `scripts/verify` passed (re-run by the main session); lp-broker tests pass (agent run).
- Earlier today: memory secret wiping committed a5381b4 (plan 2026-12-21-memory-secret-wiping.md, done).
In progress: nothing half-done. Session B paused after Task 7 (owner hit the usage limit); NO reviewer pass yet for
  Tasks 6-7.
Next step: fresh `reviewer` pass on Tasks 6-7 (diff of crates/lp-core + crates/lp-engine/src/{session,lib,
  import_export,snapshot,snapshot_tests}.rs), then Task 8 (Windows ProtectedKey32, re-run seal_timing), Task 9 (wrap
  VK). Note: the gon hook caps `implementer` to sonnet; put `#opus` + reason in the prompt for [opus] tasks.
Waiting on: owner to commit Sessions A-B when they choose; owner device checks for 0.4.1 (below).
Verify: scripts/verify && (cd app && bun run build && bun test)

Still open from 0.4.1 (PR #9 draft, CI green on 9a810ef; issues #2 #4 #5 #6 #7 close on merge):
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
