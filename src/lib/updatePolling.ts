export const POLL_INTERVAL_MS = 30 * 60_000;
export const FOCUS_THROTTLE_MS = 5 * 60_000;

/** Con la app abierta busca actualizaciones cada `POLL_INTERVAL_MS` y al volver a ella (como mucho una vez cada `FOCUS_THROTTLE_MS`). */
export function pollWhileOpen(poll: () => void, now: () => number = Date.now) {
  let last = now();
  const onReturn = () => {
    if (now() - last < FOCUS_THROTTLE_MS) return;
    last = now();
    poll();
  };
  const onVisibility = () => {
    if (document.visibilityState === "visible") onReturn();
  };
  const timer = setInterval(poll, POLL_INTERVAL_MS);
  window.addEventListener("focus", onReturn);
  document.addEventListener("visibilitychange", onVisibility);
  return () => {
    clearInterval(timer);
    window.removeEventListener("focus", onReturn);
    document.removeEventListener("visibilitychange", onVisibility);
  };
}
