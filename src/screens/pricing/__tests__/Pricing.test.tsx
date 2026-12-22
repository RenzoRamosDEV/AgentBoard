// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { Pricing } from "../Pricing";
import { backend, renderScreen, resetAll, SETTINGS } from "../../__tests__/harness";
import { snapshotWith } from "../../__tests__/snapshot";
import type { PriceRow } from "../../../lib/api";

const NOW = new Date(2026, 11, 12, 12).getTime();
beforeEach(() => {
  resetAll();
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(NOW);
});
afterEach(() => vi.useRealTimers());

const P = [3, 15, 0.3, 3.75, 6] as [number, number, number, number, number];
const price = (model: string, source: PriceRow["source"], calls: number, extra: Partial<PriceRow> = {}): PriceRow => ({ model, prices: source === "missing" ? null : P, source, calls, costUsd: calls / 10, opencode: false, ...extra });
const inPeriod = [price("gpt-6-luna", "missing", 412), price("claude-opus-5-5", "litellm", 300), price("llama3.1:8b", "local", 20), price("big-pickle", "free", 13, { costUsd: 0, opencode: true })];
const allTime = [...inPeriod, price("claude-haiku-4-5", "snapshot", 9)];
const day = (d: number, costUsd: number) => ({ ts: new Date(2026, 11, d).getTime(), costUsd, calls: 1, sessions: 1, inputTokens: 0, outputTokens: 0, cacheRead: 0, cacheWrite: 0 });

function setup(over: Record<string, (a: Record<string, unknown>) => unknown> = {}) {
  return backend({
    pricing_status: () => ({ catalog: "snapshot", updatedAt: new Date(2026, 10, 30).getTime() }),
    list_prices: (a) => ((a.filter as { from?: number }).from === undefined ? allTime : inPeriod),
    get_dashboard_snapshot: snapshotWith({ month: [day(1, 20), day(5, 16), day(8, 3), day(11, 30), day(12, 6)] }),
    ...over,
  });
}

