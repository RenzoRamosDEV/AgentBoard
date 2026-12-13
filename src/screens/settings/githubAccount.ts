import type { DeviceCode, GithubAccount } from "../../lib/api";

/** Errores que la sección muestra con su propio texto; el resto es `unexpected`. */
export type AccountError = "expired" | "denied" | "offline" | "keychain" | "unexpected";

export type AccountState =
  | { kind: "disconnected" }
  | { kind: "waiting"; code: DeviceCode }
  | { kind: "connected"; login: string }
  | { kind: "error"; error: AccountError };

export type AccountEvent =
  | { type: "loaded"; account: GithubAccount | null }
  | { type: "code"; code: DeviceCode }
  | { type: "connected"; account: GithubAccount }
  | { type: "failed"; error: string }
  | { type: "disconnected" };

const SHOWN: readonly string[] = ["expired", "denied", "offline", "keychain"];

export function accountReducer(state: AccountState, event: AccountEvent): AccountState {
  switch (event.type) {
    case "loaded":
      return event.account ? { kind: "connected", login: event.account.login } : { kind: "disconnected" };
    case "code":
      return { kind: "waiting", code: event.code };
    case "disconnected":
      return { kind: "disconnected" };
    case "connected":
    case "failed":
      // Solo la espera en curso termina el inicio de sesión: un resultado tardío se ignora.
      if (state.kind !== "waiting") return state;
      if (event.type === "connected") return { kind: "connected", login: event.account.login };
      if (event.error === "cancelled") return { kind: "disconnected" };
      return { kind: "error", error: (SHOWN.includes(event.error) ? event.error : "unexpected") as AccountError };
  }
}

/** `mm:ss` hasta la caducidad; nunca negativo. */
export function formatCountdown(ms: number): string {
  const total = Math.floor(Math.max(0, ms) / 1000);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(Math.floor(total / 60))}:${pad(total % 60)}`;
}
