# Plan log

Every plan the user has approved for LocalPass, newest first, with its status and where its state lives. A plan file says what
was decided and why; the handoff says what is done and what comes next. Start a session from the handoff, not from the plan.

| Date | Plan | File | Status | Summary | State lives in |
|---|---|---|---|---|---|
| 2026-12-21 | Keep secret fields sealed in RAM | [2026-12-21-sealed-secret-fields.md](2026-12-21-sealed-secret-fields.md) | in progress | Secret fields (incl. notes, custom fields, all history) sealed in RAM under a per-unlock key, VK and sealing keys wrapped with CryptProtectMemory on Windows, fewer copies on broker/UI paths, crash-dump exclusion, webview reload on lock, README limits. | [progress.md](../../.agents/progress.md) |
| 2026-12-21 | Wipe secrets in memory | [2026-12-21-memory-secret-wiping.md](2026-12-21-memory-secret-wiping.md) | done (committed a5381b4) | Wipe decoded data ops, enable zeroize in argon2 and chacha20poly1305, wipe the Hello signature and the broker pairing secret. | [progress.md](../../.agents/progress.md) |
| 2026-12-21 | 0.4.1: fix the ultrareview findings on the unlock policy | [2026-12-21-ultrareview-0-4-1-fixes.md](2026-12-21-ultrareview-0-4-1-fixes.md) | in progress | In-memory latches for the unlock policy, carry `unlock.policy` into a new vault generation, one engine helper for the quick-unlock state. | [progress.md](../../.agents/progress.md) |
| 2026-12-18 | 0.4.1: the five open GitHub issues (#2, #7, #6, #4, #5) | [2026-12-18-0-4-1-open-issues.md](2026-12-18-0-4-1-open-issues.md) | in progress | Cancel a browser-triggered unlock, password-change vs key-rotation copy, master password for exports/join approval/quick-unlock enrollment, password after reboot/OS lock/manual lock plus in-memory mode, hide stale devices. | [progress.md](../../.agents/progress.md) |
| 2026-12-13 | LocalPass on CachyOS (Arch, KDE Plasma / Wayland) | [2026-12-13-cachyos-linux.md](2026-12-13-cachyos-linux.md) | done | Dev setup and verify on CachyOS, runtime checks on KDE Wayland (tray, ksecretd keyring, Firefox), and a from-source Arch PKGBUILD. | [progress.md](../../.agents/progress.md) |
| 2026-11-19 | Windows checkpoint and continuation | [2026-11-19-windows-handoff.md](2026-11-19-windows-handoff.md) | approved | Preserve the initial Phase 9 batch in a local checkpoint and offline Git bundle; continue all remaining implementation and platform checks on Windows. | [handoff-phase9.md](../handoff-phase9.md) |
| 2026-11-16 | Phase 9: audit remediation and secure device recovery | [2026-11-16-phase9-audit-remediation.md](2026-11-16-phase9-audit-remediation.md) | in progress | 9.0–9.7 implemented. 9.8 integration and the outstanding platform checks remain open. | [handoff-phase9.md](../handoff-phase9.md) |
| 2026-11-12 | Phase 8: one protected panel in every browser, Chromium on Linux, smoother unlock | [2026-11-12-phase8-browser-experience.md](2026-11-12-phase8-browser-experience.md) | in progress | Local walkthrough accepted; 8.6 closed; PR #1 merged with CI passing. v0.3.0 published on 2026-11-15: Windows/Android release builds and signed Firefox RPM packaging verified, all six release files attested. Assisted Windows checks, installed-app Open and five usability decisions remain open; runtime smoke checks were not rerun here. | [handoff-phase8.md](../handoff-phase8.md) |
| 2026-11-08 | Firefox password picker in the toolbar panel | [2026-11-08-firefox-toolbar-picker.md](2026-11-08-firefox-toolbar-picker.md) | done | Field badge opens the protected toolbar panel on Firefox 149+; save and passkey windows stay as they are | [handoff-phase7.md](../handoff-phase7.md) |
| 2026-10-31 | Phase 7: secure files, vault tools, faster builds | [2026-10-31-phase7-files-tools-builds.md](2026-10-31-phase7-files-tools-builds.md) | done | Tasks 7.0-7.5 complete, secure-file storage 7.6 dropped at the user’s request, release 7.7 published as [v0.3.0](https://github.com/testapp00001/localpass/releases/tag/v0.3.0) on 2026-11-15. All platform builds, download checksums, and six build attestations verified. | [handoff-phase7.md](../handoff-phase7.md) |
| 2026-10-28 | Phase 6: LocalPass on Fedora Linux + Firefox | [2026-10-28-phase6-linux.md](2026-10-28-phase6-linux.md) | done | Keyring protection, Unix-socket broker, master-password check, RPM, the Firefox extension port with its own decision window; v0.2.2 tested and approved by the user on 2026-10-31 | [handoff-phase6-linux.md](../handoff-phase6-linux.md) |
| 2026-10 (before) | Phases 0-5: core, browser extension, passkeys, Android provider, Windows passkey provider, hardening and release builds | none (the plan and its status are in the handoff) | 5.6 open (the final matrix on the Windows work laptop) | Everything up to the v0.2.0 release | [handoff-phase4-5.md](../handoff-phase4-5.md) |

## Rules

1. Every plan the user approves is saved here in the same session, as `YYYY-MM-DD-<slug>.md`, and gets a row in the table.
   The file is an exact copy of the approved plan with one status line added at the top.
2. An approved plan is never rewritten. A later change is appended at the end as a dated "Changes" section.
3. The status in the table (`approved`, `in progress`, `done`, `dropped`) is updated when a task or a phase finishes.
4. Plans that are not about this project stay out.
