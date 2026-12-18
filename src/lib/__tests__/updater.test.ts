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
    readonly date?: string,
  ) {}
  async downloadAndInstall(onEvent?: (e: DownloadEvent) => void) {
    this.installs++;
    for (const e of this.events) onEvent?.(e);
    if (this.error) throw this.error;
  }
}

/** `checks` da la respuesta de cada comprobación en orden (la última se repite); un Error hace fallar esa comprobación. */
function setup(opts: { update?: UpdateLike | null; checkError?: Error; checks?: (UpdateLike | null | Error)[]; relaunchError?: Error } = {}) {
  const calls = { check: 0, relaunch: 0 };
  const logged: unknown[] = [];
  const statesAtRelaunch: UpdaterState[] = [];
  const answers = opts.checks ?? [opts.checkError ?? opts.update ?? null];
  const updater = createUpdater({
    check: async () => {
      const answer = answers[Math.min(calls.check++, answers.length - 1)];
      if (answer instanceof Error) throw answer;
      return answer;
    },
    relaunch: async () => {
      calls.relaunch++;
      statesAtRelaunch.push(updater.getState());
      if (opts.relaunchError) throw opts.relaunchError;
    },
    log: (e) => logged.push(e),
  });
  const states: UpdaterState[] = [];
  updater.subscribe(() => states.push(updater.getState()));
  return { updater, calls, logged, states, statesAtRelaunch };
}

const AVAILABLE: UpdaterState = { status: "available", version: "2.1.0", dismissed: false };

describe("createUpdater: comprobación", () => {
  it("empieza sin comprobar", () => {
    expect(setup().updater.getState()).toEqual({ status: "idle" });
  });

  it("mientras comprueba está buscando", () => {
    const { updater } = setup({ update: null });
    void updater.start();
    expect(updater.getState()).toEqual({ status: "checking" });
  });

  it("sin actualización queda al día", async () => {
    const { updater, calls, logged, states } = setup({ update: null });
    await updater.start();
    expect(calls.check).toBe(1);
    expect(states).toEqual([{ status: "checking" }, { status: "upToDate" }]);
    expect(logged).toEqual([]);
  });

  it("con actualización avisa de la versión y su fecha", async () => {
    const { updater, states } = setup({ update: new FakeUpdate("2.1.0", [], undefined, "2026-12-01T10:00:00Z") });
    await updater.start();
    expect(states).toEqual([{ status: "checking" }, { ...AVAILABLE, date: "2026-12-01T10:00:00Z" }]);
  });

  it("con actualización sin fecha no inventa una", async () => {
    const { updater } = setup({ update: new FakeUpdate("2.1.0") });
    await updater.start();
    expect(updater.getState()).toStrictEqual({ status: "available", version: "2.1.0", dismissed: false });
  });

  it("un error al comprobar se registra y queda en error", async () => {
    const error = new Error("sin red");
    const { updater, logged } = setup({ checkError: error });
    await expect(updater.start()).resolves.toBeUndefined();
    expect(updater.getState()).toEqual({ status: "error" });
    expect(logged).toEqual([error]);
  });

  it("start solo comprueba una vez aunque se llame varias", async () => {
    const { updater, calls } = setup({ update: null });
    await Promise.all([updater.start(), updater.start()]);
    await updater.start();
    expect(calls.check).toBe(1);
  });

  it("tras un error, Buscar de nuevo vuelve a comprobar", async () => {
    const { updater, calls, states } = setup({ checks: [new Error("sin red"), new FakeUpdate("2.1.0")] });
    await updater.start();
    await updater.retry();
    expect(calls.check).toBe(2);
    expect(states).toEqual([{ status: "checking" }, { status: "error" }, { status: "checking" }, AVAILABLE]);
  });

  it("estando al día también se puede volver a comprobar", async () => {
    const { updater, calls } = setup({ checks: [null, new FakeUpdate("2.1.0")] });
    await updater.start();
    await updater.retry();
    expect(calls.check).toBe(2);
    expect(updater.getState()).toEqual(AVAILABLE);
  });

  it("nunca hay dos comprobaciones a la vez", async () => {
    const { updater, calls } = setup({ checks: [new Error("sin red"), null] });
    await updater.start();
    await Promise.all([updater.retry(), updater.retry(), updater.start()]);
    expect(calls.check).toBe(2);
  });

  it("antes de comprobar o con una versión disponible, retry no hace nada", async () => {
    const { updater, calls } = setup({ update: new FakeUpdate("2.1.0") });
    await updater.retry();
    expect(calls.check).toBe(0);
    await updater.start();
    await updater.retry();
    expect(calls.check).toBe(1);
  });
});

