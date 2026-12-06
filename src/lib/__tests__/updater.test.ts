import { describe, expect, it } from "vitest";
import { createUpdater, updatesEnabled, type DownloadEvent, type UpdateLike, type UpdaterState } from "../updater";

describe("updatesEnabled", () => {
  it.each([
    [false, true, true],
    [true, true, false],
    [false, false, false],
    [true, false, false],
  ])("dev=%s, dentro de Tauri=%s → %s", (dev, inTauri, expected) => {
    expect(updatesEnabled(dev, inTauri ? { __TAURI_INTERNALS__: {} } : {})).toBe(expected);
  });
});

/** Actualización falsa: emite los eventos indicados y termina, o falla con `error`. */
class FakeUpdate implements UpdateLike {
  installs = 0;
  constructor(
    readonly version: string,
    private events: DownloadEvent[] = [],
    private error?: Error,
  ) {}
  async downloadAndInstall(onEvent?: (e: DownloadEvent) => void) {
    this.installs++;
    for (const e of this.events) onEvent?.(e);
    if (this.error) throw this.error;
  }
}

function setup(opts: { update?: UpdateLike | null; checkError?: Error; relaunchError?: Error } = {}) {
  const calls = { check: 0, relaunch: 0 };
  const logged: unknown[] = [];
  const updater = createUpdater({
    check: async () => {
      calls.check++;
      if (opts.checkError) throw opts.checkError;
      return opts.update ?? null;
    },
    relaunch: async () => {
      calls.relaunch++;
      if (opts.relaunchError) throw opts.relaunchError;
    },
    log: (e) => logged.push(e),
  });
  const states: UpdaterState[] = [];
  updater.subscribe(() => states.push(updater.getState()));
  return { updater, calls, logged, states };
}

describe("createUpdater", () => {
  it("empieza sin aviso", () => {
    expect(setup().updater.getState()).toEqual({ status: "idle" });
  });

  it("sin actualización no muestra nada", async () => {
    const { updater, calls, logged } = setup({ update: null });
    await updater.start();
    expect(calls.check).toBe(1);
    expect(updater.getState()).toEqual({ status: "idle" });
    expect(logged).toEqual([]);
  });

  it("con actualización avisa de la versión", async () => {
    const { updater, states } = setup({ update: new FakeUpdate("2.1.0") });
    await updater.start();
    expect(updater.getState()).toEqual({ status: "available", version: "2.1.0" });
    expect(states).toEqual([{ status: "available", version: "2.1.0" }]);
  });

  it("un error al comprobar se registra y no avisa", async () => {
    const error = new Error("sin red");
    const { updater, logged } = setup({ checkError: error });
    await expect(updater.start()).resolves.toBeUndefined();
    expect(updater.getState()).toEqual({ status: "idle" });
    expect(logged).toEqual([error]);
  });

  it("start solo comprueba una vez", async () => {
    const { updater, calls } = setup({ update: new FakeUpdate("2.1.0") });
    await Promise.all([updater.start(), updater.start()]);
    await updater.start();
    expect(calls.check).toBe(1);
  });

  it("Más tarde oculta el aviso sin descargar", async () => {
    const update = new FakeUpdate("2.1.0");
    const { updater } = setup({ update });
    await updater.start();
    updater.dismiss();
    expect(updater.getState()).toEqual({ status: "idle" });
    await updater.install();
    expect(update.installs).toBe(0);
  });

  it("Actualizar descarga con progreso y reinicia", async () => {
    const update = new FakeUpdate("2.1.0", [
      { event: "Started", data: { contentLength: 200 } },
      { event: "Progress", data: { chunkLength: 1 } },
      { event: "Progress", data: { chunkLength: 49 } },
      { event: "Progress", data: { chunkLength: 149 } },
      { event: "Progress", data: { chunkLength: 1 } },
      { event: "Finished" },
    ]);
    const { updater, calls, states } = setup({ update });
    await updater.start();
    await updater.install();
    expect(update.installs).toBe(1);
    expect(calls.relaunch).toBe(1);
    expect(states.slice(1)).toEqual([
      { status: "downloading", version: "2.1.0", progress: null },
      { status: "downloading", version: "2.1.0", progress: 0 },
      { status: "downloading", version: "2.1.0", progress: 25 },
      { status: "downloading", version: "2.1.0", progress: 99 },
      { status: "downloading", version: "2.1.0", progress: 100 },
    ]);
  });

  it("sin tamaño conocido el progreso es indeterminado", async () => {
    const update = new FakeUpdate("2.1.0", [
      { event: "Started", data: {} },
      { event: "Progress", data: { chunkLength: 10 } },
    ]);
    const { updater, states } = setup({ update });
    await updater.start();
    await updater.install();
    expect(states.slice(1)).toEqual([{ status: "downloading", version: "2.1.0", progress: null }]);
  });

  it("un error en la descarga se registra, quita el aviso y no reinicia", async () => {
    const error = new Error("firma inválida");
    const { updater, calls, logged } = setup({ update: new FakeUpdate("2.1.0", [], error) });
    await updater.start();
    await expect(updater.install()).resolves.toBeUndefined();
    expect(updater.getState()).toEqual({ status: "idle" });
    expect(calls.relaunch).toBe(0);
    expect(logged).toEqual([error]);
  });

  it("un error al reiniciar se registra y quita el aviso", async () => {
    const error = new Error("no reinicia");
    const { updater, logged } = setup({ update: new FakeUpdate("2.1.0"), relaunchError: error });
    await updater.start();
    await updater.install();
    expect(updater.getState()).toEqual({ status: "idle" });
    expect(logged).toEqual([error]);
  });

  it("sin actualización, Actualizar no hace nada", async () => {
    const { updater, calls } = setup({ update: null });
    await updater.start();
    await updater.install();
    expect(calls.relaunch).toBe(0);
    expect(updater.getState()).toEqual({ status: "idle" });
  });

  it("pulsar Actualizar dos veces descarga una sola vez", async () => {
    const update = new FakeUpdate("2.1.0");
    const { updater, calls } = setup({ update });
    await updater.start();
    await Promise.all([updater.install(), updater.install()]);
    expect(update.installs).toBe(1);
    expect(calls.relaunch).toBe(1);
  });

  it("Más tarde no interrumpe una descarga en curso", async () => {
    let release!: () => void;
    const update: UpdateLike = {
      version: "2.1.0",
      downloadAndInstall: () => new Promise<void>((r) => (release = r)),
    };
    const { updater } = setup({ update });
    await updater.start();
    const installing = updater.install();
    updater.dismiss();
    expect(updater.getState()).toEqual({ status: "downloading", version: "2.1.0", progress: null });
    release();
    await installing;
  });

  it("al darse de baja deja de recibir cambios", async () => {
    const { updater } = setup({ update: new FakeUpdate("2.1.0") });
    let seen = 0;
    const off = updater.subscribe(() => seen++);
    off();
    await updater.start();
    expect(seen).toBe(0);
  });
});
