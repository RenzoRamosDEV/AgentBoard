import { useCallback, useEffect, useState, type ReactNode } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { listen } from "@tauri-apps/api/event";
import { api, REBUILD_STATUS, type AgentRow, type DataInfo, type RebuildStatus, type Settings as S, type SettingsPatch } from "../../lib/api";
import { fmt } from "../../lib/format";
import { LANGS, msg, resolveLang, t, tn, type Lang } from "../../lib/i18n";
import { useQuery } from "../../lib/query";
import { useUpdater } from "../../lib/useUpdater";
import { installingText, isInstalling } from "../../lib/updaterText";
import { Card } from "../../components/Card";
import { Dialog, Segmented, Switch } from "../../components/controls";
import type { ScreenProps } from "../../app/App";
import { ScreenHeader } from "../common";
import type { ThemeId } from "../../lib/accent";
import { Appearance } from "./Appearance";
import { GithubAccountSection } from "./GithubAccountSection";
import { SettingsTransfer } from "./SettingsTransfer";
import { SourcesStatusSection } from "./SourcesStatusSection";

const SECTIONS = [
  { id: "apariencia", title: msg("Apariencia") },
  { id: "general", title: msg("General") },
  { id: "datos", title: msg("Datos y privacidad") },
  { id: "fuentes", title: msg("Estado de las fuentes") },
  { id: "github", title: msg("Cuenta de GitHub") },
  { id: "presupuesto", title: msg("Presupuesto") },
  { id: "copia", title: msg("Copia de ajustes") },
  { id: "acerca", title: msg("Acerca de") },
];


/** Importe en USD: vacío → `null`; no numérico o ≤ 0 → `undefined` (no válido). */
export function parseUsd(text: string): number | null | undefined {
  const s = text.trim().replace(",", ".");
  if (!s) return null;
  const n = Number(s.replace(/^\$/, ""));
  return Number.isFinite(n) && n > 0 ? n : undefined;
}

