# localpass

<!-- Keep under ~100 lines. Write only what an agent can't learn from the code itself. -->

## What this is
<!-- 1–2 lines: purpose, who uses it, data size (e.g. "orders fact ~1.2e8 rows, ClickHouse"). -->

## Commands
- Verify (run before saying done): `scripts/verify`
- Rust test one: `cargo test -p <crate> <name>`
- Dev (in `app/`): `bun run dev`
- JS test (in `extension/`): `bun run test` (add the file path to run one)

## Map
<!-- Pointers, not descriptions. e.g. `api/src/routes/` HTTP handlers (logic lives here) -->

## Rules for this repo
<!-- Only what differs from the global rules. -->

## Gotchas
<!-- Non-obvious traps, each linked to .agents/decisions/NNNN-*.md -->
- Linux dev host since 2026-12-13 is CachyOS (Arch-based, KDE Plasma 6 on Wayland). The Fedora + GNOME notes in `docs/handoff-phase6-linux.md` still describe the RPM release path.
- Tray: Arch's `libappindicator` (provides libappindicator-gtk3) is enough; the tray library is loaded at runtime and KDE has a StatusNotifierWatcher, so no GNOME extension is needed.
- Keyring: KDE's `ksecretd` provides `org.freedesktop.secrets`; `cargo test -p lp-engine --features keyring --lib secret_service_keeps_one_key_per_profile -- --ignored` passes against it.
- Arch package: `packaging/arch/PKGBUILD` builds the committed HEAD of the repository it lives in (`git+file://`, uncommitted changes are left out) and needs bun on PATH (not an Arch package). The Firefox add-on is optional: `package()` installs `packaging/arch/localpass-firefox.xpi` when it is there. `pkgver` is bumped by `scripts/release.ts`; the release workflow's `arch` job builds it in `archlinux:base-devel` (generic x86-64) and puts `localpass-<version>-1-x86_64.pkg.tar.zst` in the draft release. Cold build about 30 minutes. `options=(!lto)` because makepkg's `-flto` C objects (ring, SQLite) do not link into the Rust binary. CachyOS's `RUSTFLAGS` has `target-cpu=native`, so a local build is for this machine only.
- The headless Firefox e2e (`extension/e2e/firefox/run.ts`) passes with Firefox 161 here.