describe("createUpdater: Más tarde", () => {
  it("oculta el aviso pero conserva la actualización", async () => {
    const update = new FakeUpdate("2.1.0");
    const { updater } = setup({ update });
    await updater.start();
    updater.dismiss();
    expect(updater.getState()).toEqual({ ...AVAILABLE, dismissed: true });
    expect(update.installs).toBe(0);
  });

  it("después se puede actualizar igualmente", async () => {
    const update = new FakeUpdate("2.1.0");
    const { updater, calls } = setup({ update });
    await updater.start();
    updater.dismiss();
    await updater.install();
    expect(update.installs).toBe(1);
    expect(calls.relaunch).toBe(1);
  });

  it("no interrumpe una descarga en curso", async () => {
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

  it("sin actualización no hace nada", async () => {
    const { updater } = setup({ update: null });
    await updater.start();
    updater.dismiss();
    expect(updater.getState()).toEqual({ status: "upToDate" });
  });
});

describe("createUpdater: instalación", () => {
  it("descarga con progreso en porcentaje (0, intermedio, 100) y reinicia", async () => {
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
    expect(states.slice(2)).toEqual([
      { status: "downloading", version: "2.1.0", progress: null },
      { status: "downloading", version: "2.1.0", progress: 0 },
      { status: "downloading", version: "2.1.0", progress: 25 },
      { status: "downloading", version: "2.1.0", progress: 99 },
      { status: "downloading", version: "2.1.0", progress: 100 },
      { status: "restarting", version: "2.1.0" },
    ]);
  });

  it("solo pasa a reiniciando cuando la descarga ha terminado, antes de reiniciar", async () => {
    const { updater, statesAtRelaunch } = setup({ update: new FakeUpdate("2.1.0") });
    await updater.start();
    await updater.install();
    expect(statesAtRelaunch).toEqual([{ status: "restarting", version: "2.1.0" }]);
  });

  it("sin tamaño conocido el progreso es indeterminado", async () => {
    const update = new FakeUpdate("2.1.0", [
      { event: "Started", data: {} },
      { event: "Progress", data: { chunkLength: 10 } },
    ]);
    const { updater, states } = setup({ update });
    await updater.start();
    await updater.install();
    expect(states.slice(2)).toEqual([
      { status: "downloading", version: "2.1.0", progress: null },
      { status: "restarting", version: "2.1.0" },
    ]);
  });

  it("un error en la descarga se registra, vuelve a disponible y no reinicia", async () => {
    const error = new Error("firma inválida");
    const { updater, calls, logged } = setup({ update: new FakeUpdate("2.1.0", [], error, "2026-12-01T10:00:00Z") });
    await updater.start();
    updater.dismiss();
    await expect(updater.install()).resolves.toBeUndefined();
    expect(updater.getState()).toEqual({ ...AVAILABLE, date: "2026-12-01T10:00:00Z" });
    expect(calls.relaunch).toBe(0);
    expect(logged).toEqual([error]);
  });

  it("tras un error en la descarga se puede reintentar", async () => {
    const update = new FakeUpdate("2.1.0", [], new Error("firma inválida"));
    const { updater } = setup({ update });
    await updater.start();
    await updater.install();
    await updater.install();
    expect(update.installs).toBe(2);
  });

  it("un error al reiniciar se registra y vuelve a disponible", async () => {
    const error = new Error("no reinicia");
    const { updater, logged } = setup({ update: new FakeUpdate("2.1.0"), relaunchError: error });
    await updater.start();
    await updater.install();
    expect(updater.getState()).toEqual(AVAILABLE);
    expect(logged).toEqual([error]);
  });

  it("sin actualización, Actualizar no hace nada", async () => {
    const { updater, calls } = setup({ update: null });
    await updater.start();
    await updater.install();
    expect(calls.relaunch).toBe(0);
    expect(updater.getState()).toEqual({ status: "upToDate" });
  });

  it("pulsar Actualizar dos veces descarga una sola vez", async () => {
    const update = new FakeUpdate("2.1.0");
    const { updater, calls } = setup({ update });
    await updater.start();
    await Promise.all([updater.install(), updater.install()]);
    expect(update.installs).toBe(1);
    expect(calls.relaunch).toBe(1);
  });
});

describe("createUpdater: suscripción", () => {
  it("al darse de baja deja de recibir cambios", async () => {
    const { updater } = setup({ update: new FakeUpdate("2.1.0") });
    let seen = 0;
    const off = updater.subscribe(() => seen++);
    off();
    await updater.start();
    expect(seen).toBe(0);
  });
});
