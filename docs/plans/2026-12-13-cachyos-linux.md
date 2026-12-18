Status: in progress; see `../../.agents/progress.md`.

# LocalPass on CachyOS (Arch, KDE Plasma 6 / Wayland)

## Context
LocalPass was brought to Linux in Phase 6 on **Fedora + GNOME**. Its only Linux release artifact is an RPM
(`tauri.linux.conf.json` targets `rpm`, `depends: libayatana-appindicator-gtk3`), and the dev notes use
`dnf`. This machine runs CachyOS, which is Arch-based, with KDE Plasma on Wayland. The goal is that the project builds,
passes its checks and runs here, and that it can be installed for daily use with pacman.

What I found on this machine (read-only checks):
- These are already present: the Rust stable toolchain (with the Android targets from
  `rust-toolchain.toml`), bun, node, clang/gcc, Firefox 161, webkit2gtk-4.1 2.54, libsoup3, gtk3,
  librsvg, xdotool (`libxdo.so.4`), openssl, avahi/nss-mdns.
- Tray: `libappindicator3.so.1` is installed, but libayatana is not. The tray crate loads either one at
  runtime, and KDE's `org.kde.StatusNotifierWatcher` is running, so the tray should work without the
  GNOME extension.
- Keyring: `org.freedesktop.secrets` is provided by KDE's `ksecretd`. The `keyring` feature
  (`secret-service` crate, `crates/lp-engine/src/secret.rs`) should work against it, but this is untested.
- The Linux code is distro-neutral: native messaging uses `current_exe()`, and the browser manifest paths are
  XDG paths. Only test fixtures mention `/usr/bin`.
- Gaps:
  - `extension/node_modules` and `tools/passkey-verify/node_modules` are not installed.
  - The new, untracked `scripts/verify` runs `cargo test` without first running
    `cargo build -p lp-broker --examples`, which the broker tests need (CLAUDE.md says so).
  - There is no Arch package. A `tauri build` earlier today left an empty `target/release/bundle/rpm`.

The approach is to set up and check the dev environment first, then add a from-source PKGBUILD. I don't plan to repackage the
Fedora RPM, because its binary is linked against Fedora's sonames (for example libxdo), which Arch doesn't have. App code changes only
if a runtime check on KDE fails.

Per the project rules, a subagent does each coding task (Opus, medium effort, at most two at once). The main session
briefs it, then reads the diff and re-runs the checks. Nothing is committed or pushed unless you ask.

## Steps

### 1. Dev setup and baseline (no code changes)
- `cd extension && bun install`, `cd tools/passkey-verify && bun install`. `app/` is already installed.
- Fix `scripts/verify`: add `step . cargo build -p lp-broker --examples --quiet` before `cargo test`.
- In the background: `cargo build -p lp-broker --examples`, then `scripts/verify`. That runs fmt, clippy `-D warnings`, the Rust
  tests (including the `localpass` crate against the system webkit), and the extension's typecheck and tests.
- Fix any build or test failure specific to this OS, one subagent per failure, using
  systematic-debugging.

### 2. Runtime checks on KDE/Wayland
- `cd app && LOCALPASS_PROFILE=dev bun run tauri dev`. Check that the window opens, that a vault can be created and unlocked, that
  the tray icon and menu (Open/Quit) work, and that close-to-tray works.
- Keyring against ksecretd, run by hand:
  `cargo test -p lp-engine --features keyring --lib secret_service_keeps_one_key_per_profile -- --ignored`.
- Firefox end to end, headless: `cargo build -p lp-broker --examples && cd extension && bun run build --firefox --e2e && bun run e2e/firefox/run.ts`.
- Firefox, assisted with you: `bun run e2e/firefox/assisted.ts` against the dev app. It covers pairing, "Confirm it is you", and the
  panel's Unlock with the window hidden or open. KWin's focus-stealing prevention may behave differently from GNOME's in
  `prompt_window.rs` (the remap logic was tuned on GNOME). Fix it only if a prompt fails to reach the front.

### 3. Arch package (daily use)
- New `packaging/arch/PKGBUILD`, which builds from the repo's tag `v$pkgver`:
  - `makedepends`: rust, bun, clang, pkgconf.
  - `depends`: webkit2gtk-4.1, gtk3, libappindicator-gtk3 (or libayatana-appindicator), xdotool, librsvg.
  - `build()`: `cd app && bun install --frozen-lockfile && bun run build:all && bun run tauri build --no-bundle`.
  - `package()`: installs these files:
    - `/usr/bin/localpass`
    - `/usr/lib/localpass/extension/` (the Chrome folder, the same layout as the RPM resources, so `resource_dir()` finds it)
    - the desktop file from `app/src-tauri/linux/localpass.desktop`
    - icons from `app/src-tauri/icons`
