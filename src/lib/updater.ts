export type DownloadEvent =
  | { event: "Started"; data: { contentLength?: number } }
  | { event: "Progress"; data: { chunkLength: number } }
  | { event: "Finished" };

export interface UpdateLike {
  version: string;
  /** Fecha de publicación (RFC 3339, `pub_date` de latest.json), si el servidor la da. */
  date?: string;
  downloadAndInstall(onEvent?: (e: DownloadEvent) => void): Promise<void>;
}

export type UpdaterState =
  /** Sin comprobar: en desarrollo o en el navegador nunca se comprueba. */
  | { status: "idle" }
  | { status: "checking" }
  | { status: "upToDate" }
  | { status: "error" }
  /** `dismissed`: se pulsó «Más tarde»; se oculta el aviso lateral pero Ajustes sigue ofreciéndola. */
  | { status: "available"; version: string; date?: string; dismissed: boolean }
  /** `progress`: porcentaje entero 0–100, o null si se desconoce el tamaño de la descarga. */
  | { status: "downloading"; version: string; progress: number | null }
  /** Descarga instalada; falta reiniciar la app. */
  | { status: "restarting"; version: string };

type Status = UpdaterState["status"];

export interface UpdaterDeps {
  check: () => Promise<UpdateLike | null>;
  relaunch: () => Promise<void>;
  log: (e: unknown) => void;
}

/** Solo la app instalada busca actualizaciones: ni `npm run dev` ni el navegador con datos de ejemplo. */
export const updatesEnabled = (dev: boolean, win: object) => !dev && "__TAURI_INTERNALS__" in win;

const availableFrom = ({ version, date }: UpdateLike): UpdaterState => ({
  status: "available",
  version,
  ...(date !== undefined && { date }),
  dismissed: false,
});

export function createUpdater({ check, relaunch, log }: UpdaterDeps) {
  let state: UpdaterState = { status: "idle" };
  let update: UpdateLike | null = null;
  let pending: Promise<void> | null = null;
  const listeners = new Set<() => void>();

  const set = (next: UpdaterState) => {
    state = next;
    listeners.forEach((l) => l());
  };

  async function runCheck() {
    try {
      update = await check();
      set(update ? availableFrom(update) : { status: "upToDate" });
    } catch (e) {
      log(e);
      set({ status: "error" });
    }
  }

  /** Solo arranca `run` desde los estados `from` y sin otra comprobación en curso: nunca hay dos a la vez. */
  const runFrom = (from: Status[], run: () => Promise<void>) => () => {
    if (pending || !from.includes(state.status)) return pending ?? Promise.resolve();
    pending = run().finally(() => {
      pending = null;
    });
    return pending;
  };

  const checkFrom = (...from: Status[]) =>
    runFrom(from, () => {
      set({ status: "checking" });
      return runCheck();
    });

  const pollable: Status[] = ["upToDate", "error", "available"];

  /** Comprobación silenciosa: no pasa por `checking` y un fallo no tapa lo que ya se mostraba. */
  async function runPoll() {
    try {
      const found = await check();
      if (!pollable.includes(state.status)) return;
      if (found) {
        update = found;
        if (state.status !== "available" || state.version !== found.version) set(availableFrom(found));
      } else if (state.status === "error") {
        set({ status: "upToDate" });
      }
    } catch (e) {
      log(e);
    }
  }

  async function install() {
    if (state.status !== "available" || !update) return;
    const target = update;
    const { version } = target;
    let total = 0;
    let received = 0;
    let shown: number | null = null;
    const progress = (value: number) => {
      if (value === shown) return;
      shown = value;
      set({ status: "downloading", version, progress: value });
    };
    set({ status: "downloading", version, progress: null });
    try {
      await target.downloadAndInstall((e) => {
        if (e.event === "Started") {
          total = e.data.contentLength ?? 0;
          if (total > 0) progress(0);
        } else if (e.event === "Progress" && total > 0) {
          received += e.data.chunkLength;
          progress(Math.floor((received / total) * 100));
        }
      });
      set({ status: "restarting", version });
      await relaunch();
    } catch (e) {
      log(e);
      set(availableFrom(target));
    }
  }

  return {
    getState: () => state,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    start: checkFrom("idle"),
    retry: checkFrom("error", "upToDate"),
    poll: runFrom(pollable, runPoll),
    install,
    dismiss() {
      if (state.status === "available") set({ ...state, dismissed: true });
    },
  };
}
