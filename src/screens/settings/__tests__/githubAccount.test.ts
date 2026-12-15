import { describe, expect, it } from "vitest";
import { accountReducer, formatCountdown, type AccountState } from "../githubAccount";

const code = { userCode: "WDJB-MJHT", verificationUri: "https://github.com/login/device", expiresAt: 900_000 };
const account = { login: "octocat", emails: ["yo@x.com"] };
const waiting: AccountState = { kind: "waiting", code };

describe("accountReducer", () => {
  it("desconectado → esperando al recibir el código", () => {
    expect(accountReducer({ kind: "disconnected" }, { type: "code", code })).toEqual(waiting);
  });

  it("esperando → conectado al autorizar", () => {
    expect(accountReducer(waiting, { type: "connected", account })).toEqual({ kind: "connected", login: "octocat" });
  });

  it.each(["expired", "denied", "offline", "keychain", "unexpected"] as const)("esperando → error %s", (error) => {
    expect(accountReducer(waiting, { type: "failed", error })).toEqual({ kind: "error", error });
  });

  it("un error desconocido es unexpected", () => {
    expect(accountReducer(waiting, { type: "failed", error: "unauthorized" })).toEqual({ kind: "error", error: "unexpected" });
    expect(accountReducer(waiting, { type: "failed", error: "algo raro" })).toEqual({ kind: "error", error: "unexpected" });
  });

  it("cancelled vuelve a desconectado sin mensaje", () => {
    expect(accountReducer(waiting, { type: "failed", error: "cancelled" })).toEqual({ kind: "disconnected" });
  });

  it("Reintentar: un código nuevo desde el error vuelve a esperar", () => {
    expect(accountReducer({ kind: "error", error: "expired" }, { type: "code", code })).toEqual(waiting);
  });

  it("al desconectar o sin cuenta queda desconectado; con cuenta, conectado", () => {
    expect(accountReducer({ kind: "connected", login: "octocat" }, { type: "disconnected" })).toEqual({ kind: "disconnected" });
    expect(accountReducer({ kind: "disconnected" }, { type: "loaded", account: null })).toEqual({ kind: "disconnected" });
    expect(accountReducer({ kind: "disconnected" }, { type: "loaded", account })).toEqual({ kind: "connected", login: "octocat" });
  });

  it("un resultado tardío de una espera ya cancelada no pisa el estado", () => {
    const disconnected: AccountState = { kind: "disconnected" };
    expect(accountReducer(disconnected, { type: "failed", error: "expired" })).toBe(disconnected);
    expect(accountReducer(disconnected, { type: "connected", account })).toBe(disconnected);
  });

  it("una recarga de la cuenta durante la espera no la interrumpe", () => {
    expect(accountReducer(waiting, { type: "loaded", account: null })).toBe(waiting);
  });

  it("si no se puede pedir el código se muestra el error desde cualquier estado", () => {
    expect(accountReducer({ kind: "disconnected" }, { type: "startFailed", error: "offline" })).toEqual({ kind: "error", error: "offline" });
    expect(accountReducer({ kind: "error", error: "expired" }, { type: "startFailed", error: "x" })).toEqual({ kind: "error", error: "unexpected" });
  });
});

describe("formatCountdown", () => {
  it.each([
    [0, "00:00"],
    [999, "00:00"],
    [59_999, "00:59"],
    [60_000, "01:00"],
    [839_000, "13:59"],
    [899_000, "14:59"],
    [900_000, "15:00"],
    [-1, "00:00"],
    [-60_000, "00:00"],
  ])("%i ms → %s", (ms, text) => {
    expect(formatCountdown(ms)).toBe(text);
  });
});
