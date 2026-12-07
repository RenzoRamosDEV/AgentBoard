import { afterEach, describe, expect, it, vi } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { createElement } from "react";
import { readFileSync } from "node:fs";
import { Ago } from "../Topbar";
import { setLang } from "../../lib/i18n";

const S = 1000;
const NOW = Date.UTC(2026, 11, 6, 12, 0, 0);
const html = (elapsed: number) => renderToStaticMarkup(createElement(Ago, { ts: NOW - elapsed }));

afterEach(() => {
  vi.useRealTimers();
  setLang("es");
});

describe("texto «En vivo · hace X» de la barra", () => {
  it.each([
    [0, "En vivo · hace 0 s"],
    [59 * S, "En vivo · hace 59 s"],
    [90 * S, "En vivo · hace 2 min"],
    [59 * 60 * S + 29 * S, "En vivo · hace 59 min"],
    [2 * 3600 * S + 10 * 60 * S, "En vivo · hace 2 h"],
  ])("%i ms → %s", (elapsed, expected) => {
    vi.useFakeTimers();
    vi.setSystemTime(NOW);
    setLang("es");
    expect(html(elapsed)).toBe(expected);
  });

  it("se traduce como antes", () => {
    vi.useFakeTimers();
    vi.setSystemTime(NOW);
    setLang("en");
    expect(html(3 * 60 * S)).toBe("Live · 3 min ago");
  });

  it("la barra ya no tiene un intervalo de 1 s", () => {
    const source = readFileSync(new URL("../Topbar.tsx", import.meta.url), "utf8");
    expect(source).not.toMatch(/setInterval/);
  });
});
