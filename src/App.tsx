import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "./api";
import { useStatus } from "./lib/useStatus";
import { CreateVault } from "./screens/CreateVault";
import { LockScreen } from "./screens/LockScreen";
import { Vault } from "./screens/Vault";

export default function App() {
  const [status, setStatus] = useStatus();
  const [autoLockedAfter, setAutoLockedAfter] = useState<number | null>(null);
  const wasUnlocked = useRef(false);
  const manualLock = useRef(false);

  // Notice when the backend locked the vault on its own (idle timeout).
  useEffect(() => {
    if (!status) return;
    if (status.unlocked) {
      wasUnlocked.current = true;
      manualLock.current = false;
      setAutoLockedAfter(null);
    } else if (wasUnlocked.current) {
      wasUnlocked.current = false;
      if (!manualLock.current) setAutoLockedAfter(status.autoLockMinutes);
    }
  }, [status]);

  const lock = useCallback(() => {
    manualLock.current = true;
    api.lock().then(setStatus).catch(() => {});
  }, [setStatus]);

  if (!status) return <div className="screentone h-full" aria-busy="true" />;
  if (!status.vaultExists) return <CreateVault onCreated={setStatus} />;
  if (!status.unlocked) return <LockScreen onUnlocked={setStatus} autoLockedAfter={autoLockedAfter} />;
  // The Vault subtree (and every decrypted value in it) unmounts on lock.
  return <Vault status={status} setStatus={setStatus} onLock={lock} />;
}
