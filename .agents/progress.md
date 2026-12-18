# Progress
Goal: LocalPass builds, passes its checks, runs and installs on this CachyOS machine (Arch, KDE Plasma 6 / Wayland).
Main browser: **Brave Origin** (`brave-origin-bin`, /usr/bin/brave-origin, profile ~/.config/BraveSoftware/Brave-Origin); Firefox must keep working.
Plan: docs/plans/2026-12-13-cachyos-linux.md (approved 2026-12-13, plus a "Changes" section for Brave Origin; indexed in docs/plans/README.md)

Done (2026-12-13), all checked by the main session:
- bun install in extension/ and tools/passkey-verify/.
- scripts/verify passes (it now builds lp-broker examples before cargo test).
- Real-keyring test passes against KDE ksecretd.
- Headless Firefox 161 e2e: all checks passed.
- Brave Origin: new `BROWSERS` entry "Brave Origin" (`BraveSoftware/Brave-Origin`) in app/src-tauri/src/native_messaging/linux.rs;
  `BROWSER=brave-origin` in extension/e2e/harness.ts; CLAUDE.md BROWSER lists. Headless `e2e/run.ts` (85 ok) and `e2e/passkeys.ts`
  (33 ok) pass against Brave Origin 158 (Chrome 158).
  Brave Origin facts: it reads user native-messaging hosts ONLY from `$XDG_CONFIG_HOME/BraveSoftware/Brave-Origin/NativeMessagingHosts`
  (not `<--user-data-dir>/NativeMessagingHosts`; the harness now writes both, inside its throwaway HOME); it spells the action
  shortcut "Shift+Alt+L" (run.ts accepts both); a fresh profile opens `chrome://brave-origin-startup/` (a dialog, no browser
  window, so the extension sees no windows: "No current window"); harness.ts launches it with `--skip-origin-startup-dialog`.
  Headed run.ts (LP_CHROME_HEADED=1) still fails at the first panel click: known, a harness-launched window gets no focus
  and puppeteer's rAF polling stalls; panel tests are headless-only by design.
- Dev app (`LOCALPASS_PROFILE=dev bun run tauri dev`) starts on native Wayland under KDE; the tray item is registered on
  org.kde.StatusNotifierWatcher (status Active, menu: Open LocalPass, Lock, Sync now, Quit LocalPass); KWin shows the window
  "LocalPass" 1100x768. (Checked over D-Bus and a read-only KWin script, not by eye.)
- packaging/arch/PKGBUILD (from tag v0.4.0 on GitHub + signed XPI). Built:
  /tmp/claude-1000/s/358905814259/scratchpad/pkg/localpass-0.4.0-1-x86_64.pkg.tar.zst (~32 min cold; ldd clean).
  NOTE: it builds v0.4.0, which does NOT know Brave Origin. Settings → Browser extension from that package will not
  register with Brave Origin until the change is in the source the PKGBUILD builds.
- `!lto` in the PKGBUILD is reasoned, not tested both ways (AGENTS.md states it as fact).

- 2026-12-17 assisted Brave Origin run by the user (profile audit, LOCALPASS_RAISE none = "remap"). prompts.log
  (~/.local/share/app.localpass/profiles/audit/prompts.log, 16:17-16:23 UTC): pairing x2 approved; verify x3 verified (window
  open, hidden, open); unlock x3 unlocked (hidden, open, open). Every prompt: focus=true within 15-125 ms; a hidden window was
  hidden again afterwards (restore=Hide), an open one left alone. So prompt_window.rs needs no KWin change. The terminal
  summary of assisted.ts was not saved (it only prints).

(The 2026-12-13 open questions are answered: committed, PKGBUILD builds the local checkout, release has an `arch` job.)

User's manual checks (needs a person):
1. Dev app by eye: window, create/unlock vault (use profile dev), tray menu Open/Quit, close-to-tray.
2. `cd extension && bun run build --e2e && BROWSER=brave-origin bun run e2e/assisted.ts` with the dev app: compare the pairing
   code, approve, "Confirm it is you", panel Unlock with the window hidden/open. Watch whether prompts reach the front under
   KWin (prompt_window.rs uses "remap", tuned on GNOME). Fix only if not.
3. Install: `sudo pacman -U <pkg>`; start from the KDE menu; Settings → Browser extension; Brave Origin: brave://extensions,
   Developer mode, Load unpacked /usr/lib/localpass/extension; pair from the popup. (Brave Origin registration needs the fix, see above.)
4. Phone pairing/sync over the real LAN.

Running: nothing. The dev app (profile dev) created a vault at 15:31 UTC, started sync on port 47821, then exited cleanly
(probably the user's Quit). Ask the user how the window and tray looked. Restart it with `cd app && LOCALPASS_PROFILE=dev bun run tauri dev`.
Verify: scripts/verify

## 2026-12-17
- Branch `cachyos-brave-origin` (not pushed): Brave Origin, e2e harness, PKGBUILD, verify script, notes; then the release
  workflow's `arch` job (see the plan's "Changes" 2026-12-17). The PKGBUILD now builds this repo's committed HEAD; the XPI is optional.
- Local package from 0a701f2: /tmp/claude-1000/s/358905814259/scratchpad/pkg-local/localpass-0.4.0-2-x86_64.pkg.tar.zst
  (ldd clean, contains Brave-Origin, signed XPI d101abb5...). User installs it with `sudo pacman -U`.
- Not yet run on GitHub: the `arch` job (setup-bun, checkout, download-artifact inside the Arch container). The first tag push will tell.
- Local makepkg keeps a bare mirror in packaging/arch/localpass/ (git-ignored); delete it after switching branches.
(Done 2026-12-18, see below.)

## 2026-12-18
- Advisory review (expired 2026-12-16): lockfile fixes for serde_json 1.0.157, snow 0.10.3, curve25519-dalek 5.1.0 and
  five yanked crates; the six exceptions renewed to 2027-01-31; new exception curve25519-dalek 4.1.3 (spake2 only, AVX-512
  code is nightly-only, toolchain is stable). Commit 5072dde.
- PR #8 merged into main (repo is now skiptest66/localpass; origin updated). `bun scripts/release.ts 0.4.1` -> 1a715f8,
  tag v0.4.1 pushed. Release run 50244618000 FAILED at "Sign with Mozilla" (AMO 403: accept the new distribution
  agreement); RPM and Arch jobs were skipped, so NO v0.4.1 release exists. The tag v0.4.1 still points at 1a715f8.
- Owner decision: Firefox is unmaintained (not built, released or CI-tested; code kept). Branch `0.4.1` removes the
  `firefox` release job, XPI steps, the CI Firefox e2e and the PKGBUILD's XPI, and adds "unmaintained" notes.
- Owner rule: every fix goes on branch `0.4.1`; release only when the owner asks. Releasing as 0.4.1 then needs the
  v0.4.1 tag moved (delete + re-tag on GitHub): ask first. The `arch` job has still never run on GitHub.
