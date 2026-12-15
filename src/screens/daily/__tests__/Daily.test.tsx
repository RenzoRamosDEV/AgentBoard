// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { Daily } from "../Daily";
import { backend, renderScreen, resetAll, SETTINGS } from "../../__tests__/harness";
import { createMockHandler } from "../../../dev/mock";
import { loadLanguage, setLang } from "../../../lib/i18n";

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

const custom = async (from = D(3)) => {
  const { filterStore } = await import("../../../lib/filterStore");
  filterStore.setPeriod({ kind: "custom", from, to: D(6) });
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

  it("con el teclado: flechas para elegir día, Intro filtra y otra vez Intro quita el filtro", async () => {
    await custom();
    backend({ get_dashboard_snapshot: snapshot });
    renderScreen(Daily);
    const table = await screen.findByRole("table");
    const chart = screen.getByRole("group", { name: "Coste por día" });
    expect(document.getElementById(chart.getAttribute("aria-describedby")!)!.textContent).toBe("Flechas para cambiar de día; Intro o Espacio para filtrar");
    fireEvent.focus(chart);
    expect(screen.getByRole("tooltip").querySelector(".tip-extra")!.textContent).toContain("Clic o Intro para filtrar");
    fireEvent.keyDown(chart, { key: "ArrowLeft" });
    fireEvent.keyDown(chart, { key: "Enter" });
    expect(screen.getByText("Filtrado por día: 4 dic")).toBeTruthy();
    expect(within(table).getAllByRole("rowheader")).toHaveLength(1);
    expect(chart.querySelector("[aria-live]")!.textContent).toContain("seleccionado");
    fireEvent.keyDown(chart, { key: "Enter" });
    expect(screen.queryByText("Filtrado por día: 4 dic")).toBeNull();
    expect(within(table).getAllByRole("rowheader").length).toBe(3);
  });

  it("fila de una línea: «5 dic · sáb» con el día de la semana atenuado y en el idioma de la interfaz", async () => {
    await custom();
    backend({ get_dashboard_snapshot: snapshot });
    renderScreen(Daily);
    const table = await screen.findByRole("table");
    const first = within(table).getAllByRole("rowheader")[0];
    expect(first.textContent).toBe("5 dic · sáb");
    expect(first.querySelector(".cell-two")).toBeNull();
    expect(first.querySelector(".weekday")!.textContent).toBe("· sáb");
  });

  /** 2: sin registro · 3: coste sin llamadas · 4: sin gasto ni llamadas · 5: llamadas sin coste. */
  const withZeros = (a: Record<string, unknown>) => ({
    ...snapshot(a),
    daily: [{ ...pt(D(3), 4), calls: 0 }, { ...pt(D(4), 0), calls: 0 }, pt(D(5), 0)],
  });
  const dates = () => within(screen.getByRole("table")).getAllByRole("rowheader").map((c) => c.textContent!.split(" · ")[0]);
  const zeroSwitch = () => screen.getByRole("switch", { name: "Mostrar días sin gasto" });

  it("oculta por defecto los días sin coste ni llamadas y el interruptor los muestra", async () => {
    await custom(D(2));
    backend({ get_dashboard_snapshot: withZeros });
    renderScreen(Daily);
    await screen.findByRole("table");
    expect(dates()).toEqual(["5 dic", "3 dic"]);
    expect(zeroSwitch().getAttribute("aria-checked")).toBe("false");
    fireEvent.click(zeroSwitch());
    expect(zeroSwitch().getAttribute("aria-checked")).toBe("true");
    expect(dates()).toEqual(["5 dic", "4 dic", "3 dic", "2 dic"]);
    fireEvent.click(zeroSwitch());
    expect(dates()).toEqual(["5 dic", "3 dic"]);
  });

  it("un día sin gasto elegido en el gráfico se muestra aunque el interruptor esté apagado", async () => {
    await custom();
    backend({ get_dashboard_snapshot: withZeros });
    const { container } = renderScreen(Daily);
    await screen.findByRole("table");
    fireEvent.click(container.querySelector(`[data-bar='${D(4)}'] .hit`)!);
    expect(dates()).toEqual(["4 dic"]);
  });

  it("si todos los días están a cero, muestra el estado vacío en lugar de la tabla", async () => {
    await custom();
    backend({ get_dashboard_snapshot: (a: Record<string, unknown>) => ({ ...snapshot(a), daily: [], dailyByAgent: [], dailyByModel: [] }) });
    renderScreen(Daily);
    expect(await screen.findByText("Sin gasto en el periodo")).toBeTruthy();
    expect(screen.queryByRole("table")).toBeNull();
    fireEvent.click(zeroSwitch());
    expect(screen.getByRole("table")).toBeTruthy();
    expect(screen.queryByText("Sin gasto en el periodo")).toBeNull();
  });

  describe("tabla limitada al mes en que termina el periodo", () => {
    const M = (m: number, d: number) => new Date(2026, m, d).getTime();
    /** 29 y 30 nov (último día del mes anterior) · 1 dic (primero del mes) · 13 dic (hoy). */
    const spanning = (a: Record<string, unknown>) => ({
      ...snapshot(a),
      daily: [pt(M(10, 29), 2), pt(M(10, 30), 3), pt(M(11, 1), 5), pt(M(11, 13), 7)],
      dailyByAgent: [],
      dailyByModel: [],
    });
    const title = () => screen.getByRole("table").closest(".card")!.querySelector(".card-title, h2, h3")!.textContent;

    afterEach(() => {
      vi.useRealTimers();
      setLang("es");
    });

    const preset = async () => {
      vi.useFakeTimers({ toFake: ["Date"] });
      vi.setSystemTime(new Date(2026, 11, 13, 10));
      const { filterStore } = await import("../../../lib/filterStore");
      filterStore.setPeriod({ kind: "60d" });
    };

    it("con un periodo predefinido solo lista los días del mes en curso; los KPIs mantienen todo el periodo", async () => {
      await preset();
      backend({ get_dashboard_snapshot: spanning });
      renderScreen(Daily);
      await screen.findByRole("table");
      expect(dates()).toEqual(["13 dic", "1 dic"]);
      expect(title()).toBe("Por día · diciembre 2026");
      const total = screen.getByText("Total del periodo", { selector: ".kpi-label" }).closest(".kpi")!;
      expect(total.querySelector(".kpi-value")!.textContent).toBe("$17.00");
    });

    it("con un rango personalizado que acaba en un mes pasado lista los días de ese mes", async () => {
      const { filterStore } = await import("../../../lib/filterStore");
      filterStore.setPeriod({ kind: "custom", from: M(10, 29), to: M(11, 2) });
      backend({ get_dashboard_snapshot: (a: Record<string, unknown>) => ({ ...spanning(a), daily: [pt(M(10, 29), 2), pt(M(10, 30), 3)] }) });
      renderScreen(Daily);
      await screen.findByText("Sin gasto en el periodo");
      expect(screen.getByText("Sin gasto en el periodo").closest(".card")!.textContent).toContain("Por día · diciembre 2026");
      fireEvent.click(zeroSwitch());
      expect(dates()).toEqual(["1 dic"]);
    });

    it("si el periodo empieza a mitad de mes, la tabla empieza ahí", async () => {
      const { filterStore } = await import("../../../lib/filterStore");
      filterStore.setPeriod({ kind: "custom", from: M(10, 20), to: M(11, 1) });
      backend({ get_dashboard_snapshot: spanning });
      renderScreen(Daily);
      await screen.findByRole("table");
      expect(title()).toBe("Por día · noviembre 2026");
      expect(dates()).toEqual(["30 nov", "29 nov"]);
      fireEvent.click(zeroSwitch());
      expect(dates()[0]).toBe("30 nov");
      expect(dates().at(-1)).toBe("20 nov");
      expect(dates()).toHaveLength(11);
    });

    it("un día de un mes anterior elegido en el gráfico se muestra en la tabla", async () => {
      await preset();
      backend({ get_dashboard_snapshot: spanning });
      const { container } = renderScreen(Daily);
      await screen.findByRole("table");
      fireEvent.click(container.querySelector(`[data-bar='${M(10, 30)}'] .hit`)!);
      expect(dates()).toEqual(["30 nov"]);
      fireEvent.click(screen.getByRole("button", { name: "Quitar filtro" }));
      expect(dates()).toEqual(["13 dic", "1 dic"]);
    });

    it("con el interruptor encendido muestra todos los días del mes en curso y ninguno del anterior", async () => {
      await preset();
      backend({ get_dashboard_snapshot: spanning });
      renderScreen(Daily);
      await screen.findByRole("table");
      fireEvent.click(zeroSwitch());
      expect(dates()).toHaveLength(13);
      expect(dates()[0]).toBe("13 dic");
      expect(dates().at(-1)).toBe("1 dic");
    });

    it("sin datos en «Todo», el título usa el mes en curso", async () => {
      await preset();
      const { filterStore } = await import("../../../lib/filterStore");
      filterStore.setPeriod({ kind: "all" });
      backend({ get_dashboard_snapshot: (a: Record<string, unknown>) => ({ ...spanning(a), daily: [] }) });
      renderScreen(Daily);
      const empty = await screen.findByText("Sin gasto en el periodo");
      expect(empty.closest(".card")!.querySelector(".card-title")!.textContent).toBe("Por día · diciembre 2026");
    });

    it("el título usa el mes y el año en el idioma de la interfaz", async () => {
      await loadLanguage("en");
      setLang("en");
      await preset();
      backend({ get_dashboard_snapshot: spanning });
      renderScreen(Daily);
      await screen.findByRole("table");
      expect(title()).toBe("By day · December 2026");
    });
  });
});
