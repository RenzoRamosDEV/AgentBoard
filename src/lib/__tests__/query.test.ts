import { describe, expect, it } from "vitest";
import { createQueryStore, filterKey } from "../query";

/** Petición falsa: cada llamada queda pendiente hasta resolverla o fallarla a mano. */
function fakeFetch<T>() {
  const calls: { resolve: (v: T) => void; reject: (e: unknown) => void }[] = [];
  const fetch = () => new Promise<T>((resolve, reject) => calls.push({ resolve, reject }));
  return { fetch, calls };
}

const flush = () => new Promise((r) => setTimeout(r, 0));

function clock(start = 1_000) {
  let t = start;
  return { now: () => t, advance: (ms: number) => (t += ms) };
}

const noop = () => {};

describe("caché de consultas", () => {
  it("dos suscripciones simultáneas a la misma clave hacen una sola petición y ven la misma respuesta", async () => {
    const store = createQueryStore({ now: clock().now });
    const f = fakeFetch<string>();
    store.subscribe("a", f.fetch, noop);
    store.subscribe("a", f.fetch, noop);
    expect(f.calls).toHaveLength(1);
    f.calls[0].resolve("x");
    await flush();
    expect(store.snapshot("a").data).toBe("x");
  });

  it("una entrada fresca no se vuelve a pedir al suscribirse de nuevo", async () => {
    const store = createQueryStore({ now: clock().now });
    const f = fakeFetch<string>();
    const off = store.subscribe("a", f.fetch, noop);
    f.calls[0].resolve("x");
    await flush();
    off();
    store.subscribe("a", f.fetch, noop);
    expect(f.calls).toHaveLength(1);
    expect(store.snapshot("a").data).toBe("x");
  });

  it("avisa a los suscriptores cuando llega la respuesta", async () => {
    const store = createQueryStore({ now: clock().now });
    const f = fakeFetch<string>();
    let notified = 0;
    store.subscribe("a", f.fetch, () => notified++);
    f.calls[0].resolve("x");
    await flush();
    expect(notified).toBe(1);
  });

  it("una clave sin pedir no tiene datos ni error", () => {
    const store = createQueryStore({ now: clock().now });
    expect(store.snapshot("nada")).toEqual({ data: undefined, error: null });
  });

  it("setGeneration vuelve a pedir solo las claves con suscriptores; las demás, al suscribirse, mostrando antes el dato anterior", async () => {
    const store = createQueryStore({ now: clock().now });
    const mounted = fakeFetch<string>();
    const hidden = fakeFetch<string>();
    store.subscribe("montada", mounted.fetch, noop);
    const off = store.subscribe("oculta", hidden.fetch, noop);
    mounted.calls[0].resolve("m1");
    hidden.calls[0].resolve("o1");
    await flush();
    off();

    store.setGeneration(1);
    expect(mounted.calls).toHaveLength(2);
    expect(hidden.calls).toHaveLength(1);

    store.subscribe("oculta", hidden.fetch, noop);
    expect(hidden.calls).toHaveLength(2);
    expect(store.snapshot("oculta").data).toBe("o1");
    hidden.calls[1].resolve("o2");
    await flush();
    expect(store.snapshot("oculta").data).toBe("o2");
  });

  it("cada setGeneration cambia la generación aunque repita el número", () => {
    const store = createQueryStore({ now: clock().now });
    store.setGeneration(3);
    expect(store.generation()).toBe(3);
    store.setGeneration(3);
    expect(store.generation()).toBe(4);
    store.setGeneration(2);
    expect(store.generation()).toBe(5);
  });

  it("avisa a los oyentes de la generación", () => {
    const store = createQueryStore({ now: clock().now });
    let seen = 0;
    const off = store.onGeneration(() => seen++);
    store.setGeneration(1);
    off();
    store.setGeneration(2);
    expect(seen).toBe(1);
  });

  it("la respuesta de una generación superada no pisa la nueva", async () => {
    const store = createQueryStore({ now: clock().now });
    const f = fakeFetch<string>();
    store.subscribe("a", f.fetch, noop);
    store.setGeneration(1);
    expect(f.calls).toHaveLength(2);
    f.calls[1].resolve("nuevo");
    await flush();
    f.calls[0].resolve("viejo");
    await flush();
    expect(store.snapshot("a").data).toBe("nuevo");
  });

  it("invalidateAll vuelve a pedir las montadas y deja obsoletas las demás", async () => {
    const store = createQueryStore({ now: clock().now });
    const mounted = fakeFetch<string>();
    const hidden = fakeFetch<string>();
    store.subscribe("montada", mounted.fetch, noop);
    const off = store.subscribe("oculta", hidden.fetch, noop);
    mounted.calls[0].resolve("m");
    hidden.calls[0].resolve("o");
    await flush();
    off();
    store.invalidateAll();
    expect(mounted.calls).toHaveLength(2);
    expect(hidden.calls).toHaveLength(1);
    store.subscribe("oculta", hidden.fetch, noop);
    expect(hidden.calls).toHaveLength(2);
  });

  it.each([
    [599_999, 1],
    [600_000, 2],
    [600_001, 2],
  ])("con %i ms de antigüedad hace %i peticiones en total", async (age, expected) => {
    const c = clock();
    const store = createQueryStore({ now: c.now });
    const f = fakeFetch<string>();
    const off = store.subscribe("a", f.fetch, noop);
    f.calls[0].resolve("x");
    await flush();
    off();
    c.advance(age);
    store.subscribe("a", f.fetch, noop);
    expect(f.calls).toHaveLength(expected);
  });

  it("con maxEntries 2 descarta la entrada menos usada sin suscriptores y conserva las montadas", async () => {
    const store = createQueryStore({ now: clock().now, maxEntries: 2 });
    const f = fakeFetch<string>();
    store.subscribe("montada", f.fetch, noop);
    const offA = store.subscribe("a", f.fetch, noop);
    f.calls.forEach((c, i) => c.resolve(`v${i}`));
    await flush();
    offA();
    const offB = store.subscribe("b", f.fetch, noop);
    f.calls[2].resolve("vb");
    await flush();
    offB();
    expect(store.snapshot("montada").data).toBe("v0");
    expect(store.snapshot("a").data).toBeUndefined();
    expect(store.snapshot("b").data).toBe("vb");
  });

  it("al caducar dentro de la misma generación, la nueva respuesta sustituye a la anterior", async () => {
    const c = clock();
    const store = createQueryStore({ now: c.now });
    const f = fakeFetch<string>();
    const off = store.subscribe("a", f.fetch, noop);
    f.calls[0].resolve("viejo");
    await flush();
    off();
    c.advance(600_000);
    store.subscribe("a", f.fetch, noop);
    f.calls[1].resolve("nuevo");
    await flush();
    expect(store.snapshot("a").data).toBe("nuevo");
  });

  it("un error en la misma generación se guarda y el siguiente suscriptor reintenta", async () => {
    const c = clock();
    const store = createQueryStore({ now: c.now });
    const f = fakeFetch<string>();
    const off = store.subscribe("a", f.fetch, noop);
    f.calls[0].resolve("x");
    await flush();
    off();
    c.advance(600_000);
    const off2 = store.subscribe("a", f.fetch, noop);
    f.calls[1].reject(new Error("caído"));
    await flush();
    expect(store.snapshot("a")).toEqual({ data: "x", error: "Error: caído" });
    off2();
    store.subscribe("a", f.fetch, noop);
    expect(f.calls).toHaveLength(3);
  });

  it("con tantas entradas como el límite no descarta ninguna", async () => {
    const store = createQueryStore({ now: clock().now, maxEntries: 2 });
    const f = fakeFetch<string>();
    store.subscribe("a", f.fetch, noop)();
    store.subscribe("b", f.fetch, noop)();
    f.calls.forEach((c, i) => c.resolve(`v${i}`));
    await flush();
    expect(store.snapshot("a").data).toBe("v0");
    expect(store.snapshot("b").data).toBe("v1");
  });

  it("descarta la usada hace más tiempo, no la primera en entrar", async () => {
    const store = createQueryStore({ now: clock().now, maxEntries: 2 });
    const f = fakeFetch<string>();
    store.subscribe("a", f.fetch, noop)();
    store.subscribe("b", f.fetch, noop)();
    f.calls.forEach((c, i) => c.resolve(`v${i}`));
    await flush();
    store.subscribe("a", f.fetch, noop)();
    store.subscribe("c", f.fetch, noop)();
    expect(store.snapshot("a").data).toBe("v0");
    expect(store.snapshot("b").data).toBeUndefined();
  });

  it("un error se guarda sin perder el dato anterior y se borra con la siguiente respuesta", async () => {
    const store = createQueryStore({ now: clock().now });
    const f = fakeFetch<string>();
    store.subscribe("a", f.fetch, noop);
    f.calls[0].resolve("x");
    await flush();
    store.setGeneration(1);
    f.calls[1].reject(new Error("caído"));
    await flush();
    expect(store.snapshot("a")).toEqual({ data: "x", error: "Error: caído" });
    store.setGeneration(2);
    f.calls[2].resolve("y");
    await flush();
    expect(store.snapshot("a")).toEqual({ data: "y", error: null });
  });

  it("la instantánea es el mismo objeto mientras no cambia la entrada", async () => {
    const store = createQueryStore({ now: clock().now });
    const f = fakeFetch<string>();
    store.subscribe("a", f.fetch, noop);
    f.calls[0].resolve("x");
    await flush();
    expect(store.snapshot("a")).toBe(store.snapshot("a"));
  });
});

