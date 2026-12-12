// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { SessionDetail } from "../SessionDetail";
import { backend, renderScreen, resetAll } from "../../__tests__/harness";
import type { SessionRow } from "../../../lib/api";

beforeEach(() => resetAll());

const T0 = new Date(2026, 11, 10, 9).getTime();
const MIN = 60_000;
const s = (id: string, extra: Partial<SessionRow> = {}): SessionRow => ({
  id,
  agentId: "claude-code",
  agentName: "Claude Code",
  projectId: 1,
  project: "agentboard",
  branch: "main",
  startedAt: T0,
  endedAt: T0 + 90 * MIN,
  model: "claude-opus-5-5",
  costUsd: 7.5,
  calls: 80,
  cacheHit: 0.93,
  inputTokens: 1000,
  outputTokens: 2000,
  hasPrice: true,
  turns: 40,
  compactions: 2,
  toolCalls: 10,
  toolErrors: 1,
  subagentCalls: 1,
  isSubagent: false,
  projectKey: "/w/agentboard",
  ...extra,
});
const main = s("main-session-1");
const sub = s("sub-session-1", { isSubagent: true, startedAt: T0 + 10 * MIN, endedAt: T0 + 20 * MIN, costUsd: 1.2 });

function setup(session: SessionRow, sessions: SessionRow[] = [main, sub]) {
  return backend({
    get_session_detail: () => ({
      session,
      timeline: { ts: [T0, T0 + 10 * MIN, T0 + 30 * MIN, T0 + 60 * MIN], cost: [1, 2, 5, 7.5] },
      compactions: [T0 + 25 * MIN, T0 + 55 * MIN],
      turnsTotal: 40,
      afterCompaction: null,
      activities: [],
      models: [],
      tools: [],
    }),
    list_session_turns: (a) => {
      const page = a.page as { offset: number; limit: number };
      return {
        rows: Array.from({ length: Math.min(page.limit, 40 - page.offset) }, (_, i) => ({ n: page.offset + i + 1, id: `t${page.offset + i}`, ts: T0 + i * MIN, activity: "coding", costUsd: 0.1, calls: 2, inputTokens: 10, outputTokens: 20, tools: [["Bash", 2]], toolErrors: i === 0 ? 1 : 0 })),
        total: 40,
        offset: page.offset,
      };
    },
    list_sessions: () => ({ rows: sessions, total: sessions.length, offset: 0 }),
  });
}

describe("Detalle de sesión", () => {
  it("ficha de 10 campos y etiqueta de sesión principal", async () => {
    setup(main);
    renderScreen(SessionDetail, { sessionId: "main-session-1" });
    await screen.findByText("Sesión principal");
    expect([...document.querySelectorAll(".session-facts dt")].map((d) => d.textContent)).toEqual([
      "Agente",
      "Proyecto",
      "Rama",
      "Modelo",
      "Inicio · fin",
      "Duración",
      "Coste",
      "Tokens",
      "Acierto de caché",
      "Turnos · compactaciones",
    ]);
    expect(screen.getByText("40 · 2")).toBeTruthy();
  });

  it("coste acumulado con una marca por compactación", async () => {
    setup(main);
    renderScreen(SessionDetail, { sessionId: "main-session-1" });
    const chart = await screen.findByRole("img", { name: "Coste acumulado" });
    expect(chart.querySelectorAll(".marker")).toHaveLength(2);
  });

  it("turnos paginados con los errores en rojo", async () => {
    setup(main);
    renderScreen(SessionDetail, { sessionId: "main-session-1" });
    const card = (await screen.findByRole("heading", { name: "Turnos" })).closest("section")!;
    await within(card).findByText("1–25 de 40");
    expect(card.querySelectorAll("tbody .text-error")).toHaveLength(1);
    fireEvent.click(within(card).getByRole("button", { name: "Página siguiente" }));
    expect(await within(card).findByText("26–40 de 40")).toBeTruthy();
  });

  it("subagentes lanzados en la sesión, que se abren con clic", async () => {
    setup(main);
    const { nav } = renderScreen(SessionDetail, { sessionId: "main-session-1" });
    const card = (await screen.findByRole("heading", { name: "Subagentes lanzados en esta sesión" })).closest("section")!;
    fireEvent.click(within(card).getAllByRole("rowheader")[0].closest("tr")!);
    expect(nav.openSession).toHaveBeenCalledWith("sub-session-1");
  });

  it("sin subagentes no hay tarjeta", async () => {
    setup(main, [main]);
    renderScreen(SessionDetail, { sessionId: "main-session-1" });
    await screen.findByRole("heading", { name: "Turnos" });
    await waitFor(() => expect(screen.queryByRole("heading", { name: "Subagentes lanzados en esta sesión" })).toBeNull());
  });

  it("un subagente enlaza con su sesión principal", async () => {
    setup(sub);
    const { nav } = renderScreen(SessionDetail, { sessionId: "sub-session-1" });
    expect(await screen.findByText("Subagente")).toBeTruthy();
    fireEvent.click(await screen.findByRole("button", { name: "Ver sesión principal" }));
    expect(nav.openSession).toHaveBeenCalledWith("main-session-1");
  });
});
