// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { Overview } from "../Overview";
import { backend, cachedAs, renderScreen, resetAll, SETTINGS } from "../../__tests__/harness";
import { createMockHandler } from "../../../dev/mock";
import { filterStore } from "../../../lib/filterStore";
import { queryStore } from "../../../lib/query";

beforeEach(() => resetAll());
afterEach(() => {
  vi.restoreAllMocks();
  Object.defineProperty(document, "visibilityState", { value: "visible", configurable: true });
});

const base = createMockHandler();
/** Snapshot de ejemplo con cambios. */
const snapshotWith = (patch: (s: Record<string, unknown>) => void) => (a: Record<string, unknown>) => {
  const s = base("get_dashboard_snapshot", a) as Record<string, unknown>;
  patch(s);
  return s;
};

describe("Resumen", () => {
  it("panel de GitHub a todo el ancho entre la cabecera y los KPIs, sin columna lateral; «Conectar GitHub» abre su sección de Ajustes", async () => {
    backend({ github_account: () => null });
    const { nav, container } = renderScreen(Overview);
    const aside = await screen.findByRole("complementary", { name: "GitHub" });
    const firstKpi = (await screen.findAllByText("Gasto total", { selector: ".kpi-label" }))[0];
    const head = screen.getByRole("heading", { level: 1, name: "Resumen" }).closest(".screen-head")!;
    const follows = (a: Node, b: Node) => !!(a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING);
    expect(follows(head, aside)).toBe(true);
    expect(follows(aside, firstKpi)).toBe(true);
    expect(aside.contains(firstKpi)).toBe(false);
    expect(aside.parentElement).toBe(head.parentElement);
    expect(container.querySelector(".overview-layout")).toBeNull();
    fireEvent.click(within(aside).getByRole("button", { name: "Conectar GitHub" }));
    expect(nav.openSettings).toHaveBeenCalledWith("github");
  });

  it("seis KPIs en orden con el gasto en acento y etiqueta «parcial» por modelos sin precio", async () => {
    backend();
    renderScreen(Overview);
    const kpis = await screen.findAllByText(/^(Gasto total|Ritmo de gasto|Sesiones|Llamadas al modelo|Tokens|Acierto de caché)$/, { selector: ".kpi-label" });
    expect(kpis.map((k) => k.textContent)).toEqual(["Gasto total", "Ritmo de gasto", "Sesiones", "Llamadas al modelo", "Tokens", "Acierto de caché"]);
    const total = kpis[0].closest(".kpi")!;
    expect(total.querySelector(".kpi-value-accent")!.textContent).toBe("$56.00");
    expect(total.querySelector(".kpi-partial")?.textContent).toBe("parcial: No incluye las llamadas de modelos sin precio conocido");
    expect(screen.getByText(/Ahorro gracias a la caché/)).toBeTruthy();
  });

  describe("copiar resumen", () => {
    const withClipboard = (writeText: (t: string) => Promise<void>) =>
      Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });

    it("copia el resumen en Markdown con proyectos y modelos y lo confirma", async () => {
      const writeText = vi.fn().mockResolvedValue(undefined);
      withClipboard(writeText);
      backend();
      renderScreen(Overview);
      fireEvent.click(await screen.findByRole("button", { name: "Copiar resumen" }));
      expect(await screen.findByRole("button", { name: "Resumen copiado" })).toBeTruthy();
      const md = writeText.mock.calls[0][0] as string;
      expect(md).toContain("**Gasto en IA · ");
      expect(md).toContain("- **Gasto total:** $56.00\\*");
      expect(md).toContain("**Proyectos de más gasto**\n1. ");
      expect(md).toContain("**Modelos de más gasto**\n1. ");
    });

    it("escribe en el portapapeles dentro del clic, sin esperar a los modelos (WebKit pierde el gesto)", async () => {
      const items: { data: Record<string, Promise<Blob>> }[] = [];
      vi.stubGlobal("ClipboardItem", class { constructor(public data: Record<string, Promise<Blob>>) { items.push(this); } });
      const write = vi.fn().mockResolvedValue(undefined);
      Object.defineProperty(navigator, "clipboard", { value: { write, writeText: vi.fn() }, configurable: true });
      backend();
      renderScreen(Overview);
      fireEvent.click(await screen.findByRole("button", { name: "Copiar resumen" }));
      expect(write).toHaveBeenCalledTimes(1);
      const blob = await items[0].data["text/plain"];
      expect(await blob.text()).toContain("**Modelos de más gasto**\n1. ");
      expect(await screen.findByRole("button", { name: "Resumen copiado" })).toBeTruthy();
      vi.unstubAllGlobals();
    });

    it("anuncia el resultado en una región viva", async () => {
      withClipboard(vi.fn().mockResolvedValue(undefined));
      backend();
      renderScreen(Overview);
      fireEvent.click(await screen.findByRole("button", { name: "Copiar resumen" }));
      expect(await screen.findByText("Resumen copiado", { selector: "[role=status]" })).toBeTruthy();
    });

    it("si el portapapeles falla lo avisa", async () => {
      withClipboard(vi.fn().mockRejectedValue(new Error("denegado")));
      backend();
      renderScreen(Overview);
      fireEvent.click(await screen.findByRole("button", { name: "Copiar resumen" }));
      expect(await screen.findByRole("button", { name: "No se pudo copiar el resumen" })).toBeTruthy();
    });

    it("sin actividad hoy no se ofrece", async () => {
      backend({ get_dashboard_snapshot: snapshotWith((s) => { s.summary = { ...(s.summary as object), calls: 0 }; }) });
      filterStore.setPeriod({ kind: "today" });
      renderScreen(Overview);
      await screen.findByText("Todavía no hay actividad hoy");
      expect(screen.queryByRole("button", { name: "Copiar resumen" })).toBeNull();
    });
  });

  it("el reparto por agente no muestra agentes sin gasto", async () => {
    backend({ get_dashboard_snapshot: snapshotWith((s) => {
      s.agents = [
        { key: "claude-code", label: "Claude Code", costUsd: 10, calls: 1, errors: 0, cacheHit: 0, hasPrice: true, sessions: 1, overheadTokens: 0 },
        { key: "opencode", label: "OpenCode", costUsd: 0, calls: 1, errors: 0, cacheHit: 0, hasPrice: true, sessions: 1, overheadTokens: 0 },
      ];
    }) });
    renderScreen(Overview);
    const card = (await screen.findByText("Reparto por agente", { selector: ".card-title" })).closest(".card")!;
    expect(within(card as HTMLElement).getByText("Claude Code")).toBeTruthy();
    expect(within(card as HTMLElement).queryByText("OpenCode")).toBeNull();
  });

  describe("línea inferior de las KPI", () => {
    const summary = { costUsd: 50, burnRateUsdH: 2.5, sessions: 40, calls: 2000, inputTokens: 413e6, outputTokens: 6.8e6, cacheHit: 0.9, cacheSavingsUsd: 612.32, cacheRead: 0, cacheWrite: 0, firstTs: 1, lastTs: 2, unpricedModels: [] };
    const withSummary = (prevCost: number | null) =>
      backend({
        get_dashboard_snapshot: snapshotWith((s) => {
          s.summary = summary;
          s.prev = prevCost === null ? null : { ...(s.prev as object), summary: { ...summary, costUsd: prevCost, sessions: 1, cacheSavingsUsd: 1 } };
        }),
      });
    const kpi = async (label: string) => (await screen.findByText(label, { selector: ".kpi-label" })).closest(".kpi") as HTMLElement;
    const sub = (k: HTMLElement) => k.querySelector(".kpi-sub")?.textContent;

    it("cada KPI tiene su línea inferior y solo Gasto total lleva variación", async () => {
      withSummary(45.16);
      renderScreen(Overview);
      expect(sub(await kpi("Gasto total"))).toBe("+10.7%vs 30 días anteriores");
      const rate = await kpi("Ritmo de gasto");
      expect(rate.querySelector(".kpi-value")!.textContent).toBe("$2.50 /h");
      expect(rate.querySelector(".kpi-unit")!.textContent).toBe(" /h");
      expect(sub(rate)).toBe("20.0 h activas");
      expect(sub(await kpi("Sesiones"))).toBe("$1.25 de media por sesión");
      expect(sub(await kpi("Llamadas al modelo"))).toBe("$0.025 de media por llamada");
      const tokens = await kpi("Tokens");
      expect(tokens.querySelector(".kpi-value")!.textContent).toBe("413 M entrada");
      expect(tokens.querySelector(".kpi-unit")!.textContent).toBe(" entrada");
      expect(sub(tokens)).toBe("6.8 M de salida");
      const cache = await kpi("Acierto de caché");
      expect(sub(cache)).toBe("Ahorro gracias a la caché: $612.32");
      expect(cache.querySelector(".kpi-sub .kpi-sub-accent")!.textContent).toBe("$612.32");
      for (const label of ["Ritmo de gasto", "Sesiones", "Llamadas al modelo", "Tokens", "Acierto de caché"]) expect((await kpi(label)).querySelector(".delta")).toBeNull();
      for (const label of ["Llamadas al modelo", "Tokens", "Acierto de caché"]) expect((await kpi(label)).querySelector(".kpi-value-lg")).toBeNull();
    });

    it("gasto al alza: flecha hacia arriba en color de error", async () => {
      withSummary(45.16);
      renderScreen(Overview);
      const delta = (await kpi("Gasto total")).querySelector(".kpi-sub .delta")!;
      expect(delta.classList.contains("delta-bad")).toBe(true);
      expect(delta.querySelector("svg path")!.getAttribute("d")).toBe("M7 14l5-5 5 5");
    });

    it("gasto a la baja: «-16.7%» con flecha hacia abajo en color de éxito", async () => {
      withSummary(60);
      renderScreen(Overview);
      const total = await kpi("Gasto total");
      expect(sub(total)).toBe("-16.7%vs 30 días anteriores");
      const delta = total.querySelector(".kpi-sub .delta")!;
      expect(delta.classList.contains("delta-good")).toBe(true);
      expect(delta.querySelector("svg path")!.getAttribute("d")).toBe("M7 10l5 5 5-5");
    });

    it.each([
      ["7d", "vs 7 días anteriores"],
      ["today", "vs ayer"],
    ] as const)("con %s compara con «%s»", async (kind, label) => {
      filterStore.setPeriod({ kind });
      withSummary(50);
      renderScreen(Overview);
      expect(sub(await kpi("Gasto total"))).toBe(`+0.0%${label}`);
    });

    it.each([
      ["sin periodo anterior", null],
      ["periodo anterior sin gasto", 0],
    ])("%s: sin variación pero con línea inferior", async (_, prevCost) => {
      withSummary(prevCost);
      renderScreen(Overview);
      const total = await kpi("Gasto total");
      expect(sub(total)).toBe("sin periodo anterior");
      expect(total.querySelector(".delta")).toBeNull();
    });
  });

  it("aviso de cifras parciales con enlace a Precios", async () => {
    backend();
    const { nav } = renderScreen(Overview);
    const notice = await screen.findByText(/Cifras parciales/);
    expect(notice.textContent).toContain("modelo-local");
    fireEvent.click(screen.getByRole("button", { name: "Revisar precios" }));
    expect(nav.go).toHaveBeenCalledWith("pricing");
  });

  it("sin «Reparto por modelo», «Top proyectos» ni «Insights», y sin pedir sus datos", async () => {
    const calls = backend();
    renderScreen(Overview);
    expect(await screen.findByRole("img", { name: "Reparto por agente" })).toBeTruthy();
    for (const title of ["Reparto por modelo", "Top proyectos", "Insights"]) expect(screen.queryByRole("heading", { name: title })).toBeNull();
    expect(calls.some((c) => c.cmd === "get_insights" || c.cmd === "list_project_summaries")).toBe(false);
  });

  it("error aislado en una tarjeta con «Reintentar»", async () => {
    let fail = true;
    backend({
      get_today_live: () => {
        if (fail) throw new Error("boom");
        return { today: 0, lastMinute: 0, lastHour: 0, hourly: [], session: null };
      },
    });
    renderScreen(Overview);
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("No se pudieron cargar estos datos");
    expect(await screen.findByText("$56.00", { selector: ".kpi-value" })).toBeTruthy();
    fail = false;
    fireEvent.click(within(alert).getByRole("button", { name: "Reintentar" }));
    expect(await screen.findByRole("img", { name: "Gasto por hora hoy" })).toBeTruthy();
  });

  it("sin presupuesto: «Definir presupuesto» abre Ajustes", async () => {
    backend();
    const { nav } = renderScreen(Overview);
    fireEvent.click(await screen.findByRole("button", { name: "Definir presupuesto" }));
    expect(nav.openSettings).toHaveBeenCalledWith("presupuesto");
  });

  it("presupuesto superado en color de error", async () => {
    backend({
      get_dashboard_snapshot: snapshotWith((s) => {
        s.month = [{ ts: new Date().setHours(0, 0, 0, 0), costUsd: 262.4, calls: 1, sessions: 1, inputTokens: 0, outputTokens: 0, cacheRead: 0, cacheWrite: 0 }];
      }),
    });
    renderScreen(Overview, { settings: { ...SETTINGS, monthlyBudget: 250 } });
    const text = await screen.findByText(/Has superado el presupuesto en \$12\.40/);
    expect(text.closest("section")!.className).toContain("card-danger");
  });

  it("Hoy sin actividad: «Ver los últimos 7 días» cambia el periodo", async () => {
    filterStore.setPeriod({ kind: "today" });
    backend({
      get_dashboard_snapshot: snapshotWith((s) => {
        s.summary = { ...(s.summary as object), calls: 0, costUsd: 0 };
      }),
    });
    renderScreen(Overview);
    expect(await screen.findByText("Todavía no hay actividad hoy")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Ver los últimos 7 días" }));
    expect(filterStore.get().period).toEqual({ kind: "7d" });
  });

  it("Hoy en vivo: sesión activa con «Ver sesión»", async () => {
    const now = Date.now();
    const session = { id: "live-1", agentId: "claude-code", agentName: "Claude Code", projectId: 1, project: "agentboard", branch: "main", startedAt: now - 3_600_000, endedAt: now - 5 * 60_000, model: "claude-opus-5-5", costUsd: 3.2, calls: 40, cacheHit: 0.9, inputTokens: 0, outputTokens: 0, hasPrice: true, turns: 4 };
    backend({ get_today_live: () => ({ today: 3.2, lastMinute: 0, lastHour: 3.2, hourly: [], session }) });
    const { nav } = renderScreen(Overview);
    fireEvent.click(await screen.findByRole("button", { name: "Ver sesión" }));
    expect(nav.openSession).toHaveBeenCalledWith("live-1");
  });

  it("Hoy en vivo: minigráfico del gasto por hora de hoy", async () => {
    const hour = new Date();
    hour.setMinutes(0, 0, 0);
    const calls = backend({ get_today_live: () => ({ today: 2, lastMinute: 0, lastHour: 2, hourly: [{ ts: hour.getTime(), costUsd: 2 }], session: null }) });
    renderScreen(Overview);
    const spark = await screen.findByRole("img", { name: "Gasto por hora hoy" });
    const [area, line] = [...spark.querySelectorAll("path")];
    expect(line.getAttribute("d")).toMatch(/,4\.0$/);
    expect(line.getAttribute("stroke")).toBe("var(--accent)");
    expect(area.getAttribute("d")).toMatch(/^M0,56L.*Z$/);
    expect(calls.filter((c) => c.cmd === "get_today_live")).toEqual([
      { cmd: "get_today_live", args: expect.objectContaining({ at: expect.any(Number) }) },
    ]);
    expect(calls.some((c) => ["get_summary", "get_timeseries", "list_sessions"].includes(c.cmd))).toBe(false);
  });

  it("Hoy en vivo: un dato anterior sin gasto por hora en la caché no se lee", async () => {
    backend();
    cachedAs("today_live", { at: Date.now(), today: 1, yesterday: 1, last: null });
    renderScreen(Overview);
    expect(await screen.findByRole("img", { name: "Gasto por hora hoy" })).toBeTruthy();
  });

  it("Hoy en vivo: cada 30 s vuelve a pedir el dato y pinta el nuevo", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    try {
      let today = 1;
      const calls = backend({ get_today_live: () => ({ today, lastMinute: 0, lastHour: 0, hourly: [], session: null }) });
      const subscribe = vi.spyOn(queryStore, "subscribe");
      renderScreen(Overview);
      expect(await screen.findByText("$1.00", { selector: ".live-value" })).toBeTruthy();
      const live = () => calls.filter((c) => c.cmd === "get_today_live").length;
      expect(live()).toBe(1);
      today = 2;
      await act(() => vi.advanceTimersByTimeAsync(30_000));
      expect(await screen.findByText("$2.00", { selector: ".live-value" })).toBeTruthy();
      expect(live()).toBe(2);
      // Misma respuesta: se pide de nuevo, sin cambiar lo pintado.
      await act(() => vi.advanceTimersByTimeAsync(30_000));
      await waitFor(() => expect(live()).toBe(3));
      expect(screen.getByText("$2.00", { selector: ".live-value" })).toBeTruthy();
      // Una sola entrada de caché para todos los ticks: no se llena la caché de otras pantallas.
      const ids = new Set(subscribe.mock.calls.map(([id]) => id).filter((id) => id.startsWith("today_live_scoped|")));
      expect(ids.size).toBe(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("con la ventana oculta, «Hoy en vivo» no pide datos", async () => {
    Object.defineProperty(document, "visibilityState", { value: "hidden", configurable: true });
    const calls = backend();
    renderScreen(Overview);
    await screen.findByText("$56.00", { selector: ".kpi-value" });
    expect(calls.some((c) => c.cmd === "get_today_live")).toBe(false);
  });

  it("Hoy en vivo oculta las cifras del ámbito anterior hasta cargar el nuevo", async () => {
    let respond!: (data: unknown) => void;
    const pending = new Promise((resolve) => { respond = resolve; });
    const data = { today: 123.45, lastMinute: 0, lastHour: 0, hourly: [], session: null };
    backend({ get_today_live: ({ filter }) => (filter as { projects?: number[] }).projects ? pending : data });
    renderScreen(Overview);
    expect(await screen.findByText("$123.45")).toBeTruthy();
    act(() => filterStore.onlyProject(1, [1, 2, 3, 4]));
    expect(screen.queryByText("$123.45")).toBeNull();
    respond({ ...data, today: 12.34 });
    expect(await screen.findByText("$12.34")).toBeTruthy();
  });

  it("gasto en el tiempo: un área y una línea por agente de la leyenda, sin barras", async () => {
    backend();
    renderScreen(Overview);
    const chart = await screen.findByRole("img", { name: /Gasto en el tiempo/ });
    const card = chart.closest(".card") as HTMLElement;
    const agents = card.querySelectorAll(".legend-item").length;
    expect(agents).toBeGreaterThan(0);
    expect(chart.querySelectorAll("path.area").length).toBe(agents);
    expect(chart.querySelectorAll("path.line").length).toBe(agents);
    expect(chart.querySelector("rect.seg, path.seg-top")).toBeNull();
  });

  it("gasto en el tiempo: por horas con Hoy y por días en otro caso", async () => {
    const calls = backend();
    const { unmount } = renderScreen(Overview);
    const chart = await screen.findByRole("img", { name: /Gasto en el tiempo/ });
    expect(chart.getAttribute("aria-label")).toContain("por día");
    unmount();
    filterStore.setPeriod({ kind: "today" });
    renderScreen(Overview);
    await waitFor(() => expect(screen.getByRole("img", { name: /Gasto en el tiempo/ }).getAttribute("aria-label")).toContain("por hora"));
    await waitFor(() => expect(calls.filter((c) => c.cmd === "get_agent_groups").map((c) => c.args.group)).toEqual(["hour"]));
  });
});
