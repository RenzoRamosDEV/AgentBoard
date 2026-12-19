// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FOCUS_THROTTLE_MS, POLL_INTERVAL_MS, pollWhileOpen } from "../updatePolling";

const MIN = 60_000;

describe("pollWhileOpen", () => {
  let polls: number;
  let stop: () => void;
  const poll = () => void polls++;

  const setVisibility = (state: DocumentVisibilityState) => {
    Object.defineProperty(document, "visibilityState", { configurable: true, get: () => state });
    document.dispatchEvent(new Event("visibilitychange"));
  };

  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(0);
    polls = 0;
    stop = pollWhileOpen(poll);
  });

  afterEach(() => {
    stop();
    vi.useRealTimers();
  });

  it("usa 30 min de intervalo y 5 min entre comprobaciones al volver", () => {
    expect(POLL_INTERVAL_MS).toBe(30 * MIN);
    expect(FOCUS_THROTTLE_MS).toBe(5 * MIN);
  });

  it("comprueba cada 30 minutos, no antes", () => {
    vi.advanceTimersByTime(30 * MIN - 1);
    expect(polls).toBe(0);
    vi.advanceTimersByTime(1);
    expect(polls).toBe(1);
    vi.advanceTimersByTime(30 * MIN);
    expect(polls).toBe(2);
  });

  it.each([
    [5 * MIN - 1, 0],
    [5 * MIN, 1],
    [5 * MIN + 1, 1],
  ])("al recuperar el foco tras %i ms desde el arranque comprueba %i vez", (elapsed, expected) => {
    vi.setSystemTime(elapsed);
    window.dispatchEvent(new Event("focus"));
    expect(polls).toBe(expected);
  });

  it("varias vueltas seguidas comprueban como mucho una vez cada 5 minutos", () => {
    vi.setSystemTime(5 * MIN);
    window.dispatchEvent(new Event("focus"));
    window.dispatchEvent(new Event("focus"));
    vi.setSystemTime(10 * MIN - 1);
    window.dispatchEvent(new Event("focus"));
    expect(polls).toBe(1);
    vi.setSystemTime(10 * MIN);
    window.dispatchEvent(new Event("focus"));
    expect(polls).toBe(2);
  });

  it("al volver a ser visible comprueba; al ocultarse no", () => {
    vi.setSystemTime(5 * MIN);
    setVisibility("hidden");
    expect(polls).toBe(0);
    setVisibility("visible");
    expect(polls).toBe(1);
  });

  it("al desmontar deja de comprobar", () => {
    stop();
    vi.setSystemTime(5 * MIN);
    window.dispatchEvent(new Event("focus"));
    setVisibility("visible");
    vi.advanceTimersByTime(60 * MIN);
    expect(polls).toBe(0);
  });
});