describe("reintentar una consulta", () => {
  it("invalidate vuelve a pedir solo esa consulta y limpia el error al llegar el dato", async () => {
    const store = createQueryStore({ now: clock().now });
    const a = fakeFetch<string>();
    const b = fakeFetch<string>();
    store.subscribe("a", a.fetch, noop);
    store.subscribe("b", b.fetch, noop);
    a.calls[0].reject("sin conexión");
    b.calls[0].resolve("y");
    await flush();
    expect(store.snapshot("a").error).toBe("sin conexión");
    store.invalidate("a");
    expect(a.calls).toHaveLength(2);
    expect(b.calls).toHaveLength(1);
    a.calls[1].resolve("x");
    await flush();
    expect(store.snapshot("a")).toEqual({ data: "x", error: null });
  });

  it("una consulta sin suscriptores se pide al volver a suscribirse", async () => {
    const store = createQueryStore({ now: clock().now });
    const a = fakeFetch<string>();
    const off = store.subscribe("a", a.fetch, noop);
    a.calls[0].resolve("x");
    await flush();
    off();
    store.invalidate("a");
    expect(a.calls).toHaveLength(1);
    store.subscribe("a", a.fetch, noop);
    expect(a.calls).toHaveLength(2);
  });

  it("invalidar una consulta desconocida no hace nada", () => {
    expect(() => createQueryStore().invalidate("nada")).not.toThrow();
  });
});

