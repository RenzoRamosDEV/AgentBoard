// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { Daily } from "../Daily";
import { backend, renderScreen, resetAll, SETTINGS } from "../../__tests__/harness";
import { createMockHandler } from "../../../dev/mock";

beforeEach(() => resetAll());

const base = createMockHandler();
const D = (d: number) => new Date(2026, 11, d).getTime();
const pt = (ts: number, costUsd: number) => ({ ts, costUsd, calls: 10, sessions: 1, inputTokens: 100, outputTokens: 200, cacheRead: 900, cacheWrite: 100 });
/** Tres días con gasto: 4, 1 y 10 dólares. */
const snapshot = (a: Record<string, unknown>) => ({
  ...(base("get_dashboard_snapshot", a) as object),
  daily: [pt(D(3), 4), pt(D(4), 1), pt(D(5), 10)],
  dailyByAgent: [
    { ts: D(3), key: "claude-code", label: "Claude Code", costUsd: 3, calls: 1, outputTokens: 0 },
    { ts: D(3), key: "codex", label: "Codex", costUsd: 1, calls: 1, outputTokens: 0 },
    { ts: D(4), key: "claude-code", label: "Claude Code", costUsd: 1, calls: 1, outputTokens: 0 },
    { ts: D(5), key: "claude-code", label: "Claude Code", costUsd: 10, calls: 1, outputTokens: 0 },
  ],
  dailyByModel: [
    { ts: D(3), key: "claude-opus-5-5", label: "claude-opus-5-5", costUsd: 4, calls: 1, outputTokens: 0 },
    { ts: D(5), key: "gpt-5-codex", label: "gpt-5-codex", costUsd: 10, calls: 1, outputTokens: 0 },
  ],
});

const custom = async () => {
  const { filterStore } = await import("../../../lib/filterStore");
  filterStore.setPeriod({ kind: "custom", from: D(3), to: D(6) });
};

describe("Gasto diario", () => {
  it("KPIs: total, media con mediana, día más caro y «—» sin presupuesto diario", async () => {
    await custom();
    backend({ get_dashboard_snapshot: snapshot });
    renderScreen(Daily);
    const kpi = (label: string) => screen.getByText(label, { selector: ".kpi-label" }).closest(".kpi")!;
    await screen.findByText("Total del periodo", { selector: ".kpi-label" });
    expect(kpi("Total del periodo").querySelector(".kpi-value")!.textContent).toBe("$15.00");
    expect(kpi("Media diaria").textContent).toContain("$5.00");
    expect(kpi("Media diaria").textContent).toContain("Mediana: $4.00");
    expect(kpi("Día más caro").textContent).toContain("$10.00");
    expect(kpi("Días sobre el presupuesto diario").querySelector(".kpi-value")!.textContent).toBe("—");
    expect(document.querySelector(".threshold")).toBeNull();
  });

  it("con presupuesto diario: días por encima y línea en el gráfico", async () => {
    await custom();
    backend({ get_dashboard_snapshot: snapshot });
    renderScreen(Daily, { settings: { ...SETTINGS, dailyBudget: 3 } });
    const label = await screen.findByText("Días sobre el presupuesto diario", { selector: ".kpi-label" });
    expect(label.closest(".kpi")!.querySelector(".kpi-value")!.textContent).toBe("2");
    expect(label.closest(".kpi")!.textContent).toContain("Presupuesto diario: $3.00");
    expect(document.querySelector(".threshold")).toBeTruthy();
    expect(document.querySelector("[data-line='avg']")).toBeTruthy();
  });

  it("apilar por modelo cambia las series y su leyenda", async () => {
    await custom();
    backend({ get_dashboard_snapshot: snapshot });
    renderScreen(Daily);
    const legend = async () => [...(await screen.findByRole("img", { name: "Coste por día" })).closest(".card")!.querySelectorAll(".legend-item")].map((x) => x.textContent);
    expect(await legend()).toContain("Claude Code");
    fireEvent.click(screen.getByRole("radio", { name: "Modelo" }));
    expect(await legend()).toContain("gpt-5-codex");
  });

  it("coste por día como áreas apiladas, sin barras", async () => {
    await custom();
    backend({ get_dashboard_snapshot: snapshot });
    renderScreen(Daily);
    const card = (await screen.findByRole("img", { name: "Coste por día" })).closest(".card")!;
    expect(card.querySelectorAll("path.area").length).toBe(2);
    expect(card.querySelector(".seg, .seg-top")).toBeNull();
  });

  it("tooltip con la media de 7 días", async () => {
    await custom();
    backend({ get_dashboard_snapshot: snapshot });
    const { container } = renderScreen(Daily);
    await screen.findByRole("table");
    fireEvent.mouseEnter(container.querySelector(`[data-bar='${D(5)}'] .hit`)!);
    expect(screen.getByRole("tooltip").querySelector(".tip-extra")!.textContent).toContain("Media 7 días");
  });

  it("tabla de más reciente a más antiguo y filtro por día al pulsar un día del gráfico", async () => {
    await custom();
    backend({ get_dashboard_snapshot: snapshot });
    const { container } = renderScreen(Daily);
    const table = await screen.findByRole("table");
    const firstCells = () => within(table).getAllByRole("rowheader").map((c) => c.textContent);
    expect(firstCells()[0]).toContain("5 dic");
    fireEvent.click(container.querySelector(`[data-bar='${D(4)}'] .hit`)!);
    expect(screen.getByText("Filtrado por día: 4 dic")).toBeTruthy();
    expect(firstCells()).toHaveLength(1);
    expect(firstCells()[0]).toContain("4 dic");
    fireEvent.click(screen.getByRole("button", { name: "Quitar filtro" }));
    expect(firstCells().length).toBe(3);
  });
});
