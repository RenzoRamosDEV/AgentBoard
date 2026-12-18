import { memo } from "react";
import { BrandMark } from "../components/BrandMark";
import { fmt } from "../lib/format";
import { t, tn } from "../lib/i18n";
import { NAV_GROUPS, type ScreenId } from "../lib/nav";
import type { UpdaterState } from "../lib/updater";
import { installingText, isInstalling } from "../lib/updaterText";

const COLLAPSED_KEY = "agentboard.sidebar";

type Storage = { getItem(k: string): string | null; setItem(k: string, v: string): void };

export function loadCollapsed(storage: Storage | null): boolean {
  try {
    return storage?.getItem(COLLAPSED_KEY) === "collapsed";
  } catch {
    return false;
  }
}

export function saveCollapsed(collapsed: boolean, storage: Storage | null) {
  try {
    storage?.setItem(COLLAPSED_KEY, collapsed ? "collapsed" : "expanded");
  } catch {
    // sin almacenamiento: vale para esta sesión
  }
}

export const Icon = ({ d, size = 16 }: { d: string; size?: number }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.7} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
    <path d={d} />
  </svg>
);

export const Logo = () => (
  <span className="logo-icon" aria-hidden>
    <BrandMark />
  </span>
);

/** El aviso lateral se ve con una versión nueva sin aplazar y mientras se instala. */
const showsNotice = (u: UpdaterState) => (u.status === "available" && !u.dismissed) || isInstalling(u);

function UpdateNotice({ update, onInstall, onDismiss }: { update: UpdaterState; onInstall: () => void; onDismiss: () => void }) {
  if (isInstalling(update)) {
    return (
      <div className="update-notice" role="status">
        <span>{installingText(update)}</span>
      </div>
    );
  }
  if (update.status !== "available" || update.dismissed) return null;
  return (
    <div className="update-notice" role="status">
      <span className="update-title">{t("Versión {v} disponible", { v: update.version })}</span>
      <div className="update-actions">
        <button type="button" className="btn btn-primary btn-sm" onClick={onInstall}>
          {t("Actualizar y reiniciar")}
        </button>
        <button type="button" className="btn btn-ghost btn-sm" onClick={onDismiss}>
          {t("Más tarde")}
        </button>
      </div>
    </div>
  );
}

/** Barra lateral agrupada y plegable con el aviso de versión y el pie de archivos vigilados. */
export const Sidebar = memo(function Sidebar(p: {
  screen: ScreenId;
  onNavigate: (id: ScreenId) => void;
  collapsed: boolean;
  onToggleCollapsed: () => void;
  watchedFiles: number | null;
  update: UpdaterState;
  onInstall: () => void;
  onDismiss: () => void;
}) {
  const hasUpdate = showsNotice(p.update);
  return (
    <aside className={`sidebar ${p.collapsed ? "sidebar-collapsed" : ""}`}>
      <div className="logo">
        <Logo />
        {!p.collapsed && <span className="logo-name">AgentBoard</span>}
      </div>
      <nav className="nav" aria-label={t("Pantallas")}>
        {NAV_GROUPS.map((g) => (
          <div key={g.label} className="nav-group">
            {!p.collapsed && <div className="nav-group-label">{t(g.label)}</div>}
            {g.items.map((item) => {
              const active = item.id === p.screen;
              const name = t(item.title);
              return (
                <button
                  key={item.id}
                  type="button"
                  className={`nav-item ${active ? "nav-on" : ""}`}
                  aria-current={active ? "page" : undefined}
                  aria-label={name}
                  data-perf={`nav-${item.id}`}
                  title={p.collapsed ? name : undefined}
                  onClick={() => p.onNavigate(item.id)}
                >
                  <span className="nav-icon">
                    <Icon d={item.icon} />
                    {p.collapsed && hasUpdate && item.id === "settings" && <span className="update-dot" data-testid="update-dot" />}
                  </span>
                  {!p.collapsed && <span className="nav-label">{name}</span>}
                  {!p.collapsed && item.isNew && <span className="nav-new">{t("Nuevo")}</span>}
                </button>
              );
            })}
          </div>
        ))}
      </nav>
      <div className="sidebar-bottom">
        {!p.collapsed && <UpdateNotice update={p.update} onInstall={p.onInstall} onDismiss={p.onDismiss} />}
        <div className="sidebar-foot">
          {!p.collapsed && (
            <span className="foot-local">
              <Icon d="M6 11V8a6 6 0 0 1 12 0v3M5 11h14v10H5z" size={13} />
              {tn(p.watchedFiles ?? 0, "Local · {n} archivo", "Local · {n} archivos", { n: fmt.int(p.watchedFiles ?? 0) })}
            </span>
          )}
          <button
            type="button"
            className="collapse-btn"
            aria-label={p.collapsed ? t("Desplegar la barra lateral") : t("Plegar la barra lateral")}
            title={p.collapsed ? t("Desplegar la barra lateral") : t("Plegar la barra lateral")}
            onClick={p.onToggleCollapsed}
          >
            <Icon d={p.collapsed ? "M9 6l6 6-6 6" : "M15 6l-6 6 6 6"} />
          </button>
        </div>
      </div>
    </aside>
  );
});