describe("peticiones en curso", () => {
  it("cuenta las pendientes y avisa al empezar y terminar", async () => {
    const store = createQueryStore({ now: clock().now });
    const a = fakeFetch<string>();
    const b = fakeFetch<string>();
    const seen: number[] = [];
    store.onPending(() => seen.push(store.pending()));
    expect(store.pending()).toBe(0);
    store.subscribe("a", a.fetch, noop);
    store.subscribe("b", b.fetch, noop);
    expect(store.pending()).toBe(2);
    a.calls[0].resolve("x");
    b.calls[0].reject("e");
    await flush();
    expect(store.pending()).toBe(0);
    expect(seen).toEqual([1, 2, 1, 0]);
  });
});

describe("clear", () => {
  it("olvida todo lo cargado", async () => {
    const store = createQueryStore({ now: clock().now });
    const a = fakeFetch<string>();
    store.subscribe("a", a.fetch, noop)();
    a.calls[0].resolve("x");
    await flush();
    expect(store.snapshot("a").data).toBe("x");
    store.clear();
    expect(store.snapshot("a").data).toBeUndefined();
  });
});

describe("clave de un filtro", () => {
  const base = { from: 1, to: 2, agents: ["a", "b"], projects: [1, 2] };

  it("es la misma para filtros iguales con las propiedades en otro orden", () => {
    expect(filterKey({ projects: [1, 2], agents: ["a", "b"], to: 2, from: 1 })).toBe(filterKey(base));
  });

  it.each([
    ["from", { ...base, from: 3 }],
    ["to", { ...base, to: undefined }],
    ["agents", { ...base, agents: ["a"] }],
    ["projects", { ...base, projects: [1] }],
    ["agents vacío frente a sin filtro", { ...base, agents: [] as string[] }],
  ])("cambia si cambia %s", (_, other) => {
    expect(filterKey(other)).not.toBe(filterKey(base));
  });

  it("sin filtro de agentes no es lo mismo que ninguno", () => {
    expect(filterKey({ agents: [] })).not.toBe(filterKey({}));
  });

  it("sin filtro de proyectos no es lo mismo que ninguno", () => {
    expect(filterKey({ projects: [] })).not.toBe(filterKey({}));
  });

  it("no confunde ids de agente con comas colocadas en distinto sitio", () => {
    expect(filterKey({ agents: ["a,b", "c"] })).not.toBe(filterKey({ agents: ["a", "b,c"] }));
  });

  it("no confunde ids de agente con barras verticales y comas combinadas", () => {
    expect(filterKey({ agents: ["a|b,c"] })).not.toBe(filterKey({ agents: ["a|b", "c"] }));
  });

  it("no confunde ids de proyecto [1,2] con [12]", () => {
    expect(filterKey({ projects: [1, 2] })).not.toBe(filterKey({ projects: [12] }));
  });
});

