import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, type Language, type Settings } from "../lib/api";
import { createRebuild, isDirty } from "../lib/cache";
import { LANGS, t } from "../lib/i18n";
import { Segmented } from "./Charts";
import { DataSettings } from "./DataSettings";

type Tab = "idioma" | "datos" | "exportar";
const TABS: { id: Tab; label: string }[] = [
  { id: "idioma", label: "Idioma" },
  { id: "datos", label: "Datos" },
  { id: "exportar", label: "Exportar" },
];

/** `ingest://done` del backend, con el oyente ya registrado al resolver. */
const listenDone = async (cb: () => void) => {
  const off = await listen("ingest://done", cb);
  return () => off();
};

/**
 * Ajustes: tema (con vista previa), idioma, datos (caché) y exportar. Lo elegido queda como
 * borrador hasta pulsar Aplicar; «Reconstruir caché» actúa al momento.
 */
export function SettingsDialog({
  settings,
  onSave,
  onClose,
  onExport,
}: {
  settings: Settings;
  onSave: (s: Settings) => Promise<void>;
  onClose: () => void;
  onExport: (format: "csv" | "json") => void;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const [tab, setTab] = useState<Tab>("idioma");
  const [draft, setDraft] = useState<Settings>(settings);
  const dirty = isDirty(draft, settings);
  const [rebuilding, setRebuilding] = useState(false);
  const [rebuildError, setRebuildError] = useState<string | null>(null);
  const rebuild = useRef(createRebuild(api.rebuildCache, listenDone, (s) => setRebuilding(s === "running")));
  useEffect(() => {
    ref.current?.showModal();
    const r = rebuild.current;
    return () => r.dispose();
  }, []);
  const startRebuild = async () => {
    await rebuild.current.start();
    setRebuildError(rebuild.current.error());
  };
  const apply = async () => {
    await onSave(draft);
    onClose();
  };
  return (
    <dialog ref={ref} className="dialog dialog-settings" onClose={onClose}>
      <header className="dialog-head">
        <h2>{t("Ajustes")}</h2>
      </header>

      <div className="settings-tabs" role="tablist">
        {TABS.map((tb) => (
          <button
            key={tb.id}
            type="button"
            role="tab"
            aria-selected={tab === tb.id}
            className={`settings-tab ${tab === tb.id ? "active" : ""}`}
            onClick={() => setTab(tb.id)}
          >
            {t(tb.label)}
          </button>
        ))}
      </div>

      <div className="settings-body" role="tabpanel">
        {tab === "idioma" && (
          <section className="settings-section">
            <div className="settings-intro">
              <p className="intro-desc">{t("El idioma en el que se muestra toda la interfaz.")}</p>
            </div>
            <Segmented value={draft.language} options={LANGS.map((o) => ({ ...o, label: o.value === "system" ? t("Sistema") : o.label }))} onChange={(language: Language) => setDraft({ ...draft, language })} />
            <p className="muted small">{t('"Sistema" usa el idioma de tu escritorio (español, inglés, portugués o francés).')}</p>
          </section>
        )}

        {tab === "datos" && (
          <DataSettings
            memoryOnly={draft.memoryOnly}
            rebuilding={rebuilding}
            error={rebuildError}
            onToggle={(memoryOnly) => setDraft({ ...draft, memoryOnly })}
            onRebuild={startRebuild}
          />
        )}

        {tab === "exportar" && (
          <section className="settings-section">
            <div className="settings-intro">
              <p className="intro-desc">{t("Guarda tus datos en un archivo para usarlos fuera de la app.")}</p>
            </div>
            <div className="export-row">
              <button type="button" className="chip" onClick={() => onExport("csv")}>CSV</button>
              <button type="button" className="chip" onClick={() => onExport("json")}>JSON</button>
            </div>
            <p className="muted small">{t("Descarga los datos del periodo y los filtros actuales.")}</p>
          </section>
        )}
      </div>

      <div className="dialog-actions">
        <button type="button" className="button" onClick={onClose}>
          {t("Cancelar")}
        </button>
        <button type="button" className="button primary" onClick={apply} disabled={!dirty}>
          {t("Aplicar")}
        </button>
      </div>
    </dialog>
  );
}
