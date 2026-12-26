# Changelog

All notable changes to LocalPass. Generated from commit messages (Conventional Commits) by git-cliff.

## 0.4.1 - 2026-12-26

### Added
- **linux:** Register the browser helper with Brave Origin
- Master password for sensitive actions and after boot/OS lock; cancel browser unlock; hide stale devices
- **security:** Keep secret fields sealed in memory while unlocked
- **security:** Wrap the in-memory sealing keys with CryptProtectMemory
- **security:** Keep the vault key wrapped in memory while unlocked
- **security:** Keep no secret values in an open recovery or join review
- **security:** Wipe secret copies on the broker, helper and app paths
- **security:** Keep the app's memory out of crash dumps in release builds
- **security:** Reload the app's page when the vault locks


### Documentation
- **agents:** Update progress and record the Firefox decision
- **agents:** Close the 0.4.1 release work until more fixes land
- **agents:** Record the 0.4.1 fixes commit and CI result
- Say what is protected in memory and in crash dumps
- **agents:** Record the Windows device checks for 0.4.1
- Approve the plan to finish and release 0.4.1
- Record the 0.4.1 device checks and close its plans
- **agents:** Record the failed Arch release job and what is next
- **agents:** Correct the state of PR #9


### Fixed
- **unlock:** Keep unlock policy across crashed recoveries and failed writes
- **security:** Wipe secrets left in memory after unlock and lock
- **security:** Retry ops whose sealing failed and wipe leftover plaintext
- **deps:** Update tao to 0.37.3 for RUSTSEC-2026-0717
- **app:** Leave autostart alone in a LOCALPASS_PROFILE instance
- **sync:** An old pairing attempt no longer closes a newer invite
- **sync:** End a pairing attempt when its invite is cancelled or replaced
- **app:** Keep the Windows Hello dialog in front and close it when it no longer applies
- **app:** Say what a new master or backup password needs


### Maintenance
- **e2e:** Run the Chromium end-to-end checks against Brave Origin
- **arch:** Add a PKGBUILD for Arch-based Linux
- Add scripts/verify, agent notes and the CachyOS plan
- **release:** Build the Arch package on every release tag
- **release:** Stop building and releasing the Firefox add-on
- **engine:** Keep sync off between the concurrent edits in snapshot tests
- **engine:** Wait for running sync sessions when a device goes offline
- **android:** Check the unlock policy on the emulator
- **release:** Make the Arch package job run to the end


### Other
- Merge pull request #8 from skiptest66/cachyos-brave-origin

CachyOS / Arch support, Brave Origin and an Arch release package
- Merge pull request #9 from skiptest66/0.4.1

0.4.1: stricter unlock rules, secrets sealed in memory, pairing and Windows Hello fixes
- Merge pull request #11 from skiptest66/0.4.1

ci(release): make the Arch package job run to the end


### Security
- Update serde_json, snow and curve25519-dalek; review advisory exceptions


## 0.4.0 - 2026-11-28

### Added
- **recovery:** Commands, app reactions and CLI (9.2 task 3c-1)
- **recovery:** Vault recovery screens (9.2 task 3c-2)


### Documentation
- Record v0.3.0 release and artifact verification
- Clarify the v0.4.0 release decision


### Fixed
- **app:** Lock on screen lock and sleep, clear own clipboard, atomic forget (9.3a)


### Maintenance
- **deps:** Update extension dev tooling for advisories
- **e2e:** Vault recovery in the running app (9.2 task 3d)
- **e2e:** Close the panel reliably in run.ts 5b; handoff for a new session
- **e2e:** Wait for the closed panel in passkeys.ts step 2
- Verify passkey sign-ins before and after vault replacement (9.8)
- **e2e:** Update harnesses for protocol 2 and save the real browser keys (9.8)
- Prepare v0.4.0 (9.8)
- **e2e:** Fix the Windows browser disconnect check
- **windows:** Compare canonical ACL descriptors


### Other
- Merge pull request #3 from testapp00001/phase9/audit-remediation

Phase 9 audit remediation and LocalPass 0.4.0


### Security
- Checkpoint initial audit fixes and Windows handoff
- Vault format 2, authenticated sync and lossless backup v2
- Vault recovery on the initiating device (9.2 task 3a)
- Survivor review and import after a recovery (9.2 task 3b)
- Bind broker approvals to their request and session (9.3b)
- Broker protocol v2 with Noise transport, Rust side (9.3c-1)
- Extension and pairing screens on broker protocol v2 (9.3c-2)
- Bind the popup's fill to the page's own document (9.4a)
- Remembered fills per site, no save check before consent (9.4b-1)
- Keep waiting saves in a queue, capture real submits only (9.4b-2)
- No early passkey fallback, hosts keep their right end (9.4c)
- Isolate Android autofill forms (9.5a)
- Harden Android clipboard, screen lock and backup (9.5)
- Bound imports and protect sensitive file writes (9.6)
- Redact routine logs (9.6)
- Bound LAN discovery and outbound sync (9.6)
- Minimize app secret exposure and bind file selections (9.7)
- Count the genesis record in pairing proofs (9.8)
- **deps:** Update cookie and url to patched releases


## 0.3.0 - 2026-11-15

### Added
- **extension:** Firefox decision window closes with Esc and on a click outside
- **app:** Secure notes stay hidden until shown
- **app:** Read a 2FA setup QR from a picture on desktop
- Find duplicate logins and move the extra copies to trash
- Use Firefox toolbar picker and retire file storage
- Unify browser panels and improve Linux integration


### Documentation
- Phase 7 plan, handoff and the agent and plan-history rules
- Record the Windows checks of 7.1 and 7.4 and set up passkeys at the PC itself


### Fixed
- **ci:** Locate broker helper with newer Cargo layouts
- **ci:** Isolate extension test files
- **ci:** Support Windows helper paths and deadline assertions


### Maintenance
- Faster Rust builds, no debug info for dependencies and only the shipped Android ABIs
- Link with rust-lld.exe on Windows


### Other
- Merge pull request #1 from testapp00001/phase7

Bring Phase 7 vault tools and Phase 8 browser experience into main


## 0.2.2 - 2026-10-31

### Added
- Run LocalPass on Fedora Linux
- **extension:** Firefox build, CI and release jobs for Fedora


### Documentation
- Note the v0.2.1 draft release in the Phase 6 handoff


### Fixed
- **app:** Keep the master-password check code off Windows and Android where unused
- **app:** Follow the app theme in native controls, so dark selects are readable on Linux


### Maintenance
- Use the sdkmanager name of the Android 37 platform


## 0.2.0 - 2026-10-25

### Maintenance
- Release 0.2.0 builds, uninstall cleanup and installer smoke test (Phase 5.4-5.5)
- GitHub Actions CI and release workflow, changelog and Releases link
- Check files out with LF line endings
- Run every test binary and print the runner OS version
- Run the passkey-plugin tests only where Windows implements the API
- Put each changelog entry on its own line


### Other
- Shared core, sync, extension, passkeys, Android and Windows providers, Phase 5 hardening