describe("Precios", () => {
  it("chip del catálogo integrado con su fecha y nota de solo lectura", async () => {
    setup();
    renderScreen(Pricing);
    expect(await screen.findByText("Integrado · 30 nov 2026")).toBeTruthy();
    expect(screen.getByText(/USD por millón de tokens/)).toBeTruthy();
    expect(screen.queryAllByRole("textbox")).toHaveLength(0);
  });

  it("«Requiere atención» primero y etiquetas de origen", async () => {
    setup();
    renderScreen(Pricing);
    const attention = (await screen.findByRole("heading", { name: "Requiere atención" })).closest("section")!;
    const missing = within(attention).getByText("Falta precio");
    expect(missing.closest(".src-missing")!.querySelector("svg")).toBeTruthy();
    expect(await screen.findByText("Local (gratis)")).toBeTruthy();
    const free = screen.getByText("Gratis", { selector: ".src-tag span" });
    expect(free.closest(".src-free")).toBeTruthy();
    expect(within(attention).queryByText("big-pickle")).toBeNull();
    expect(screen.getByText("LiteLLM", { selector: ".src-tag span, .src-tag" })).toBeTruthy();
  });

  it("grupos plegables: abiertos con llamadas; «Mostrar modelos sin usar» añade los de 0 llamadas", async () => {
    setup();
    renderScreen(Pricing);
    const claude = (await screen.findByText("Claude", { selector: "summary *" })).closest("details")!;
    expect(claude.open).toBe(true);
    expect(within(claude).queryByText("claude-haiku-4-5")).toBeNull();
    fireEvent.click(screen.getByRole("switch", { name: "Mostrar modelos sin usar" }));
    expect(await within(claude).findByText("claude-haiku-4-5")).toBeTruthy();
  });

  it("un grupo por marca, sin «Otros» ni «OpenCode»: Claude, GPT y el resto en orden alfabético", async () => {
    const rows = [
      price("muse-spark-1.3", "litellm", 4),
      price("deepseek-v4.1-flash-free", "free", 7, { costUsd: 0, opencode: true }),
      price("gpt-6.2-sol", "litellm", 5),
      price("muse-ember-1.1-free", "free", 2, { costUsd: 0, opencode: true }),
      price("claude-sonnet-5-5", "litellm", 8),
      price("muse-wonder-1.0", "litellm", 1),
    ];
    setup({ list_prices: () => rows });
    renderScreen(Pricing);
    await screen.findByText("Claude", { selector: "summary *" });
    const titles = [...document.querySelectorAll("details.price-group .card-title")].map((e) => e.textContent);
    expect(titles).toEqual(["Claude", "GPT", "DeepSeek", "Muse"]);
    const muse = screen.getByText("Muse", { selector: "summary *" }).closest("details")!;
    expect([...muse.querySelectorAll("tbody .mono")].map((e) => e.textContent)).toEqual(["muse-ember-1.1-free", "muse-spark-1.3", "muse-wonder-1.0"]);
    expect(screen.queryByText("Otros")).toBeNull();
    expect(screen.queryByText("OpenCode")).toBeNull();
  });

  it("actualizar: «Actualizando…» girando e invalida al terminar", async () => {
    let resolve!: (v: unknown) => void;
    const calls = setup({ refresh_prices: () => new Promise((r) => (resolve = r)) });
    renderScreen(Pricing);
    fireEvent.click(await screen.findByRole("button", { name: "Actualizar precios" }));
    const busy = await screen.findByRole("button", { name: "Actualizando…" });
    expect(busy.querySelector(".spin")).toBeTruthy();
    const before = calls.filter((c) => c.cmd === "list_prices").length;
    await act(async () => resolve({ catalog: "live", updatedAt: NOW }));
    await waitFor(() => expect(calls.filter((c) => c.cmd === "list_prices").length).toBeGreaterThan(before));
    expect(await screen.findByRole("button", { name: "Actualizar precios" })).toBeTruthy();
  });

  it("si falla la descarga, aviso con la fecha y «Reintentar»", async () => {
    setup({
      refresh_prices: () => {
        throw new Error("sin red");
      },
    });
    renderScreen(Pricing);
    fireEvent.click(await screen.findByRole("button", { name: "Actualizar precios" }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("No se pudo conectar con el catálogo de LiteLLM. Se mantienen los precios en caché del 30 nov 2026.");
    expect(within(alert).getByRole("button", { name: "Reintentar" })).toBeTruthy();
  });

  it("presupuestos: sin presupuesto ofrece definirlo", async () => {
    setup();
    const { nav } = renderScreen(Pricing);
    const buttons = await screen.findAllByRole("button", { name: "Definir en Ajustes" });
    expect(buttons).toHaveLength(2);
    fireEvent.click(buttons[0]);
    expect(nav.openSettings).toHaveBeenCalledWith("presupuesto");
  });

  it("la marca de proyección no pasa del final de la barra", async () => {
    setup();
    renderScreen(Pricing, { settings: { ...SETTINGS, monthlyBudget: 50, dailyBudget: null } });
    const monthly = (await screen.findByRole("heading", { name: "Presupuesto mensual" })).closest("section")!;
    await waitFor(() => expect(monthly.querySelector<HTMLElement>(".budget-projection")!.style.left).toBe("100%"));
  });

  it("presupuesto diario con los días del mes sobre el límite", async () => {
    setup();
    renderScreen(Pricing, { settings: { ...SETTINGS, monthlyBudget: 250, dailyBudget: 15 } });
    expect(await screen.findByText("3 días sobre el límite este mes")).toBeTruthy();
    const monthly = screen.getByRole("heading", { name: "Presupuesto mensual" }).closest("section")!;
    expect(monthly.textContent).toContain("$75.00");
    expect(monthly.textContent).toContain("$250.00");
    expect(monthly.textContent).toContain("Margen: $175.00");
    const projected = Number(/Proyección: \$([\d.,]+)/.exec(monthly.textContent!)![1].replace(",", ""));
    const marker = monthly.querySelector<HTMLElement>(".budget-projection")!;
    expect(marker.style.left).toBe(`${Math.round((Math.min(projected, 250) / 250) * 1000) / 10}%`);
    expect(marker.getAttribute("title")).toBe(`Proyección: $${projected.toFixed(2)}`);
  });
  it("todas las tablas de precios comparten diseño fijo y los mismos anchos de columna", async () => {
    setup();
    renderScreen(Pricing);
    fireEvent.click(await screen.findByRole("switch", { name: "Mostrar modelos sin usar" }));
    await screen.findByText("claude-haiku-4-5");
    const tables = [...document.querySelectorAll("table")];
    expect(tables.length).toBeGreaterThanOrEqual(3);
    const widths = (t: Element) => [...t.querySelectorAll("colgroup > col")].map((c) => (c as HTMLElement).style.width);
    const first = widths(tables[0]);
    expect(first).toHaveLength(9);
    expect(first.reduce((a, w) => a + parseFloat(w), 0)).toBe(100);
    for (const t of tables) {
      expect(t.classList.contains("table-fixed")).toBe(true);
      expect(widths(t)).toEqual(first);
    }
    expect(screen.getByText("claude-haiku-4-5").getAttribute("title")).toBe("claude-haiku-4-5");
  });
});