describe("ventana oculta", () => {
  it("oculta, los avisos dejan obsoletas las montadas sin pedirlas ni avisar a los oyentes de la generación", async () => {
    const store = createQueryStore({ now: clock().now });
    const q = fakeFetch<string>();
    store.subscribe("montada", q.fetch, noop);
    q.calls[0].resolve("v0");
    await flush();
    let seen = 0;
    store.onGeneration(() => seen++);

    store.setHidden(true);
    store.setGeneration(1);
    store.setGeneration(2);
    store.invalidateAll();

    expect(q.calls).toHaveLength(1);
    expect(seen).toBe(0);
    expect(store.generation()).toBe(3);
    expect(store.snapshot("montada").data).toBe("v0");
  });

  it("al volver a visible pide una sola vez las montadas obsoletas y avisa una vez de la generación", async () => {
    const store = createQueryStore({ now: clock().now });
    const mounted = fakeFetch<string>();
    const idle = fakeFetch<string>();
    store.subscribe("montada", mounted.fetch, noop);
    const off = store.subscribe("sin-montar", idle.fetch, noop);
    mounted.calls[0].resolve("m0");
    idle.calls[0].resolve("i0");
    await flush();
    off();
    let seen = 0;
    store.onGeneration(() => seen++);

    store.setHidden(true);
    for (let g = 1; g <= 5; g++) store.setGeneration(g);
    store.setHidden(false);

    expect(mounted.calls).toHaveLength(2);
    expect(idle.calls).toHaveLength(1);
    expect(seen).toBe(1);
    mounted.calls[1].resolve("m5");
    await flush();
    expect(store.snapshot("montada").data).toBe("m5");
  });

  it("volver a visible sin avisos pendientes no pide nada ni avisa", async () => {
    const store = createQueryStore({ now: clock().now });
    const q = fakeFetch<string>();
    store.subscribe("montada", q.fetch, noop);
    q.calls[0].resolve("v0");
    await flush();
    let seen = 0;
    store.onGeneration(() => seen++);

    store.setHidden(true);
    store.setHidden(false);
    store.setHidden(false);

    expect(q.calls).toHaveLength(1);
    expect(seen).toBe(0);
  });

  it("un segundo setHidden(false) tras revalidar no repite la revalidación", async () => {
    const store = createQueryStore({ now: clock().now });
    const q = fakeFetch<string>();
    store.subscribe("montada", q.fetch, noop);
    let seen = 0;
    store.onGeneration(() => seen++);
    store.setHidden(true);
    store.setGeneration(1);
    store.setHidden(false);
    store.setHidden(false);
    expect(q.calls).toHaveLength(2);
    expect(seen).toBe(1);
  });

  it("oculta, «Reintentar» y las suscripciones nuevas esperan a que vuelva a ser visible", async () => {
    const store = createQueryStore({ now: clock().now });
    const retried = fakeFetch<string>();
    const fresh = fakeFetch<string>();
    store.subscribe("reintentar", retried.fetch, noop);
    retried.calls[0].reject("fallo");
    await flush();

    store.setHidden(true);
    store.invalidate("reintentar");
    store.subscribe("nueva", fresh.fetch, noop);
    expect(retried.calls).toHaveLength(1);
    expect(fresh.calls).toHaveLength(0);

    store.setHidden(false);
    expect(retried.calls).toHaveLength(2);
    expect(fresh.calls).toHaveLength(1);
  });

  it("visible, setHidden(false) no altera el comportamiento normal", () => {
    const store = createQueryStore({ now: clock().now });
    const q = fakeFetch<string>();
    store.setHidden(false);
    store.subscribe("montada", q.fetch, noop);
    store.setGeneration(1);
    expect(q.calls).toHaveLength(2);
  });

  it("ocultar dos veces no avisa de la generación pendiente hasta mostrarse", () => {
    const store = createQueryStore({ now: clock().now });
    let seen = 0;
    store.onGeneration(() => seen++);
    store.setHidden(true);
    store.setGeneration(1);
    store.setHidden(true);
    expect(seen).toBe(0);
  });

  it("cada ciclo ocultar/mostrar avisa solo si hubo cambios en ese ciclo", () => {
    const store = createQueryStore({ now: clock().now });
    let seen = 0;
    store.onGeneration(() => seen++);
    store.setHidden(true);
    store.setGeneration(1);
    store.setHidden(false);
    store.setHidden(true);
    store.setHidden(false);
    expect(seen).toBe(1);
  });

  it("visible, setHidden(false) no vuelve a pedir lo que caducó por tiempo", async () => {
    const c = clock();
    const store = createQueryStore({ now: c.now, staleMs: 10 });
    const q = fakeFetch<string>();
    store.subscribe("montada", q.fetch, noop);
    q.calls[0].resolve("v0");
    await flush();
    c.advance(100);
    store.setHidden(false);
    expect(q.calls).toHaveLength(1);
  });
});

