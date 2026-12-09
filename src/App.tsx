// Milestone 2 placeholder: shows live backend status. The real UI lands in Milestone 3.
import { useEffect, useState } from "react";
import { api, isApiError, type Status } from "./api";

export default function App() {
  const [status, setStatus] = useState<Status | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const tick = () =>
      api
        .status()
        .then((s) => {
          setStatus(s);
          setError(null);
        })
        .catch((e) => setError(isApiError(e) ? e.message : String(e)));
    tick();
    const id = setInterval(tick, 1000);
    return () => clearInterval(id);
  }, []);

  return (
    <main style={{ fontFamily: "system-ui", padding: 24 }}>
      <h1>欲しい Hoshii</h1>
      <p>Backend status (UI arrives in Milestone 3):</p>
      <pre>{error ?? JSON.stringify(status, null, 2)}</pre>
    </main>
  );
}