- Firefox: add the signed `localpass-firefox.xpi` from the v0.4.0 GitHub release as a `source=` entry, with its sha256
  from the release's `SHA256SUMS.txt`. It goes in `/usr/lib/localpass/firefox/localpass-firefox.xpi`, where `commands.rs`
  `firefox_addon` looks.
- Check with `makepkg -f` (a build only, no install) and `namcap` if it is available. You run `sudo pacman -U` yourself.
- README "Installing and updating": add a short "Arch-based Linux (CachyOS)" paragraph next to the Fedora one.

### 4. Notes
- Save the approved plan to `docs/plans/2026-12-13-cachyos-linux.md`, with a status line and a row in `docs/plans/README.md`.
- Fill AGENTS.md "Gotchas" with the facts specific to Arch/KDE that the work turns up (tray library, ksecretd, how to run
  verify), and update `.agents/progress.md`.

## Critical files
- `scripts/verify` (adds the examples build)
- `packaging/arch/PKGBUILD` (new)
- `README.md` (install section)
- `app/src-tauri/src/prompt_window.rs`, `crates/lp-engine/src/secret.rs`: only if a step 2 check fails
- `docs/plans/README.md`, `AGENTS.md`, `.agents/progress.md`

## Verification
- `scripts/verify` passes, run in full.
- The headless Firefox e2e (`extension/e2e/firefox/run.ts`) passes on Firefox 161.
- The ignored real-keyring test passes against ksecretd.
- In `tauri dev` on KDE Wayland: the window, tray, lock/unlock and close-to-tray all work.
- In the assisted Firefox run, pairing, fill and unlock prompts reach the front.
- `makepkg -f` produces a `.pkg.tar.zst`. `pacman -Qlp` lists the binary, `/usr/lib/localpass/extension`, the XPI, the
  desktop file and the icons. `ldd` of the packaged binary has no missing libraries. After you install it: the app
  starts from the KDE menu, and Settings → Browser extension writes `~/.mozilla/native-messaging-hosts/app.localpass.host.json`
  pointing at `/usr/bin/localpass`.

## Changes

### 2026-12-13: Brave Origin is the main browser
The user mainly uses Brave (here **Brave Origin**, `brave-origin-bin`: `/usr/bin/brave-origin`, profile
`~/.config/BraveSoftware/Brave-Origin`) rather than Firefox; Firefox should keep working, the focus is Chromium/Brave.
LocalPass only knew regular Brave (`BraveSoftware/Brave-Browser`), so it would never register with it. Added:
- a "Brave Origin" entry in `BROWSERS` (`app/src-tauri/src/native_messaging/linux.rs`) and its tests;
- `BROWSER=brave-origin` in `extension/e2e/harness.ts`; CLAUDE.md's list of Linux `BROWSER=` values.
Checks: headless `e2e/run.ts` and `e2e/passkeys.ts` against Brave Origin; the assisted run (`e2e/assisted.ts`) with
the dev app replaces the Firefox assisted run as the main GUI check.

### 2026-12-17: Arch package in the release workflow
At the user's request, a tag push also builds the Arch package. New `arch` job in `.github/workflows/release.yml`
(`archlinux:base-devel`, generic x86-64, waits for the `firefox` job and adds the signed XPI when there is one; `publish`
checksums and attests it). To make that possible the PKGBUILD now builds the committed HEAD of the repository it lives in
(`git+file://`), the Firefox add-on is optional (`packaging/arch/localpass-firefox.xpi` beside the PKGBUILD), and
`scripts/release.ts` bumps its `pkgver` (and resets `pkgrel`). Checked: the job's steps in a local `archlinux:base-devel`
container (pass, ~21 min), `release.ts --check`, `makepkg --printsrcinfo`, actionlint. Not yet run on GitHub.

### 2026-12-18: v0.4.1 tag, release run failed, Firefox dropped
- Advisory review: lockfile updates fix the advisories for serde_json, snow and curve25519-dalek 5; the remaining
  advisory exceptions were renewed to 2027-01-31, and a new exception covers curve25519-dalek 4.1.3.
- PR #8 merged. Tag v0.4.1 was pushed, but its release run failed at "Sign with Mozilla" (AMO 403, new distribution
  agreement); the RPM and Arch jobs waited for that job and were skipped, so no v0.4.1 release exists.
- The owner dropped Firefox: it is no longer built, signed, released or tested. The `firefox` release job, the steps
  that put the XPI into the RPM and Arch packages, the CI Firefox e2e and the PKGBUILD's optional XPI are removed; the
  Firefox code stays in the repo unmaintained. The Firefox checks under "Verification" no longer apply.
- Further fixes go on branch `0.4.1`; a release is made only when the owner asks.
