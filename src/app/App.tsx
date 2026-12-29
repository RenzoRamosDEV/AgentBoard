import { Suspense, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ComponentProps, type ComponentType } from "react";
import { api, type PullRef, type Settings, type SettingsPatch } from "../lib/api";
import { filterStore, useFilter } from "../lib/filterStore";
import { LangContext, loadLanguage, rememberLang, resolveLang, setLang, t, type Lang } from "../lib/i18n";
import { subscribeApp, type Listen } from "../lib/live";
import { loadScreen, saveScreen, type ScreenId } from "../lib/nav";
import { createDataStatus, useDataStatus, type DataStatusStore } from "../lib/dataStatus";
import { filterKey, queryStore, useQuery } from "../lib/query";

import { applyThemeAndAccent, initialAccent, initialTheme } from "../lib/theme";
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
  openPullRequest(pull: PullRef): void;
}

export interface ScreenProps {
  nav: Nav;
  projectKey?: string;
  sessionId?: string;
  section?: string;
  pull?: PullRef;
  settings: Settings | null;
  saveSettings: (patch: SettingsPatch) => Promise<Settings>;
}

type View = { screen: ScreenId; project?: { key: string; name: string }; sessionId?: string; section?: string; pull?: PullRef };

const RECENT_SESSIONS = 10;

/** Ajustes que no afectan a ningún dato: guardarlos no invalida la caché de consultas. */
const LOOK_KEYS = new Set<string>(["theme", "accent"]);
export const onlyLooks = (patch: SettingsPatch) => Object.keys(patch).every((k) => LOOK_KEYS.has(k));

