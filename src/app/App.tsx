import { Suspense, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ComponentType } from "react";
import { api, type Settings, type SettingsPatch } from "../lib/api";
import { filterStore, useFilter } from "../lib/filterStore";
import { LangContext, LANGS, resolveLang, setLang, t, type LangSetting } from "../lib/i18n";
import { subscribeApp, type Listen } from "../lib/live";
import { loadScreen, saveScreen, type ScreenId } from "../lib/nav";
import { filterKey, queryStore, useQuery } from "../lib/query";

import { applyAccent, initialAccent } from "../lib/theme";
import { useUpdater } from "../lib/useUpdater";
import { ErrorState } from "../components/Card";
import { ErrorBoundary } from "../components/ErrorBoundary";
import { FirstRun } from "../components/notices";
import { CommandPalette, paletteItems, usePaletteHotkey, type PaletteAction } from "./CommandPalette";
import { loadCollapsed, saveCollapsed, Sidebar } from "./Sidebar";
import { Topbar } from "./Topbar";

type Storage = { getItem(k: string): string | null; setItem(k: string, v: string): void };

export interface Nav {
  go(id: ScreenId): void;
  openProject(key: string, name: string): void;
  openSession(id: string): void;
  /** Abre Ajustes en una sección (`#apariencia`, `#presupuesto`…). */
  openSettings(section?: string): void;
}

export interface ScreenProps {
  nav: Nav;
  projectKey?: string;
  sessionId?: string;
  section?: string;
  settings: Settings | null;
  saveSettings: (patch: SettingsPatch) => Promise<Settings>;
}

type View = { screen: ScreenId; project?: { key: string; name: string }; sessionId?: string; section?: string };

const RECENT_SESSIONS = 10;
const LANG_KEY = "language";

/** Idioma recordado en el equipo, para pintar bien antes de leer los ajustes. */
function storedLang(storage: Storage | null): LangSetting {
  try {
    const l = storage?.getItem(LANG_KEY);
    return LANGS.find((x) => x.value === l)?.value ?? "system";
  } catch {
    return "system";
  }
}

function Crumbs({ view, nav, onProject }: { view: View; nav: Nav; onProject: () => void }) {
  if (!view.project && !view.sessionId) return null;
  return (
    <nav className="crumbs" aria-label={t("Migas")}>
      <button type="button" className="link" onClick={() => nav.go("projects")}>
        {t("Proyectos")}
      </button>
      {view.project && (
        <>
          <span aria-hidden>›</span>
          {view.sessionId ? (
            <button type="button" className="link" onClick={onProject}>
              {view.project.name || t("(sin proyecto)")}
            </button>
          ) : (
            <span aria-current="page">{view.project.name || t("(sin proyecto)")}</span>
          )}
        </>
      )}
      {view.sessionId && (
        <>
          <span aria-hidden>›</span>
          <span aria-current="page">{t("sesión {id}", { id: view.sessionId.slice(0, 8) })}</span>
        </>
      )}
    </nav>
  );
}

/** Identidad de la vista: al cambiar, el límite de errores de la pantalla empieza de cero. */
const viewKey = (v: View) => [v.screen, v.project?.key ?? "", v.sessionId ?? ""].join("|");

function rememberLang(l: LangSetting, storage: Storage | null) {
  try {
    storage?.setItem(LANG_KEY, l);
  } catch {
    // sin almacenamiento
  }
}

/** Proyectos del filtro y sesiones recientes; solo se piden con la paleta abierta. */
function PaletteHost({ onPick, onClose }: { onPick: (a: PaletteAction) => void; onClose: () => void }) {
  const { filter } = useFilter();
  const key = filterKey(filter);
  const projects = useQuery("list_project_summaries", key, () => api.projectSummaries(filter));
  const sessions = useQuery("list_sessions", `${key}|recent`, () => api.sessions(filter, { limit: RECENT_SESSIONS, offset: 0 }));
  const items = useMemo(() => paletteItems(projects.data ?? [], sessions.data?.rows ?? []), [projects.data, sessions.data]);
  return <CommandPalette items={items} onPick={onPick} onClose={onClose} />;
}

/**
 * Estructura de la app: barra lateral, barra superior, pantalla activa (o detalle de proyecto o
 * sesión con sus migas) y paleta. Pantallas, eventos y almacenamiento se inyectan (tests).
 */
