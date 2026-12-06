import { useT } from "../lib/i18n";
import type { UpdaterState } from "../lib/updater";

/** Aviso discreto de versión nueva; mientras descarga, solo el progreso. */
export function UpdateNotice({ state, onUpdate, onLater }: { state: UpdaterState; onUpdate: () => void; onLater: () => void }) {
  const t = useT();
  if (state.status === "idle") return null;
  return (
    <div className="update-notice" role="status">
      <span className="update-notice-title">{t("Versión {v} disponible", { v: state.version })}</span>
      {state.status === "available" ? (
        <div className="update-notice-actions">
          <button className="button" onClick={onLater}>{t("Más tarde")}</button>
          <button className="button primary" onClick={onUpdate}>{t("Actualizar")}</button>
        </div>
      ) : (
        <span className="muted">{state.progress === null ? t("Descargando…") : t("Descargando… {p} %", { p: state.progress })}</span>
      )}
    </div>
  );
}