function Crumbs({ view, nav, onProject }: { view: View; nav: Nav; onProject: () => void }) {
  if (view.pull)
    return (
      <nav className="crumbs" aria-label={t("Migas")}>
        <button type="button" className="link" onClick={() => nav.go("git")}>
          {t("Git")}
        </button>
        <span aria-hidden>›</span>
        <span aria-current="page">{`#${view.pull.number} ${view.pull.title}`}</span>
      </nav>
    );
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
const viewKey = (v: View) => [v.screen, v.project?.key ?? "", v.sessionId ?? "", v.pull ? `${v.pull.owner}/${v.pull.repo}#${v.pull.number}` : ""].join("|");

/** Proyectos del filtro y sesiones recientes; solo se piden con la paleta abierta. */
function PaletteHost({ onPick, onClose }: { onPick: (a: PaletteAction) => void; onClose: () => void }) {
  const { filter } = useFilter();
  const key = filterKey(filter);
  const projects = useQuery("list_project_summaries", key, () => api.projectSummaries(filter));
  const sessions = useQuery("list_sessions", `${key}|recent`, () => api.sessions(filter, { limit: RECENT_SESSIONS, offset: 0 }));
  const items = useMemo(() => paletteItems(projects.data ?? [], sessions.data?.rows ?? []), [projects.data, sessions.data]);
  return <CommandPalette items={items} onPick={onPick} onClose={onClose} />;
}

/** Barra lateral con los archivos vigilados leídos del estado de los datos. */
function SidebarHost({ status, ...p }: Omit<ComponentProps<typeof Sidebar>, "watchedFiles"> & { status: DataStatusStore }) {
  return <Sidebar {...p} watchedFiles={useDataStatus(status, "watchedFiles")} />;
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
  initialSettings,
  initialLang,
}: {
  screens: Record<ScreenId, ComponentType<ScreenProps>>;
  details: { project: ComponentType<ScreenProps>; session: ComponentType<ScreenProps>; pull: ComponentType<ScreenProps> };
  listen: Listen;
  storage: Storage | null;
  initialSettings: Settings | null;
  initialLang: Lang;
}) {
  const [view, setView] = useState<View>(() => ({ screen: loadScreen(storage) }));
  const [{ settings, lang }, setPreferences] = useState({ settings: initialSettings, lang: initialLang });
  const pendingSave = useRef<Promise<Settings | void>>(Promise.resolve());
  const [collapsed, setCollapsed] = useState(() => loadCollapsed(storage));
  const [palette, setPalette] = useState(false);
  const [firstRun, setFirstRun] = useState(false);
  // Última actualización y archivos vigilados: fuera del estado de la app para que cada aviso
  // de datos repinte solo las barras que los muestran.
  const [status] = useState(createDataStatus);
  const updater = useUpdater();
  setLang(lang);

  useLayoutEffect(() => {
    applyThemeAndAccent(initialSettings?.theme ?? initialTheme(storage), initialSettings?.accent ?? initialAccent(storage), document.documentElement, storage);
    if (initialSettings) rememberLang(initialSettings.language, storage);
  }, [storage, initialSettings]);

  useLayoutEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  useEffect(() => {
    const readInfo = () =>
      api
        .dataInfo()
        .then((info) => {
          status.set(info.lastScan !== null ? { watchedFiles: info.watchedFiles, lastUpdate: info.lastScan } : { watchedFiles: info.watchedFiles });
          return info;
        })
        .catch(() => null);
    void readInfo().then((info) => {
      if (info && info.calls === 0 && info.lastScan === null) setFirstRun(true);
    });
    return subscribeApp(listen, queryStore, {
      changed: () => {
        setFirstRun(false);
        status.set({ lastUpdate: Date.now() });
        void readInfo();
      },
      live: () => undefined,
    });
  }, [listen, storage, status]);

  // Cada pantalla empieza arriba: sin esto se abría a la altura de la anterior y una pantalla
  // corta podía verse en blanco.
  useLayoutEffect(() => {
    (document.scrollingElement ?? document.documentElement).scrollTop = 0;
  }, [view]);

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
      openPullRequest: (pull) => setView({ screen: "git", pull }),
    }),
    [storage],
  );

  const saveSettings = useCallback(
    (patch: SettingsPatch) => {
      // Aplica las respuestas en el orden de edición, incluso si un guardado reconstruye la caché.
      const request = pendingSave.current.then(async () => {
        if (patch.language) await loadLanguage(resolveLang(patch.language));
        const saved = await api.saveSettings(patch);
        const preferred = resolveLang(saved.language);
        const nextLang = await loadLanguage(preferred).then(() => preferred, () => null);
        setPreferences((previous) => ({ settings: saved, lang: nextLang ?? previous.lang }));
        applyThemeAndAccent(saved.theme, saved.accent, document.documentElement, storage);
        rememberLang(saved.language, storage);
        // Tema y acento solo cambian el aspecto: los datos cargados siguen valiendo.
        if (!onlyLooks(patch)) queryStore.invalidateAll();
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

  const toggleCollapsed = useCallback(
    () =>
      setCollapsed((c) => {
        saveCollapsed(!c, storage);
        return !c;
      }),
    [storage],
  );
  const openCurrentProject = useCallback(() => view.project && nav.openProject(view.project.key, view.project.name), [view.project, nav]);
  const closePalette = useCallback(() => setPalette(false), []);

  const Screen = view.pull ? details.pull : view.sessionId ? details.session : view.project ? details.project : screens[view.screen];
  // La pantalla solo se vuelve a crear al cambiar la vista o sus props, no con cada estado del
  // armazón (paleta, barra lateral, primer arranque…).
  const screenElement = useMemo(
    () => <Screen nav={nav} projectKey={view.project?.key} sessionId={view.sessionId} section={view.section} pull={view.pull} settings={settings} saveSettings={saveSettings} />,
    [Screen, nav, view, settings, saveSettings],
  );

  return (
    <LangContext.Provider value={lang}>
      <div className="app" key={lang}>
        <SidebarHost
          status={status}
          screen={view.screen}
          onNavigate={nav.go}
          collapsed={collapsed}
          onToggleCollapsed={toggleCollapsed}
          update={updater.state}
          onInstall={updater.install}
          onDismiss={updater.dismiss}
        />
        <div className="main-col">
          <Topbar status={status} onSearch={togglePalette} />
          <main className="content">
            <Crumbs view={view} nav={nav} onProject={openCurrentProject} />
            <ErrorBoundary key={viewKey(view)} fallback={(error, reset) => <ErrorState title={t("Algo salió mal")} message={error.message} retry={reset} />}>
              <Suspense fallback={<div className="skeleton" style={{ height: 240 }} aria-busy="true" />}>
                {screenElement}
              </Suspense>
            </ErrorBoundary>
          </main>
        </div>
        {palette && <PaletteHost onPick={onPick} onClose={closePalette} />}
        {firstRun && <FirstRun />}
      </div>
    </LangContext.Provider>
  );
}
