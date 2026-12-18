# 0002: When quick unlock needs the master password first
Date: 2026-12-18 · Status: accepted

Context: issue #4 asks for the master password after a reboot and, as an option, after an OS lock. LocalPass
cannot watch for either while it is not running. Windows Fast Startup makes "Shut down" not a new boot.
Decision: the rule lives in the engine (`crates/lp-engine/src/unlock_policy.rs`), and every quick-unlock path is
checked there. On Windows the boot id is the boot counter plus the logon-session LUID, so a new sign-in counts as a
boot. With "Require master password after OS lock" on, every engine start assumes an unseen OS lock. Turning a
setting off needs a `PasswordGrant`. The state is local store meta and is never synced. Hidden devices (#5) are
local meta too, never an op.
Why: dropping the logon LUID, or the "assume a lock at start", reopens the issue's main threat (Windows Hello PIN
right after a shutdown, or after a lock nobody saw). Moving the check into a front end misses the broker or the
Android provider.
Revisit when: an OS offers a reliable boot or lock signal readable after the fact, or the owner accepts weaker
rules for convenience (e.g. too many password prompts on Android).
