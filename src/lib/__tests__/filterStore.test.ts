import { describe, expect, it } from "vitest";
import { createFilterStore, restoreRequested, visibleAgents } from "../filterStore";
import { filterKey } from "../query";
import type { AgentRow, ProjectRow } from "../api";

function fakeStorage(initial: Record<string, string> = {}) {
  const data = new Map(Object.entries(initial));
  return { getItem: (k: string) => data.get(k) ?? null, setItem: (k: string, v: string) => void data.set(k, v), data };
}

const agent = (id: string): AgentRow => ({ id, name: id, logRoot: "", costUsd: 0, calls: 0 });
const project = (id: number, name = `p${id}`): ProjectRow => ({ id, name, cwd: "", costUsd: 0, calls: 0 });
const agents = [agent("a"), agent("b")];
const projects = [project(1), project(2), project(3)];
const range = { from: 100 };

describe("almacén de filtro: acciones", () => {
  it("empieza en 30 días, sin ocultos", () => {
    const s = createFilterStore(fakeStorage()).get();
    expect(s.period).toEqual({ kind: "30d" });
    expect([...s.hiddenAgents]).toEqual([]);
    expect([...s.hiddenProjects]).toEqual([]);
  });

  it("toggleAgent oculta y vuelve a mostrar", () => {
    const store = createFilterStore(fakeStorage());
    store.toggleAgent("a");
    expect([...store.get().hiddenAgents]).toEqual(["a"]);
    store.toggleAgent("a");
    expect([...store.get().hiddenAgents]).toEqual([]);
  });

  it("toggleProject oculta y vuelve a mostrar", () => {
    const store = createFilterStore(fakeStorage());
    store.toggleProject(2);
    expect([...store.get().hiddenProjects]).toEqual([2]);
    store.toggleProject(2);
    expect([...store.get().hiddenProjects]).toEqual([]);
  });

  it("onlyProject oculta todos los demás y con null los muestra todos", () => {
    const store = createFilterStore(fakeStorage());
    store.onlyProject(2, [1, 2, 3]);
    expect([...store.get().hiddenProjects]).toEqual([1, 3]);
    store.onlyProject(null, [1, 2, 3]);
    expect([...store.get().hiddenProjects]).toEqual([]);
  });

  it("setPeriod cambia el periodo", () => {
    const store = createFilterStore(fakeStorage());
    store.setPeriod({ kind: "7d" });
    expect(store.get().period).toEqual({ kind: "7d" });
  });

  it("showAllAgents vuelve a mostrar todos los agentes", () => {
    const store = createFilterStore(fakeStorage());
    store.toggleAgent("a");
    store.toggleAgent("b");
    store.showAllAgents();
    expect(store.get().hiddenAgents.size).toBe(0);
  });

  it("setPeriod guarda el periodo y otro arranque lo recupera", () => {
    const storage = fakeStorage();
    createFilterStore(storage).setPeriod({ kind: "90d" });
    expect(createFilterStore(storage).get().period).toEqual({ kind: "90d" });
    const custom = { kind: "custom" as const, from: 10, to: 20 };
    createFilterStore(storage).setPeriod(custom);
    expect(createFilterStore(storage).get().period).toEqual(custom);
  });

  it.each(['{"kind":"ayer"}', "no es json", '{"kind":"custom","from":5}', '{"kind":"custom","from":9,"to":3}'])(
    "un periodo guardado no válido (%s) vuelve a 30 días",
    (saved) => expect(createFilterStore(fakeStorage({ "agentboard.period": saved })).get().period).toEqual({ kind: "30d" }),
  );

  it("ya no hay comparación: la clave antigua se ignora", () => {
    const store = createFilterStore(fakeStorage({ "agentboard.compare": "0" }));
    expect(store.get()).not.toHaveProperty("compare");
    expect(store.derive(range, agents, projects, new Date(2026, 9, 25, 12)).prevFilter).not.toBeNull();
  });

  it("sin almacenamiento funciona en memoria", () => {
    const broken = {
      getItem: () => {
        throw new Error("sin almacenamiento");
      },
      setItem: () => {
        throw new Error("sin almacenamiento");
      },
    };
    const store = createFilterStore(broken);
    store.setPeriod({ kind: "7d" });
    expect(store.get().period).toEqual({ kind: "7d" });
  });
});

describe("almacén de filtro: suscripciones", () => {
  it("un oyente de un selector no se llama si cambia otra parte del estado", () => {
    const store = createFilterStore(fakeStorage());
    let periodCalls = 0;
    let agentCalls = 0;
    store.watch((s) => s.period, () => periodCalls++);
    store.watch((s) => s.hiddenAgents, () => agentCalls++);
    store.toggleAgent("a");
    expect(periodCalls).toBe(0);
    expect(agentCalls).toBe(1);
    store.setPeriod({ kind: "7d" });
    expect(periodCalls).toBe(1);
    expect(agentCalls).toBe(1);
  });

  it("deja de avisar tras darse de baja", () => {
    const store = createFilterStore(fakeStorage());
    let calls = 0;
    const off = store.subscribe(() => calls++);
    store.setPeriod({ kind: "7d" });
    off();
    store.setPeriod({ kind: "90d" });
    expect(calls).toBe(1);
  });
});

