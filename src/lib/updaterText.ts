import { t } from "./i18n";
import type { UpdaterState } from "./updater";

export type InstallingState = Extract<UpdaterState, { status: "downloading" | "restarting" }>;

export const isInstalling = (s: UpdaterState): s is InstallingState => s.status === "downloading" || s.status === "restarting";

/** «Descargando…», «Descargando… 42%» o «Reiniciando…», igual en la barra lateral y en Ajustes. */
export const installingText = (s: InstallingState) =>
  s.status === "restarting" ? t("Reiniciando…") : s.progress === null ? t("Descargando…") : t("Descargando… {pct}", { pct: `${s.progress}%` });
