// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import App from "../Root";
import { backend, resetAll, SETTINGS } from "../../screens/__tests__/harness";

beforeEach(() => {
  resetAll();
  localStorage.setItem("language", "es");
});

describe("App", () => {
  it("monta la estructura con el Resumen como primera pantalla", async () => {
    backend();
    render(<App initialSettings={SETTINGS} initialLang="es" storage={localStorage} />);
    expect(await screen.findByRole("heading", { level: 1, name: "Resumen" })).toBeTruthy();
    expect(document.querySelector(".nav-on")).toBe(document.querySelector(".nav-item"));
  });
});

describe("ganchos del arnés de rendimiento", () => {
  it("navegación, periodos y filtro de agentes llevan data-perf", async () => {
    backend();
    render(<App initialSettings={SETTINGS} initialLang="es" storage={localStorage} />);
    await screen.findAllByRole("heading", { level: 1 });
    for (const id of ["nav-model", "nav-overview", "period-7d", "period-30d", "period-all", "agents"]) expect(document.querySelector(`[data-perf="${id}"]`), id).toBeTruthy();
    (document.querySelector('[data-perf="agents"]') as HTMLElement).click();
    expect(await screen.findByRole("checkbox", { name: /Codex/ })).toBeTruthy();
    expect(document.querySelector('[data-perf="agent-codex"]')).toBeTruthy();
  });
});
