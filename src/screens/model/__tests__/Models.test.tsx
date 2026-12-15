// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import { Models } from "../Models";
import { backend, renderScreen, resetAll } from "../../__tests__/harness";

beforeEach(() => resetAll());

const row = (key: string, costUsd: number, calls: number, sessions: number, hasPrice = true) => ({ key, label: key, costUsd, calls, errors: 0, cacheHit: 0.9, hasPrice, sessions, overheadTokens: 0 });
const price = (model: string, source: string, calls: number) => ({ model, prices: null, source, calls, costUsd: 0, opencode: false });

function setup() {
  backend({
    get_dashboard_snapshot: () => ({
      summary: { costUsd: 50, unpricedModels: ["gpt-6-luna"] },
      models: [row("claude-opus-5-5", 40, 400, 10), row("claude-sonnet-5", 10, 200, 5), row("llama3.1:8b", 0, 50, 2), row("gpt-6-luna", 0, 412, 3, false), row("big-pickle", 0, 13, 1)],
      agents: [],
      daily: [],
      dailyByAgent: [],
      dailyByModel: [],
      month: [],
      prev: null,
      activity: { activities: [], models: [{ model: "claude-opus-5-5", editTurns: 30, oneShot: 0.82 }, { model: "claude-sonnet-5", editTurns: 0, oneShot: null }] },
    }),
    list_prices: () => [price("claude-opus-5-5", "litellm", 400), price("llama3.1:8b", "local", 50), price("gpt-6-luna", "missing", 412), price("big-pickle", "free", 13)],
  });
}

describe("Por modelo", () => {
  it("reparto en barra apilada con lista, total con precio y aviso parcial", async () => {
    setup();
    renderScreen(Models);
    const card = (await screen.findByRole("heading", { name: "Reparto del gasto" })).closest("section")!;
    const bar = within(card).getByRole("img", { name: "Reparto por modelo" });
    expect([...bar.querySelectorAll(".share-seg")].map((s) => s.getAttribute("title"))).toEqual(["Opus 5.5 · $40.00 · 80%", "Sonnet 5 · $10.00 · 20%"]);
    expect([...card.querySelectorAll(".share-row")].map((r) => r.textContent)).toEqual(["Opus 5.5$40.0080%", "Sonnet 5$10.0020%"]);
    expect(card.querySelector("svg")).toBeNull();
    expect(within(card).getByText("$50.00 con precio")).toBeTruthy();
    expect(await screen.findByText(/el total no incluye 412 llamadas de gpt-6-luna/)).toBeTruthy();
  });

  it("con más de 6 modelos con gasto agrupa el resto con su número", async () => {
    backend({
      get_dashboard_snapshot: () => ({
        summary: { costUsd: 36, unpricedModels: [] },
        models: [1, 2, 3, 4, 5, 6, 7, 8].map((n) => row(`m${n}`, n, 1, 1)),
        agents: [], daily: [], dailyByAgent: [], dailyByModel: [], month: [], prev: null,
        activity: { activities: [], models: [] },
      }),
      list_prices: () => [],
    });
    renderScreen(Models);
    const card = (await screen.findByRole("heading", { name: "Reparto del gasto" })).closest("section")!;
    const segs = [...card.querySelectorAll<HTMLElement>(".share-seg")];
    expect(segs.map((s) => s.style.background)).toEqual([1, 2, 3, 4, 5, 6].map((i) => `var(--cat-${i})`).concat("var(--chart-neutral)"));
    expect(card.querySelectorAll(".share-row")[6].textContent).toBe("Resto (2)$3.008.3%");
  });

  it("edición y acierto a la primera con «sin datos suficientes»", async () => {
    setup();
    renderScreen(Models);
    const card = (await screen.findByRole("heading", { name: "Edición y acierto a la primera" })).closest("section")!;
    expect(within(card).getByText("82%")).toBeTruthy();
    expect(within(card).getByText("sin datos suficientes")).toBeTruthy();
  });

  it("ranking por coste con «Sin precio» y «Local · gratis»", async () => {
    setup();
    renderScreen(Models);
    const card = (await screen.findByRole("heading", { name: "Ranking de modelos" })).closest("section")!;
    const names = () => within(card).getAllByRole("rowheader").map((c) => c.textContent);
    expect(names()[0]).toContain("claude-opus-5-5");
    await waitFor(() => expect(within(card).getByRole("rowheader", { name: /llama3.1:8b/ }).closest("tr")!.textContent).toContain("Local · gratis"));
    await waitFor(() => expect(within(card).getByRole("rowheader", { name: /big-pickle/ }).closest("tr")!.textContent).toContain("Gratis"));
    const luna = within(card).getByRole("rowheader", { name: /gpt-6-luna/ }).closest("tr")!;
    expect(luna.textContent).toContain("Sin precio");
    expect(luna.querySelector("[title='No suma al total']")).toBeTruthy();
    const bar = (name: RegExp) => within(card).getByRole("rowheader", { name }).closest("tr")!.querySelector<HTMLElement>(".meter > span")?.style.width;
    expect([bar(/claude-opus-5-5/), bar(/claude-sonnet-5/), bar(/llama3.1:8b/), bar(/gpt-6-luna/)]).toEqual(["100%", "25%", undefined, undefined]);
  });
});
