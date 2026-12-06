export type DownloadEvent =
  | { event: "Started"; data: { contentLength?: number } }
  | { event: "Progress"; data: { chunkLength: number } }
  | { event: "Finished" };

export interface UpdateLike {
  version: string;
  downloadAndInstall(onEvent?: (e: DownloadEvent) => void): Promise<void>;
}

export type UpdaterState =
  | { status: "idle" }
  | { status: "available"; version: string }
  | { status: "downloading"; version: string; progress: number | null };

export interface UpdaterDeps {
  check: () => Promise<UpdateLike | null>;
  relaunch: () => Promise<void>;
  log: (e: unknown) => void;
}

const IDLE: UpdaterState = { status: "idle" };

/** Solo la app instalada busca actualizaciones: ni `npm run dev` ni el navegador con datos de ejemplo. */
export const updatesEnabled = (dev: boolean, win: object) => !dev && "__TAURI_INTERNALS__" in win;

export function createUpdater({ check, relaunch, log }: UpdaterDeps) {
  let state = IDLE;
  let update: UpdateLike | null = null;
  let checking: Promise<void> | null = null;
  const listeners = new Set<() => void>();

  const set = (next: UpdaterState) => {
    state = next;
    listeners.forEach((l) => l());
  };

  async function runCheck() {
    try {
      update = await check();
      if (update) set({ status: "available", version: update.version });
    } catch (e) {
      log(e);
    }
  }

  async function install() {
    if (state.status !== "available" || !update) return;
    const { version } = update;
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
      await update.downloadAndInstall((e) => {
        if (e.event === "Started") {
          total = e.data.contentLength ?? 0;
          if (total > 0) progress(0);
        } else if (e.event === "Progress" && total > 0) {
          received += e.data.chunkLength;
          progress(Math.floor((received / total) * 100));
        }
      });
      await relaunch();
    } catch (e) {
      log(e);
      set(IDLE);
    }
  }

  return {
    getState: () => state,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    start: () => (checking ??= runCheck()),
    install,
    dismiss() {
      if (state.status === "available") set(IDLE);
    },
  };
}
