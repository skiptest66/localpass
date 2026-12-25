// When the master password is needed instead of the fingerprint (issue #4), on a real system image:
// after the screen was locked (only with "require after OS lock" on) and after a restart of the
// phone, in the app and for a passkey request from Chrome.
//
//   cd app/src-tauri/gen/android && ./gradlew.bat :app:assembleX86_64Debug -x rustBuildX86_64Debug
//   (start AVD lp_api37, with Chrome, PIN 1234 and a fingerprint enrolled, and unlock it)
//   cd extension && bun run e2e/android-unlock-policy.ts [path\to\app-x86_64-debug.apk]
//   (LP_SKIP_INSTALL=1 reuses the installed build)
//
// Emulator only: it turns the screen off and on, types the PIN and RESTARTS the device. What the
// app allows is read from `app_info` through its web view; the system sheets and the password
// dialog are driven with uiautomator. The setting is off again at the end, and the provider
// settings and port mappings are restored.

import { resolve } from "node:path";
import puppeteer, { type Browser } from "puppeteer-core";
import { adb, find, key, labels, requireEmulator, restoreAndroidState, screen, shell, sleep, tap, tapNode, type, waitFor } from "./adb";
import { MASTER_PASSWORD, PACKAGE, PROVIDER, connectToApp } from "./android";
import { startRelyingParty } from "./rp";

requireEmulator();

const CHROME = "com.android.chrome";
const MAIN = `${PACKAGE}/app.localpass.MainActivity`;
const PIN = "1234";
const APK = resolve(import.meta.dir, "../../app/src-tauri/gen/android/app/build/outputs/apk/x86_64/debug/app-x86_64-debug.apk");