export function AppShell({
  screens,
  details,
  listen,
  storage,
}: {
  screens: Record<ScreenId, ComponentType<ScreenProps>>;
  details: { project: ComponentType<ScreenProps>; session: ComponentType<ScreenProps> };
  listen: Listen;
  storage: Storage | null;
}) {
  const [view, setView] = useState<View>(() => ({ screen: loadScreen(storage) }));
  const [settings, setSettings] = useState<Settings | null>(null);
  const pendingSave = useRef<Promise<Settings | void>>(Promise.resolve());
  const [collapsed, setCollapsed] = useState(() => loadCollapsed(storage));
  const [palette, setPalette] = useState(false);
  const [firstRun, setFirstRun] = useState(false);
  const [watchedFiles, setWatchedFiles] = useState<number | null>(null);
  const [lastUpdate, setLastUpdate] = useState<number | null>(null);
  const updater = useUpdater();
  const [initialLang] = useState(() => storedLang(storage));
  const lang = resolveLang(settings?.language ?? initialLang);
  setLang(lang);

  useLayoutEffect(() => {
    applyAccent(initialAccent(storage), document.documentElement, storage);
  }, [storage]);

  useEffect(() => {
    const readInfo = () =>
      api
        .dataInfo()
        .then((info) => {
          setWatchedFiles(info.watchedFiles);
          if (info.lastScan !== null) setLastUpdate(info.lastScan);
          return info;
        })
        .catch(() => null);
    void readInfo().then((info) => {
      if (info && info.calls === 0 && info.lastScan === null) setFirstRun(true);
    });
    api
      .settings()
      .then((s) => {
        setSettings(s);
        applyAccent(s.accent, document.documentElement, storage);
        rememberLang(s.language, storage);
      })
      .catch(() => undefined);
    return subscribeApp(listen, queryStore, {
      changed: () => {
        setFirstRun(false);
        setLastUpdate(Date.now());
        void readInfo();
      },
      live: () => undefined,
    });
  }, [listen, storage]);

  const nav = useMemo<Nav>(
    () => ({
      go: (screen) => {
        saveScreen(screen, storage);
        setView({ screen });
      },
      openProject: (key, name) => setView({ screen: "projects", project: { key, name } }),
      openSession: (id) => setView((v) => ({ screen: "projects", project: v.project, sessionId: id })),
      openSettings: (section) => {
        saveScreen("settings", storage);
        setView({ screen: "settings", section });
      },
    }),
    [storage],
  );

  const saveSettings = useCallback(
    (patch: SettingsPatch) => {
      // Aplica las respuestas en el orden de edición, incluso si un guardado reconstruye la caché.
      const request = pendingSave.current.then(async () => {
        const saved = await api.saveSettings(patch);
        setSettings(saved);
        applyAccent(saved.accent, document.documentElement, storage);
        rememberLang(saved.language, storage);
        queryStore.invalidateAll();
        return saved;
      });
      pendingSave.current = request.catch(() => undefined);
      return request;
    },
    [storage],
  );

  const togglePalette = useCallback(() => setPalette((p) => !p), []);
  usePaletteHotkey(togglePalette);
  const onPick = useCallback(
    (a: PaletteAction) => {
      if (a.kind === "screen") nav.go(a.id);
      else if (a.kind === "period") filterStore.setPeriod(a.period);
      else if (a.kind === "project") nav.openProject(a.key, a.name);
      else nav.openSession(a.id);
    },
    [nav],
  );

  const Screen = view.sessionId ? details.session : view.project ? details.project : screens[view.screen];
  const props: ScreenProps = { nav, projectKey: view.project?.key, sessionId: view.sessionId, section: view.section, settings, saveSettings };

  return (
    <LangContext.Provider value={lang}>
      <div className="app" key={lang}>
        <Sidebar
          screen={view.screen}
          onNavigate={nav.go}
          collapsed={collapsed}
          onToggleCollapsed={() =>
            setCollapsed((c) => {
              saveCollapsed(!c, storage);
              return !c;
            })
          }
          watchedFiles={watchedFiles}
          update={updater.state}
          onInstall={updater.install}
          onDismiss={updater.dismiss}
        />
        <div className="main-col">
          <Topbar lastUpdate={lastUpdate} onSearch={togglePalette} />
          <main className="content">
            <Crumbs view={view} nav={nav} onProject={() => view.project && nav.openProject(view.project.key, view.project.name)} />
            <ErrorBoundary key={viewKey(view)} fallback={(error, reset) => <ErrorState title={t("Algo salió mal")} message={error.message} retry={reset} />}>
              <Suspense fallback={<div className="skeleton" style={{ height: 240 }} aria-busy="true" />}>
                <Screen {...props} />
              </Suspense>
            </ErrorBoundary>
          </main>
        </div>
        {palette && <PaletteHost onPick={onPick} onClose={() => setPalette(false)} />}
        {firstRun && <FirstRun />}
      </div>
    </LangContext.Provider>
  );
}
