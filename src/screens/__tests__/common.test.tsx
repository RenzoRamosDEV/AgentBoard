// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { periodText, scopeText, ScreenHeader } from "../common";
import { filterStore } from "../../lib/filterStore";
import { backend, resetAll } from "./harness";

beforeEach(() => {
  resetAll();
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date(2026, 11, 12, 10));
  backend();
});
afterEach(() => vi.useRealTimers());

describe("textos de la cabecera", () => {
  it("rango del periodo", () => {
    expect(periodText({ kind: "7d" })).toBe("6 dic 2026 – 12 dic 2026");
    expect(periodText({ kind: "today" })).toBe("12 dic 2026");
    expect(periodText({ kind: "all" })).toBe("Todo el historial");
    expect(periodText({ kind: "custom", from: new Date(2026, 11, 1).getTime(), to: new Date(2026, 11, 4).getTime() })).toBe("1 dic 2026 – 3 dic 2026");
  });
  it("rango que acaba en un día de 23 h (adelanto de hora) muestra ese día como el último", () => {
    expect(Intl.DateTimeFormat().resolvedOptions().timeZone).toBe("Europe/Madrid");
    const from = new Date(2026, 2, 26).getTime();
    const to = new Date(2026, 2, 30).getTime();
    expect(to - new Date(2026, 2, 29).getTime()).toBe(23 * 3600e3);
    expect(periodText({ kind: "custom", from, to })).toBe("26 mar 2026 – 29 mar 2026");
    expect(periodText({ kind: "custom", from: new Date(2026, 2, 29).getTime(), to })).toBe("29 mar 2026");
  });
  it("ámbito del filtro", () => {
    expect(scopeText(0, 5, 0, 3)).toBe("Todos los agentes · Todos los proyectos");
    expect(scopeText(1, 5, 2, 3)).toBe("4 agentes · 1 proyecto");
    expect(scopeText(4, 5, 1, 3)).toBe("1 agente · 2 proyectos");
  });
});

describe("ScreenHeader", () => {
  it("título, pregunta y rango", () => {
    filterStore.setPeriod({ kind: "30d" });
    render(<ScreenHeader id="daily" />);
    expect(screen.getByRole("heading", { level: 1, name: "Gasto diario" })).toBeTruthy();
    expect(screen.getByText("¿Cuánto gasto cada día?")).toBeTruthy();
    expect(screen.getByText(/13 nov 2026 – 12 dic 2026/)).toBeTruthy();
  });
});
