import { useEffect, useRef, useState } from "react";
import { Fingerprint, KeyRound, Lock } from "lucide-react";
import { api, errorText, type AppInfo, type PasswordReason, type UnlockWaiting } from "../lib/api";
import { waitingText } from "../lib/broker";
import { Button, Card, ErrorText, FormatNotice, PasswordInput } from "../components/ui";

/** Why the master password is needed now (issue #4); phone wording on Android. */
function reasonText(reason: PasswordReason, phone: boolean): string {
  switch (reason) {
    case "boot":
      return `Enter your master password: the ${phone ? "phone" : "computer"} restarted.`;
    case "osLock":
      return phone ? "Enter your master password: the screen was locked." : "Enter your master password: the computer was locked.";
    case "manual":
      return "Enter your master password: you locked with a password requirement.";
    case "appRestart":
      return "Enter your master password: LocalPass was restarted.";
  }
}

export function Unlock({ info, onUnlocked }: { info: AppInfo; onUnlocked: () => void }) {
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // Re-read when quick unlock is refused: an OS lock or "Lock and require password" may have
  // come after `info` was read, without a status change to refresh it.
  const [quick, setQuick] = useState(info.quickUnlock);
  useEffect(() => setQuick(info.quickUnlock), [info.quickUnlock]);
  const offerQuick = quick.enabled && quick.allowedNow;
  // Set once Windows Hello has been offered by itself (or is being offered).
  const triedQuick = useRef(false);
  // The browser waiting for this unlock, if one asked for it. The screen asks on mount and also
  // listens; whichever answer is newer (higher version) wins, so an event that came before the
  // screen was listening is not lost and a slow first answer does not undo a newer event.
  const [waiting, setWaiting] = useState<UnlockWaiting>({ version: -1, name: null, what: null });
  useEffect(() => {
    const take = (next: UnlockWaiting) => setWaiting((current) => (next.version > current.version ? next : current));
    const onWaiting = (e: Event) => take((e as CustomEvent<UnlockWaiting>).detail);
    window.addEventListener("lp-unlock-waiting", onWaiting);
    api.brokerUnlockWaiting().then(take).catch(() => {});
    return () => window.removeEventListener("lp-unlock-waiting", onWaiting);
  }, []);

  // A browser waits for this unlock: Cancel (or Esc) ends its request and keeps the vault locked.
  // The app then sends an `unlockWaiting` event without it, which hides the notice and the button.
  const waitingFor = waitingText(waiting);
  const cancelWaiting = () => {
    api.brokerUnlockCancel().catch(() => {});
  };
  useEffect(() => {
    if (!waitingFor) return;
    // Bubble phase: an open dialog takes Esc first (capture phase, see components/ui.tsx).
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      e.preventDefault();
      cancelWaiting();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [waitingFor]);

  const unlock = async () => {
    setBusy(true);
    setError(null);
    try {
      await api.unlock(password);
      setPassword("");
      onUnlocked();
    } catch (e) {
      setError(errorText(e));
      setBusy(false);
    }
  };

  // `auto`: Hello is offered by itself when the screen appears, not because the user pressed the
  // button. The app refuses that ("hidden") while its window is not on screen: then it is running
  // in the tray for a browser or Windows (a passkey request, say) whose own request owns the
  // Hello prompt, and a prompt from here would be a second one. Returns false if refused.
  const unlockQuick = async (auto = false) => {
    setError(null);
    try {
      await api.unlockQuick(auto);
      onUnlocked();
    } catch (e) {
      if (errorText(e) === "hidden") return false;
      if (errorText(e).startsWith("enter your master password")) {
        // The master password is required now: hide quick unlock and say why.
        api.appInfo().then((i) => setQuick(i.quickUnlock)).catch(() => {});
        return true;
      }
      // "cancelled" means the user backed out of the prompt: just show the password field.
      if (errorText(e) !== "cancelled") setError(errorText(e));
    }
    return true;
  };

  useEffect(() => {
    // Offer Windows Hello right away when it's set up and the window is on screen. If the
    // window is hidden, wait for the user to open it.
    if (!offerQuick) return;
    const offer = () => {
      if (triedQuick.current) return;
      triedQuick.current = true;
      unlockQuick(true).then((asked) => {
        if (!asked) triedQuick.current = false;
      });
    };
    window.addEventListener("lp-window-shown", offer);
    offer();
    return () => window.removeEventListener("lp-window-shown", offer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [offerQuick]);

  return (
    <div className="flex min-h-full items-center justify-center p-4">
      <Card className="w-full max-w-sm p-6">
        <div className="mb-6 space-y-2 text-center">
          <div className="mx-auto flex size-12 items-center justify-center rounded-2xl bg-indigo-600 text-white">
            <Lock className="size-6" />
          </div>
          <h1 className="text-xl font-semibold">Unlock LocalPass</h1>
          {info.deviceName && <p className="text-sm text-slate-500 dark:text-slate-400">{info.deviceName}</p>}
          <FormatNotice migrationRequired={info.migrationRequired} unsupportedFormat={info.unsupportedFormat} />
        </div>
        {waitingFor && (
          <p role="status" className="mb-4 rounded-lg bg-indigo-50 px-3 py-2 text-center text-sm text-indigo-900 dark:bg-indigo-950 dark:text-indigo-100">
            {waitingFor}
          </p>
        )}
        {quick.enabled && quick.passwordReason && (
          <p role="status" className="mb-4 text-center text-sm text-slate-600 dark:text-slate-300">
            {reasonText(quick.passwordReason, info.platform === "android")}
          </p>
        )}
        <form
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (password) unlock();
          }}
        >
          <PasswordInput placeholder="Master password" aria-label="Master password" value={password} onChange={(e) => setPassword(e.target.value)} autoFocus />
          <ErrorText>{error}</ErrorText>
          <Button type="submit" variant="primary" className="w-full" disabled={!password} busy={busy}>
            <KeyRound className="size-4" /> Unlock
          </Button>
          {offerQuick && (
            <Button type="button" className="w-full" onClick={() => unlockQuick()}>
              <Fingerprint className="size-4" /> {quick.kind === "windowsHello" ? "Use Windows Hello" : "Use biometrics"}
            </Button>
          )}
          {waitingFor && (
            <Button type="button" className="w-full" onClick={cancelWaiting}>
              Cancel
            </Button>
          )}
        </form>
        <p className="mt-6 text-center text-xs text-slate-500 dark:text-slate-400">Sync keeps running while LocalPass is locked.</p>
      </Card>
    </div>
  );
}