let failures = 0;
const check = (name: string, ok: boolean, detail = "") => {
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? ` (${detail})` : ""}`);
  if (!ok) failures++;
};

const rp = startRelyingParty();
const port = new URL(rp.origin).port;
let browser: Browser | undefined;
let app: Awaited<ReturnType<typeof connectToApp>> | undefined;
let settingTouched = false;

/**
 * Calls the app with it in front (Android freezes a background web view). The web view reloads
 * after a lock and is gone after a restart, so a failed call reconnects and tries again; every
 * command used here can safely run twice.
 */
const invoke = async (command: string, args: object = {}): Promise<any> => {
  for (let attempt = 1; ; attempt++) {
    try {
      shell("am", "start", "-n", MAIN);
      await sleep(900);
      app ??= await connectToApp();
      return await app.invoke(command, args);
    } catch (e) {
      if (attempt === 5) throw e;
      await app?.browser.disconnect().catch(() => {});
      app = undefined;
      await sleep(2000);
    }
  }
};
const setRequireAfterLock = (on: boolean) => invoke("set_unlock_policy", { requireAfterOsLock: on, memoryOnly: false, password: on ? null : MASTER_PASSWORD });
/** Unlocks with the master password, then closes the fingerprint prompt the app's unlock screen may have opened by itself. */
const unlock = async () => {
  await invoke("unlock", { password: MASTER_PASSWORD });
  await sleep(1500);
  if (find(/^Use master password$/)) {
    key("KEYCODE_BACK");
    await sleep(1000);
  }
};
/** The vault is locked, and the fingerprint is allowed (`reason` null) or refused for `reason`. */
const checkLocked = async (name: string, reason: string | null) => {
  const { status, quickUnlock } = await invoke("app_info");
  const ok = status === "locked" && quickUnlock.enabled && quickUnlock.allowedNow === (reason === null) && quickUnlock.passwordReason === reason;
  check(name, ok, JSON.stringify({ status, ...quickUnlock }));
};

const keyguardShowing = () => {
  const showing = /KeyguardServiceDelegate[\s\S]*?\bshowing=(true|false)/.exec(shell("dumpsys", "window", "policy"))?.[1];
  if (!showing) throw new Error("dumpsys window policy does not say whether the lock screen is showing");
  return showing === "true";
};
/** Wakes the screen and enters the PIN if the lock screen is there. Three tries: Android makes one wait after five wrong PINs. */
const passLockScreen = async () => {
  for (let i = 0; i < 3; i++) {
    key("KEYCODE_WAKEUP");
    await sleep(1500);
    if (!keyguardShowing()) return;
    shell("wm", "dismiss-keyguard"); // brings up the PIN pad
    await sleep(2000);
    if (!keyguardShowing()) return;
    type(PIN);
    key("KEYCODE_ENTER");
    for (let j = 0; j < 10; j++) {
      await sleep(700);
      if (!keyguardShowing()) return;
    }
  }
  throw new Error("the lock screen did not go away after entering the PIN");
};
const screenOffAndOn = async () => {
  key("KEYCODE_SLEEP");
  await sleep(4000);
  if (!keyguardShowing()) throw new Error("turning the screen off did not lock the phone");
  await passLockScreen();
};
/** The first start after an install or a restart is slow: let it finish, and close an "isn't responding" box. */
const settleApp = async () => {
  await sleep(8000);
  const wait = find(/^Wait$/);
  if (wait) tapNode(wait);
  await invoke("app_info");
  await sleep(5000);
};

try {
  // ---- set up: an open vault, fingerprint unlock on, the setting off ----
  await passLockScreen();
  const apk = process.argv[2] ?? APK;
  if (process.env.LP_SKIP_INSTALL !== "1") check("the app installs", adb("install", "-r", apk).includes("Success"), apk);
  shell("pm", "grant", PACKAGE, "android.permission.ACCESS_LOCAL_NETWORK");
  shell("settings", "put", "secure", "credential_service", PROVIDER);
  shell("settings", "put", "secure", "credential_service_primary", PROVIDER);
  adb("reverse", `tcp:${port}`, `tcp:${port}`);
  shell("am", "force-stop", CHROME);
  shell("am", "force-stop", "com.android.credentialmanager");
  key("KEYCODE_HOME");
  shell("am", "start", "-W", "-n", MAIN);
  await settleApp();
  if ((await invoke("app_info")).status === "noVault") await invoke("create_vault", { password: MASTER_PASSWORD, deviceName: "Test phone" });
  await invoke("lock"); // `unlock` does nothing in an open vault, and this boot needs a master-password unlock on record
  await unlock();
  if (!(await invoke("app_info")).quickUnlock.enabled) {
    const enabling = app!.invoke("quick_unlock_enable", { password: MASTER_PASSWORD }).catch((e) => console.error("quick_unlock_enable:", String(e)));
    await waitFor("Turn on fingerprint unlock", 15000);
    await sleep(800);
    adb("emu", "finger", "touch", "1");
    await enabling;
  }
  check("fingerprint unlock is on", (await invoke("app_info")).quickUnlock.enabled);
  settingTouched = true;
  await setRequireAfterLock(false);

  // ---- Chrome: a passkey to sign in with later ----
  shell("am", "start", "-a", "android.intent.action.VIEW", "-d", `${rp.origin}/`, "-n", `${CHROME}/com.google.android.apps.chrome.Main`);
  await sleep(3000);
  adb("forward", "tcp:9444", "localabstract:chrome_devtools_remote");
  for (let i = 0; i < 20 && !browser; i++) {
    try {
      browser = await puppeteer.connect({ browserURL: "http://127.0.0.1:9444", defaultViewport: null });
    } catch {
      await sleep(1000);
    }
  }
  if (!browser) throw new Error("could not reach Chrome's DevTools");
  const page = (await browser.pages()).find((p) => p.url().startsWith(rp.origin));
  if (!page) throw new Error("Chrome did not open the test site");
  /** A fresh page (the status text resets) with Chrome in front, then a click on `button`. */
  const click = async (button: string) => {
    shell("am", "start", "-n", `${CHROME}/com.google.android.apps.chrome.Main`);
    await sleep(700);
    const nag = find("No thanks");
    if (nag) tapNode(nag);
    await page.bringToFront();
    await page.reload();
    await sleep(500);
    await page.click(button);
  };
  /** Waits for the page to report an outcome, and returns it. */
  const outcome = async () => {
    let text = "idle";
    for (let i = 0; i < 60 && text === "idle"; i++) {
      await sleep(500);
      text = await page.$eval("#status", (el) => el.textContent ?? "");
    }
    return text;
  };

  await click("#register");
  await waitFor(/Create passkey to sign in/);
  await tap("Continue");
  // A passkey left in the vault by an earlier run: LocalPass asks before replacing it.
  if ((await waitFor(/^Create a passkey for |^Replace your passkey\?$/)).text === "Replace your passkey?") await tap(/^Replace$/i);
  const prompt = /^(Create a|Replace your) passkey for /;
  await waitFor(prompt);
  // The sensor may start listening after the prompt appears: touch again while it is still there.
  for (let i = 0; i < 8 && find(prompt); i++) {
    await sleep(1200);
    adb("emu", "finger", "touch", "1");
    await sleep(4000);
  }
  const registered = await outcome();
  check("a passkey is registered from Chrome", registered === "registered", registered);

  // ---- 1. setting off: a locked screen locks the vault, the fingerprint still opens it ----
  await unlock();
  await screenOffAndOn();
  await checkLocked("setting off: after the screen lock the vault is locked and the fingerprint is allowed", null);

  // ---- 2. setting on: the master password is needed, also for a passkey request ----
  await unlock();
  await setRequireAfterLock(true);
  await screenOffAndOn();
  await checkLocked("setting on: after the screen lock the master password is needed", "osLock");
  await click("#signin");
  await waitFor(/Unlock sign-in options/);
  await tap("Continue");
  await waitFor(/^Enter your master password|^Use master password$/);
  await sleep(1500); // a fingerprint prompt next to the dialog would be there by now
  const dialog = screen();
  const dialogText = labels(dialog).join(" | ");
  check("a passkey request asks for the master password and says why", !!find("Enter your master password: the screen was locked.", dialog), dialogText);
  check("and shows no fingerprint prompt", !find(/^Use master password$|^Fingerprint sensor$/, dialog), dialogText);
  const field = dialog.find((n) => n.cls.endsWith("EditText"));
  if (!field) throw new Error("the password dialog has no password field");
  tapNode(field);
  await sleep(500);
  type(MASTER_PASSWORD);
  key("KEYCODE_BACK"); // close the keyboard
  await sleep(500);
  await tap(/^unlock$/i);
  await waitFor(/Use your saved passkey/, 25000);
  await tap("Continue");
  const signedIn = await outcome();
  check("with the master password the sign-in completes", signedIn === "signed-in", signedIn);

  // ---- 3. that password unlock allows the fingerprint again ----
  await invoke("lock");
  await checkLocked("after the master password the fingerprint is allowed again", null);

  // ---- 4. a restart of the phone ----
  await browser.disconnect().catch(() => {});
  browser = undefined;
  await app?.browser.disconnect().catch(() => {});
  app = undefined;
  adb("reboot");
  // The device still answers for a moment: wait until it has been away, then until it is up.
  const start = Date.now();
  for (let away = false, up = false; !(away && up); ) {
    if (Date.now() - start > 300000) throw new Error("the emulator did not come back after the restart");
    await sleep(1000);
    try {
      up = shell("getprop", "sys.boot_completed") === "1";
    } catch {
      up = false;
    }
    if (!up) away = true;
  }
  // The app can start only once the PIN has unlocked the user's storage.
  for (let attempt = 1; ; attempt++) {
    await sleep(5000);
    await passLockScreen();
    try {
      shell("am", "start", "-W", "-n", MAIN);
      break;
    } catch (e) {
      if (attempt === 12) throw e;
    }
  }
  await settleApp();
  await checkLocked("after a restart of the phone the master password is needed", "boot");
  await unlock();
  await invoke("lock");
  await checkLocked("after the master password the fingerprint is allowed again in this boot", null);
} catch (e) {
  console.error(e);
  failures++;
  try {
    console.error("screen:", labels().slice(0, 20).join(" | "));
  } catch {} // the device may be away
} finally {
  if (settingTouched) {
    try {
      await passLockScreen();
      await unlock();
      await setRequireAfterLock(false);
      check("the setting is off again", (await invoke("unlock_policy")).requireAfterOsLock === false);
    } catch (e) {
      console.error("could not turn the setting off again:", String(e));
      failures++;
    }
  }
  await browser?.disconnect().catch(() => {});
  await app?.browser.disconnect().catch(() => {});
  try {
    shell("am", "force-stop", CHROME);
    key("KEYCODE_HOME");
    restoreAndroidState();
  } catch (e) {
    console.error(String(e));
    failures++;
  }
  rp.stop();
}

if (failures) {
  console.error(`${failures} check(s) failed`);
  process.exit(1);
}
console.log("the unlock policy works on Android: after a screen lock (when set) and after a restart only the master password unlocks");
process.exit(0);
