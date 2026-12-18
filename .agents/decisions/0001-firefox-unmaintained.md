# 0001: Firefox is unmaintained; releases and CI do not build it
Date: 2026-12-18 · Status: accepted

Context: The v0.4.1 release run failed at "Sign with Mozilla" (AMO 403 until a new distribution agreement is accepted), and the RPM and Arch jobs waited for that job, so no release was made. The owner uses Brave Origin; Firefox is slow on their machine.
Decision: No Firefox job in `release.yml`, no XPI in the RPM or Arch package, no Firefox e2e in CI. The Firefox code (extension `__FIREFOX__` paths, `manifest-firefox.ts`, `e2e/firefox/`, the app's Firefox native-messaging manifest and Settings section) stays in the repo, unmaintained and untested. v0.4.0's signed `.xpi` was the last.
Why: Don't re-add the signing job or count Firefox e2e as a required check, and don't delete the Firefox code either: the owner chose "stop building, keep the code".
Revisit when: the owner wants Firefox back (then accept the AMO agreement and restore the job from git history before 760db42), or asks to remove the Firefox code.
