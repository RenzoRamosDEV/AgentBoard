import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen as tauriListen } from "@tauri-apps/api/event";
import { api, type BreakdownRow, type Point, type Settings } from "../lib/api";
import { agoParts } from "../lib/ago";
import { relDelta } from "../lib/delta";
import { fmt } from "../lib/format";
import { LangContext, loadLanguage, resolveLang, setLang, t, type Lang } from "../lib/i18n";
import { subscribeTray, type Listen } from "../lib/live";
import { buckets } from "../lib/series";
import { applyThemeAndAccent } from "../lib/theme";
import { todayRanges } from "../lib/today";
// Módulos concretos, no el índice de gráficos ni la barra lateral: el panel carga solo lo que usa.
import { AreaLine } from "../components/charts/lines";
import { ProgressBar } from "../components/charts/simple";
import { Logo } from "../components/Logo";

const HOUR_MS = 3_600_000;
const TOP_PROJECTS = 3;

interface TrayData {
  at: number;
  settings: Settings;
  today: number;
  yesterday: number;
  lastHour: number;
  hourly: Point[];
  projects: BreakdownRow[];
}

async function load(initialSettings: Settings | null): Promise<TrayData> {
  const at = Date.now();
  const r = todayRanges(at);
  const [settings, today, yesterday, lastHour, hourly, projects] = await Promise.all([
    initialSettings ?? api.settings(),
    api.summary({ from: r.today }),
    api.summary({ from: r.yesterday, to: r.sameTimeYesterday }),
    api.summary({ from: at - HOUR_MS }),
    api.timeseries({ from: r.today }, "hour"),
    api.breakdown({ from: r.today }, "project"),
  ]);
  return { at, settings, today: today.costUsd, yesterday: yesterday.costUsd, lastHour: lastHour.costUsd, hourly, projects: projects.slice(0, TOP_PROJECTS) };
}

const openMain = () => void invoke("show_main").catch(() => {});

function updatedText(at: number) {
  const { unit, n } = agoParts(Date.now() - at);
  return t("Actualizado {ago}", { ago: t(unit === "s" ? "hace {n} s" : unit === "min" ? "hace {n} min" : "hace {n} h", { n }) });
}

function Body({ d }: { d: TrayData }) {
  const delta = relDelta(d.today, d.yesterday, false);
  const starts = buckets({ from: todayRanges(d.at).today }, "hour", [], d.at);
  const byHour = new Map(d.hourly.map((p) => [p.ts, p.costUsd]));
  const daily = d.settings.dailyBudget;
  const maxProject = d.projects[0]?.costUsd ?? 0;
  return (
    <>
      <section>
        <p className="tray-label">{t("Gasto de hoy · {fecha}", { fecha: fmt.date(d.at) })}</p>
        <p className="tray-spend">{fmt.usd(d.today)}</p>
        <p className="tray-pace">
          <span>{t("{x}/h ahora", { x: fmt.usd(d.lastHour) })}</span>
          {delta && <span className={`delta delta-${delta.tone}`}>{t("{d} vs ayer a esta hora", { d: delta.text })}</span>}
        </p>
      </section>
      <AreaLine values={starts.map((s) => byHour.get(s) ?? 0)} labels={starts.map((s) => fmt.time(s))} ariaLabel={t("Gasto por horas de hoy")} height={96} format={fmt.usd} />
      {d.projects.length > 0 && (
        <section>
          <h2 className="tray-label">{t("Proyectos de hoy")}</h2>
          {d.projects.map((p) => (
            <div key={p.key || "-"} className="tray-project">
              <span className="ellipsis" data-testid="tray-project">
                {p.key ? p.label : t("(sin proyecto)")}
              </span>
              <span className="tray-project-bar">
                <span style={{ width: `${maxProject > 0 ? (p.costUsd / maxProject) * 100 : 0}%` }} />
              </span>
              <span className="mono">{fmt.usd(p.costUsd)}</span>
            </div>
          ))}
        </section>
      )}
      {daily !== null && (
        <section>
          <h2 className="tray-label">{t("Presupuesto diario")}</h2>
          <ProgressBar value={d.today} max={daily} label={t("Presupuesto diario")} tone={d.today > daily ? "error" : d.today >= daily * 0.8 ? "warning" : "accent"} />
          <p className="note">{t("{x} de {y}", { x: fmt.usd(d.today), y: fmt.usd(daily) })}</p>
        </section>
      )}
    </>
  );
}

/** Ventana emergente de la bandeja: lo de hoy de un vistazo y acceso a la ventana principal. */
export function TrayWindow({
  listen = tauriListen as Listen,
  initialLang = "es",
  initialSettings = null,
}: {
  listen?: Listen;
  initialLang?: Lang;
  initialSettings?: Settings | null;
}) {
  const [data, setData] = useState<TrayData | null>(null);
  const [lang, setLangState] = useState(initialLang);
  const [refresh, setRefresh] = useState(0);
  const [error, setError] = useState<string | null>(null);
  setLang(lang);

  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  useEffect(() => subscribeTray(listen, () => setRefresh((n) => n + 1)), [listen]);
  useEffect(() => {
    let alive = true;
    load(refresh === 0 ? initialSettings : null)
      .then(async (d) => {
        if (!alive) return;
        const preferred = resolveLang(d.settings.language);
        const nextLang = await loadLanguage(preferred).then(() => preferred, () => null);
        if (!alive) return;
        if (nextLang) setLangState(nextLang);
        applyThemeAndAccent(d.settings.theme, d.settings.accent, document.documentElement, null);
        setData(d);
      })
      .catch((e) => alive && setError(String(e)));
    return () => {
      alive = false;
    };
  }, [refresh, initialSettings]);

  return (
    <LangContext.Provider value={lang}>
      <div className="tray">
        <header className="tray-head">
          <Logo />
          {data && <span className="faint">{updatedText(data.at)}</span>}
        </header>
        {data ? <Body d={data} /> : error ? <p className="note">{error}</p> : <div className="skeleton" style={{ height: 300 }} />}
        <footer className="tray-foot">
          <button type="button" className="btn btn-primary" onClick={openMain}>
            {t("Abrir AgentBoard")}
          </button>
        </footer>
      </div>
    </LangContext.Provider>
  );
}