describe("respuestas iguales", () => {
  it("una respuesta igual a la guardada conserva la instantánea y no avisa a los suscriptores", async () => {
    const store = createQueryStore({ now: clock().now });
    const f = fakeFetch<{ a: number[] }>();
    let notified = 0;
    store.subscribe("a", f.fetch, () => notified++);
    f.calls[0].resolve({ a: [1, 2] });
    await flush();
    const before = store.snapshot("a");
    store.setGeneration(1);
    f.calls[1].resolve({ a: [1, 2] });
    await flush();
    expect(store.snapshot("a")).toBe(before);
    expect(notified).toBe(1);
  });

  it("una respuesta distinta sí se publica y avisa", async () => {
    const store = createQueryStore({ now: clock().now });
    const f = fakeFetch<{ a: number[] }>();
    let notified = 0;
    store.subscribe("a", f.fetch, () => notified++);
    f.calls[0].resolve({ a: [1, 2] });
    await flush();
    store.setGeneration(1);
    f.calls[1].resolve({ a: [1, 3] });
    await flush();
    expect(store.snapshot("a").data).toEqual({ a: [1, 3] });
    expect(notified).toBe(2);
  });

  it("una respuesta igual tras un error se publica para borrar el error", async () => {
    const store = createQueryStore({ now: clock().now });
    const f = fakeFetch<string>();
    store.subscribe("a", f.fetch, noop);
    f.calls[0].resolve("x");
    await flush();
    store.setGeneration(1);
    f.calls[1].reject(new Error("caído"));
    await flush();
    store.setGeneration(2);
    f.calls[2].resolve("x");
    await flush();
    expect(store.snapshot("a")).toEqual({ data: "x", error: null });
  });

  it("la respuesta igual sigue contando como fresca: no se vuelve a pedir al suscribirse", async () => {
    const store = createQueryStore({ now: clock().now });
    const f = fakeFetch<string>();
    const off = store.subscribe("a", f.fetch, noop);
    f.calls[0].resolve("x");
    await flush();
    store.setGeneration(1);
    f.calls[1].resolve("x");
    await flush();
    off();
    store.subscribe("a", f.fetch, noop);
    expect(f.calls).toHaveLength(2);
  });
});

