# 0003: Notes and custom fields are sealed in RAM; notes are not searched
Date: 2026-12-21 · Status: accepted (owner, 2026-12-25)

Context: plan docs/plans/2026-12-21-sealed-secret-fields.md keeps secret values sealed in RAM while unlocked
(`lp_core::sealed::should_seal`). Notes are not in `keys::is_secret`, but the UI treats them as reveal-only, and
searching them would need every note opened on every query.
Decision: `should_seal` = `is_secret` + `notes` + every `custom.*` value (label included). Item search
(`items::matches`, `search_logins`) matches title, username and URLs only, never notes.
Why: a "restore notes search" change would either keep notes in plaintext or decrypt every note per keystroke;
sealing all `custom.*` (not only hidden ones) is what keeps the history of a field hidden later sealed too.
Revisit when: users need note search badly enough to accept per-query decryption, or a searchable index design
that leaks nothing is proposed.
