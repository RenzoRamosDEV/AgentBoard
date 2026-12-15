import { describe, expect, it } from "vitest";
import { paintInitialTheme } from "../boot";
import { ACCENT_KEY, THEME_KEY } from "../theme";

const fakeRoot = () => {
  const attrs = new Map<string, string>();
  return { attrs, setAttribute: (k: string, v: string) => void attrs.set(k, v) };
};
const fakeStorage = (init: Record<string, string>) => {
  const m = new Map(Object.entries(init));
  return { m, getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
};

describe("paintInitialTheme", () => {
  it.each([
    [{}, "piedra"],
    [{ [ACCENT_KEY]: "#57c785" }, "oscuro"],
    [{ [THEME_KEY]: "piedra", [ACCENT_KEY]: "#57c785" }, "piedra"],
  ])("con %j pinta %s sin recordarlo todavía", (stored, expected) => {
    const root = fakeRoot();
    const storage = fakeStorage(stored as Record<string, string>);
    paintInitialTheme(storage, root);
    expect(root.attrs.get("data-theme")).toBe(expected);
    expect(storage.m.get(THEME_KEY)).toBe((stored as Record<string, string>)[THEME_KEY]);
  });
});