describe("promesa de invalidate", () => {
  it("se resuelve al terminar la petición aunque la respuesta sea igual y no avise", async () => {
    const store = createQueryStore({ now: clock().now });
    const f = fakeFetch<string>();
    let notified = 0;
    store.subscribe("a", f.fetch, () => notified++);
    f.calls[0].resolve("x");
    await flush();
    let done = false;
    void store.invalidate("a").then(() => (done = true));
    await flush();
    expect(done).toBe(false);
    f.calls[1].resolve("x");
    await flush();
    expect(done).toBe(true);
    expect(notified).toBe(1);
  });

  it("sin suscriptores se resuelve al momento sin pedir nada", async () => {
    const store = createQueryStore({ now: clock().now });
    const f = fakeFetch<string>();
    store.subscribe("a", f.fetch, noop)();
    await expect(store.invalidate("a")).resolves.toBeUndefined();
    await expect(store.invalidate("nada")).resolves.toBeUndefined();
    expect(f.calls).toHaveLength(1);
  });
});

describe("consultas no vivas", () => {
  const NOT_LIVE = { live: false };

  it("los avisos de datos no vuelven a pedir una consulta no viva montada", async () => {
    const store = createQueryStore({ now: clock().now });
    const f = fakeFetch<string>();
    store.subscribe("a", f.fetch, noop, NOT_LIVE);
    f.calls[0].resolve("x");
    await flush();
    store.setGeneration(1);
    store.setGeneration(2);
    expect(f.calls).toHaveLength(1);
  });

  it("tampoco al volver a suscribirse tras un aviso", async () => {
    const store = createQueryStore({ now: clock().now });
    const f = fakeFetch<string>();
    store.subscribe("a", f.fetch, noop, NOT_LIVE)();
    f.calls[0].resolve("x");
    await flush();
    store.setGeneration(1);
    store.subscribe("a", f.fetch, noop, NOT_LIVE);
    expect(f.calls).toHaveLength(1);
    expect(store.snapshot("a").data).toBe("x");
  });

  it("invalidateAll e invalidate sí la vuelven a pedir", async () => {
    const store = createQueryStore({ now: clock().now });
    const f = fakeFetch<string>();
    store.subscribe("a", f.fetch, noop, NOT_LIVE);
    f.calls[0].resolve("x");
    await flush();
    store.invalidateAll();
    expect(f.calls).toHaveLength(2);
    f.calls[1].resolve("y");
    await flush();
    void store.invalidate("a");
    expect(f.calls).toHaveLength(3);
  });

  it("con staleMs propio se vuelve a pedir con el primer aviso tras caducar, no antes", async () => {
    const c = clock();
    const store = createQueryStore({ now: c.now });
    const f = fakeFetch<string>();
    store.subscribe("a", f.fetch, noop, { live: false, staleMs: 60_000 });
    f.calls[0].resolve("x");
    await flush();
    c.advance(30_000);
    store.setGeneration(1);
    expect(f.calls).toHaveLength(1);
    c.advance(30_000);
    store.setGeneration(2);
    expect(f.calls).toHaveLength(2);
  });

  it("las vivas siguen recargándose con cada aviso junto a las no vivas", async () => {
    const store = createQueryStore({ now: clock().now });
    const live = fakeFetch<string>();
    const still = fakeFetch<string>();
    store.subscribe("viva", live.fetch, noop);
    store.subscribe("quieta", still.fetch, noop, NOT_LIVE);
    live.calls[0].resolve("x");
    still.calls[0].resolve("y");
    await flush();
    store.setGeneration(1);
    expect(live.calls).toHaveLength(2);
    expect(still.calls).toHaveLength(1);
  });
});