function Section({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  return (
    <Card className="settings-section">
      <section id={id} aria-labelledby={`${id}-title`}>
        <h2 id={`${id}-title`} className="card-title settings-title">
          {t(title)}
        </h2>
        {children}
      </section>
    </Card>
  );
}

function General({ settings, save }: { settings: S; save: (p: Partial<S>) => void }) {
  const langs = LANGS.filter((l) => l.value !== "system") as { value: Lang; label: string }[];
  return <Segmented<Lang> label={t("Idioma")} value={resolveLang(settings.language)} onChange={(language) => save({ language })} options={langs.map((l) => ({ value: l.value, label: l.label }))} />;
}

/** Estado de la reconstrucción de la caché según el backend, y cómo pedir una. */
function useRebuild() {
  const [status, setStatus] = useState<RebuildStatus>({ state: "idle" });
  useEffect(() => {
    let mounted = true;
    // La consulta inicial no pisa lo que ya llegó por aviso o al pedir una reconstrucción.
    api.rebuildStatus().then(
      (s) => mounted && setStatus((prev) => (prev.state === "idle" ? s : prev)),
      () => {},
    );
    const off = listen<RebuildStatus>(REBUILD_STATUS, (e) => setStatus(e.payload));
    return () => {
      mounted = false;
      void off.then((f) => f());
    };
  }, []);
  const start = () => {
    setStatus({ state: "running" });
    api.rebuildCache().catch((e: unknown) => setStatus({ state: "failed", error: String(e) }));
  };
  return { status, start };
}

function Data({ settings, save }: { settings: S; save: (p: Partial<S>) => void }) {
  const agents = useQuery<AgentRow[]>("list_agents", "{}", () => api.agents({}));
  const info = useQuery<DataInfo>("get_data_info", "", () => api.dataInfo());
  const [confirm, setConfirm] = useState(false);
  const rebuild = useRebuild();
  const running = rebuild.status.state === "running";
  return (
    <div className="settings-stack">
      <Switch label={t("Solo en memoria: no guarda la caché en disco")} checked={settings.memoryOnly} onChange={(memoryOnly) => save({ memoryOnly })} />
      <div>
        <Switch label={t("Conservar el historial aunque se borren los logs")} checked={settings.keepHistory} onChange={(keepHistory) => save({ keepHistory })} />
        <p className="muted">{t("Guarda el gasto y las sesiones ya leídos aunque el agente borre o rote sus logs. «Reconstruir caché» lo borra.")}</p>
      </div>
      <div>
        <p className="field-label">{t("Carpetas de logs detectadas")}</p>
        <ul className="folders">
          {(agents.data ?? []).map((a) => (
            <li key={a.id}>
              <span>{a.name}</span>
              <span className="mono muted">{a.logRoot}</span>
            </li>
          ))}
        </ul>
      </div>
      <div>
        <button type="button" className="btn" disabled={running} onClick={() => setConfirm(true)}>
          {running ? t("Reconstruyendo…") : t("Reconstruir caché…")}
        </button>
      </div>
      {rebuild.status.state === "failed" && (
        <div className="settings-stack">
          <p role="alert" className="field-error">
            {t("No se pudo reconstruir la caché: {error}", { error: rebuild.status.error })}
          </p>
          <div>
            <button type="button" className="btn" onClick={rebuild.start}>
              {t("Reintentar")}
            </button>
          </div>
        </div>
      )}
      <Dialog open={confirm} title={t("Reconstruir la caché")} onClose={() => setConfirm(false)}>
        <p>{tn(info.data?.watchedFiles ?? 0, "Se volverá a leer {n} archivo de logs. Puede tardar un poco; mientras, las cifras pueden estar incompletas.", "Se volverán a leer {n} archivos de logs. Puede tardar un poco; mientras, las cifras pueden estar incompletas.", { n: fmt.int(info.data?.watchedFiles ?? 0) })}</p>
        {settings.keepHistory && <p>{t("Tienes activado «Conservar el historial»: se perderá lo conservado de logs que ya no existen.")}</p>}
        <div className="dialog-actions">
          <button type="button" className="btn" onClick={() => setConfirm(false)}>
            {t("Cancelar")}
          </button>
          <button
            type="button"
            className="btn btn-danger"
            onClick={() => {
              setConfirm(false);
              rebuild.start();
            }}
          >
            {t("Reconstruir")}
          </button>
        </div>
      </Dialog>
    </div>
  );
}

function UsdField({ label, value, onSave }: { label: string; value: number | null; onSave: (v: number | null) => void }) {
  const [text, setText] = useState(value === null ? "" : String(value));
  const [error, setError] = useState(false);
  return (
    <label className="field">
      <span>{label}</span>
      <input
        className={`input ${error ? "input-invalid" : ""}`}
        inputMode="decimal"
        value={text}
        aria-invalid={error}
        onChange={(e) => setText(e.target.value)}
        onBlur={() => {
          const v = parseUsd(text);
          setError(v === undefined);
          if (v !== undefined && v !== value) onSave(v);
        }}
      />
      {error && <span className="field-error">{t("Escribe un importe en USD mayor que 0.")}</span>}
    </label>
  );
}

function Budget({ settings, save }: { settings: S; save: (p: Partial<S>) => void }) {
  return (
    <div className="settings-stack">
      <div className="settings-fields">
        <UsdField label={t("Presupuesto mensual (USD)")} value={settings.monthlyBudget} onSave={(monthlyBudget) => save({ monthlyBudget })} />
        <UsdField label={t("Presupuesto diario (USD)")} value={settings.dailyBudget} onSave={(dailyBudget) => save({ dailyBudget })} />
      </div>
      <Switch label={t("Avisar al llegar al 80%")} checked={settings.alertAt80} onChange={(alertAt80) => save({ alertAt80 })} />
      <Switch label={t("Mostrar el gasto de hoy en la bandeja")} checked={settings.trayShowsToday} onChange={(trayShowsToday) => save({ trayShowsToday })} />
      <p className="note">{t("Se añade al texto que aparece al pasar el ratón sobre el icono de la bandeja.")}</p>
    </div>
  );
}

/** Fecha de publicación con el formato del idioma activo; null si falta o no es válida. */
function releaseDate(date: string | undefined): string | null {
  const ts = date === undefined ? NaN : Date.parse(date);
  return Number.isFinite(ts) ? fmt.date(ts) : null;
}

function UpdateStatus() {
  const { state, install, retry } = useUpdater();
  if (isInstalling(state)) return <span className="muted">{installingText(state)}</span>;
  switch (state.status) {
    case "checking":
      return <span className="muted">{t("Buscando actualizaciones…")}</span>;
    case "upToDate":
      return <span className="muted">{t("Tienes la última versión")}</span>;
    case "error":
      return (
        <div className="settings-row">
          <span>{t("No se pudo comprobar si hay actualizaciones")}</span>
          <button type="button" className="btn btn-sm" onClick={retry}>
            {t("Buscar de nuevo")}
          </button>
        </div>
      );
    case "available": {
      const published = releaseDate(state.date);
      return (
        <div className="settings-row">
          <span>
            {published
              ? t("Versión {v} disponible · publicada el {fecha}", { v: state.version, fecha: published })
              : t("Versión {v} disponible", { v: state.version })}
          </span>
          <button type="button" className="btn btn-primary btn-sm" onClick={install}>
            {t("Actualizar a {v}", { v: state.version })}
          </button>
        </div>
      );
    }
    default:
      return null;
  }
}

function About() {
  const version = useQuery<string>("app_version", "", () => getVersion());
  return (
    <div className="settings-stack">
      <span>{version.data ? t("Versión {v}", { v: version.data }) : "…"}</span>
      <UpdateStatus />
    </div>
  );
}

export function Settings({ settings, saveSettings, section }: ScreenProps) {
  const save = useCallback((patch: SettingsPatch) => {
    void saveSettings(patch);
  }, [saveSettings]);
  const saveAccent = useCallback((accent: string) => save({ accent }), [save]);
  const saveTheme = useCallback((theme: ThemeId) => save({ theme }), [save]);

  useEffect(() => {
    if (section) document.getElementById(section)?.scrollIntoView?.({ block: "start" });
  }, [section]);

  if (!settings) return <ScreenHeader id="settings" />;
  return (
    <>
      <ScreenHeader id="settings" meta={<span />} />
      <div className="settings">
        <nav className="settings-index" aria-label={t("Secciones de ajustes")}>
          {SECTIONS.map((s) => (
            <a key={s.id} href={`#${s.id}`} className={section === s.id ? "nav-on" : undefined}>
              {t(s.title)}
            </a>
          ))}
        </nav>
        <div className="settings-body">
          <Section id="apariencia" title="Apariencia">
            <Appearance accent={settings.accent} theme={settings.theme} onSave={saveAccent} onSaveTheme={saveTheme} />
          </Section>
          <Section id="general" title="General">
            <General settings={settings} save={save} />
          </Section>
          <Section id="datos" title="Datos y privacidad">
            <Data settings={settings} save={save} />
          </Section>
          <Section id="fuentes" title="Estado de las fuentes">
            <SourcesStatusSection />
          </Section>
          <Section id="github" title="Cuenta de GitHub">
            <GithubAccountSection />
          </Section>
          <Section id="presupuesto" title="Presupuesto">
            <Budget settings={settings} save={save} />
          </Section>
          <Section id="copia" title="Copia de ajustes">
            <SettingsTransfer settings={settings} save={saveSettings} />
          </Section>
          <Section id="acerca" title="Acerca de">
            <About />
          </Section>
        </div>
      </div>
    </>
  );
}