describe("almacén de filtro: filtro derivado", () => {
  it("sin ocultos no filtra agentes ni proyectos", () => {
    const d = createFilterStore(fakeStorage()).derive(range, agents, projects);
    expect(d.filter).toEqual({ from: 100, agents: undefined, projects: undefined });
  });

  it("con ocultos lista los agentes y proyectos visibles", () => {
    const store = createFilterStore(fakeStorage());
    store.toggleAgent("a");
    store.onlyProject(2, [1, 2, 3]);
    const d = store.derive(range, agents, projects);
    expect(d.filter).toEqual({ from: 100, agents: ["b"], projects: [2] });
  });

  it("visibleAgents lista los no ocultos y sin ocultos no filtra", () => {
    expect(visibleAgents(new Set(["a"]), agents)).toEqual(["b"]);
    expect(visibleAgents(new Set(), agents)).toBeUndefined();
  });

  it("es el mismo objeto mientras no cambian sus entradas, aunque las listas lleguen de nuevo iguales", () => {
    const store = createFilterStore(fakeStorage());
    store.toggleAgent("a");
    const d1 = store.derive(range, agents, projects);
    const d2 = store.derive({ from: 100 }, [agent("a"), agent("b")], [project(1), project(2), project(3)]);
    expect(d2).toBe(d1);
    expect(d2.key).toBe(filterKey(d1.filter));
  });

  it("cambia si cambia el rango", () => {
    const store = createFilterStore(fakeStorage());
    const d1 = store.derive(range, agents, projects);
    const d2 = store.derive({ from: 200 }, agents, projects);
    expect(d2).not.toBe(d1);
    expect(d2.key).not.toBe(d1.key);
  });

  it("prevFilter es null con «Todo»", () => {
    const store = createFilterStore(fakeStorage());
    store.setPeriod({ kind: "all" });
    expect(store.derive({}, agents, projects).prevFilter).toBeNull();
  });

  it("prevFilter es null con un rango personalizado", () => {
    const store = createFilterStore(fakeStorage());
    store.setPeriod({ kind: "custom", from: 10, to: 20 });
    expect(store.derive({ from: 10, to: 20 }, agents, projects).prevFilter).toBeNull();
  });

  it("prevFilter lleva el periodo anterior con los mismos agentes y proyectos", () => {
    const store = createFilterStore(fakeStorage());
    store.toggleAgent("a");
    const d = store.derive(range, agents, projects, new Date(2026, 9, 25, 12));
    expect(d.prevFilter).toEqual({
      from: new Date(2026, 7, 27).getTime(),
      to: new Date(2026, 8, 26).getTime(),
      agents: ["b"],
      projects: undefined,
    });
  });

  it("current() devuelve el último derivado", () => {
    const store = createFilterStore(fakeStorage());
    const d = store.derive(range, agents, projects);
    expect(store.current()).toBe(d);
  });
});

describe("almacén de filtro: ventana recreada", () => {
  it("al recrearse la ventana vuelve con los mismos agentes y proyectos ocultos y el mismo periodo", () => {
    const storage = fakeStorage();
    const before = createFilterStore(storage);
    before.setPeriod({ kind: "7d" });
    before.toggleAgent("a");
    before.onlyProject(2, [1, 2, 3]);
    const after = createFilterStore(storage, { restoreHidden: true }).get();
    expect(after.period).toEqual({ kind: "7d" });
    expect([...after.hiddenAgents]).toEqual(["a"]);
    expect([...after.hiddenProjects].sort()).toEqual([1, 3]);
  });

  it("también recuerda cuando se vuelve a mostrar todo", () => {
    const storage = fakeStorage();
    const before = createFilterStore(storage);
    before.toggleAgent("a");
    before.showAllAgents();
    expect([...createFilterStore(storage, { restoreHidden: true }).get().hiddenAgents]).toEqual([]);
  });

  it("un arranque normal empieza sin ocultos y olvida los de la sesión anterior", () => {
    const storage = fakeStorage();
    createFilterStore(storage).toggleAgent("a");
    expect([...createFilterStore(storage).get().hiddenAgents]).toEqual([]);
    expect([...createFilterStore(storage, { restoreHidden: true }).get().hiddenAgents]).toEqual([]);
  });

  it("un valor guardado ilegible o con otra forma se ignora", () => {
    for (const bad of ["{", "null", '{"agents":"a"}', '{"agents":[1],"projects":["x"]}']) {
      const s = createFilterStore(fakeStorage({ "agentboard.hidden": bad }), { restoreHidden: true }).get();
      expect([...s.hiddenAgents]).toEqual([]);
      expect([...s.hiddenProjects]).toEqual([]);
    }
  });

  it("la caché de la ventana restaura los ocultos solo si la abre el backend con ?restore=1", () => {
    expect(restoreRequested("?restore=1")).toBe(true);
    expect(restoreRequested("")).toBe(false);
    expect(restoreRequested("?panel=1")).toBe(false);
  });
});
