# Progress (updated 2026-12-18)
Goal: LocalPass works on this CachyOS machine (Arch, KDE Plasma 6 Wayland, main browser Brave Origin) and ships an Arch package.
Plan: docs/plans/2026-12-13-cachyos-linux.md (done; "Changes" 2026-12-17 and 2026-12-18)
Done this session:
- Brave Origin support + e2e (145d8f0, 2b1612d), Arch PKGBUILD (0fe9c3d), verify/notes (0a701f2), release `arch` job (77aadda).
- Advisory review: serde_json/snow/curve25519-dalek 5 lockfile fixes, exceptions renewed to 2027-01-31, new
  curve25519-dalek 4.1.3 exception (5072dde). PR #8 merged (6a5fdc5).
- `release.ts 0.4.1` (1a715f8), tag v0.4.1 pushed; release run 50244618000 FAILED at Mozilla signing (AMO 403),
  RPM/Arch skipped, so NO v0.4.1 release exists. Repo is now github.com/skiptest66/localpass (origin updated).
- Firefox dropped from release and CI, code kept, docs say unmaintained (760db42 on branch `0.4.1`; draft PR #9).
Release work: CLOSED 2026-12-18 (owner). 0.4.1 is still in development: more work goes into it before any release.
Do not prepare, tag or chase a release until the owner asks again.
Open: draft PR #9 (`0.4.1` -> main) stays a draft collecting the 0.4.1 work.
Next step: wait for the owner's next 0.4.1 task.
Rules from the owner:
- Every fix goes on branch `0.4.1`. Tag/release ONLY when the owner asks. Releasing as 0.4.1 means deleting the
  pushed v0.4.1 tag (points at 1a715f8) and re-tagging the new commit: confirm with the owner first.
- Firefox is unmaintained (.agents/decisions/0001-firefox-unmaintained.md).
Waiting on: owner (next 0.4.1 task); owner may delete the unused AMO_JWT_* repo secrets.
Not yet run anywhere on GitHub: the release `arch` job (first real run is the next tag push).
Local install package (Brave Origin fix, v0.4.0 version string):
  /tmp/claude-1000/s/358905814259/scratchpad/pkg-local/localpass-0.4.0-2-x86_64.pkg.tar.zst (owner runs `sudo pacman -U`).
Owner's manual checks still open: install the package and use it from the KDE menu with Brave Origin; phone pairing/sync over LAN.
Gotcha: local makepkg keeps a mirror in packaging/arch/localpass/ (git-ignored); delete it after switching branches.
Verify: scripts/verify
