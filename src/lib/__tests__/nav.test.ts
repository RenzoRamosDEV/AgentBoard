import { describe, expect, it } from "vitest";
import { loadScreen, NAV_GROUPS, saveScreen, SCREEN_KEY, screenInfo } from "../nav";

const fakeStorage = (init: Record<string, string> = {}) => {
  const m = new Map(Object.entries(init));
  return { m, getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
};

describe("navegación", () => {
  it("grupos y entradas en el orden del diseño", () => {
    expect(NAV_GROUPS.map((g) => [g.label, g.items.map((i) => i.id)])).toEqual([
      ["Coste", ["overview", "daily", "agent", "model"]],
      ["Trabajo", ["projects", "activity", "git"]],
      ["Herramientas", ["tools", "shell", "skills", "mcp", "agentTypes"]],
      ["Configuración", ["pricing", "settings"]],
    ]);
  });

  it("solo Git lleva «Nuevo» y no hay «By Project»", () => {
    const items = NAV_GROUPS.flatMap((g) => g.items);
    expect(items.filter((i) => i.isNew).map((i) => i.id)).toEqual(["git"]);
    expect(items.some((i) => /by project/i.test(i.title))).toBe(false);
  });

  it("título y pregunta de cada pantalla", () => {
    expect(screenInfo("overview")).toMatchObject({ title: "Resumen", question: "Todo de un vistazo" });
    expect(screenInfo("daily")).toMatchObject({ title: "Gasto diario", question: "¿Cuánto gasto cada día?" });
    expect(screenInfo("git").question).toBe("¿Cuánto me cuesta cada rama y cada commit?");
    expect(screenInfo("agentTypes").question).toBe("¿Cuánto cuestan los subagentes de cada agente?");
  });

  it("recuerda la pantalla en el equipo", () => {
    const storage = fakeStorage();
    saveScreen("git", storage);
    expect(storage.m.get(SCREEN_KEY)).toBe("git");
    expect(loadScreen(storage)).toBe("git");
  });

  it("valor desconocido o sin almacenamiento → Resumen", () => {
    expect(loadScreen(fakeStorage({ [SCREEN_KEY]: "byProject" }))).toBe("overview");
    expect(loadScreen(fakeStorage())).toBe("overview");
    expect(loadScreen(null)).toBe("overview");
    const broken = { getItem: () => { throw new Error("x"); }, setItem: () => { throw new Error("x"); } };
    expect(loadScreen(broken)).toBe("overview");
    expect(() => saveScreen("git", broken)).not.toThrow();
  });
});
