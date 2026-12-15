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
  | { type: "startFailed"; error: string }
  | { type: "disconnected" };

const SHOWN: readonly string[] = ["expired", "denied", "offline", "keychain"];
/** Código de error del backend → error que se muestra; lo desconocido es `unexpected`. */
export const toAccountError = (error: string): AccountError => (SHOWN.includes(error) ? error : "unexpected") as AccountError;
const errorState = (error: string): AccountState => ({ kind: "error", error: toAccountError(error) });

export function accountReducer(state: AccountState, event: AccountEvent): AccountState {
  switch (event.type) {
    case "loaded":
      if (state.kind === "waiting") return state;
      return event.account ? { kind: "connected", login: event.account.login } : { kind: "disconnected" };
    case "code":
      return { kind: "waiting", code: event.code };
    case "disconnected":
      return { kind: "disconnected" };
    case "startFailed":
      return errorState(event.error);
    case "connected":
    case "failed":
      // Solo la espera en curso termina el inicio de sesión: un resultado tardío se ignora.
      if (state.kind !== "waiting") return state;
      if (event.type === "connected") return { kind: "connected", login: event.account.login };
      if (event.error === "cancelled") return { kind: "disconnected" };
      return errorState(event.error);
  }
}

/** `mm:ss` hasta la caducidad; nunca negativo. */
export function formatCountdown(ms: number): string {
  const total = Math.floor(Math.max(0, ms) / 1000);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(Math.floor(total / 60))}:${pad(total % 60)}`;
}
