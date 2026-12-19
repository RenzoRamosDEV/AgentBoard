import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { t } from "../../lib/i18n";

export interface SettingsTab {
  id: string;
  title: string;
}

export const SECTION_KEY = "agentboard.settingsSection";

export const tabId = (id: string) => `settings-tab-${id}`;
export const panelId = (id: string) => `settings-panel-${id}`;

function rememberedSection(): string | null {
  try {
    return localStorage.getItem(SECTION_KEY);
  } catch {
    return null;
  }
}

function rememberSection(id: string) {
  try {
    localStorage.setItem(SECTION_KEY, id);
  } catch {
    // sin almacenamiento: vale para esta sesión
  }
}

/**
 * Apartado visible: el pedido al abrir (o al volver a pedirlo con la pantalla abierta),
 * si no el último elegido en el equipo, y si no existe, el primero.
 */
export function useSettingsSection(tabs: readonly SettingsTab[], requested: string | undefined) {
  const orFirst = (id: string | null | undefined) => (tabs.some((s) => s.id === id) ? id! : tabs[0].id);
  const [current, setCurrent] = useState(() => orFirst(requested ?? rememberedSection()));
  const [lastRequested, setLastRequested] = useState(requested);
  if (requested !== lastRequested) {
    setLastRequested(requested);
    if (requested !== undefined) setCurrent(orFirst(requested));
  }
  useEffect(() => rememberSection(current), [current]);
  return [current, setCurrent] as const;
}

const NEXT_INDEX: Record<string, (i: number, n: number) => number> = {
  ArrowDown: (i, n) => (i + 1) % n,
  ArrowUp: (i, n) => (i - 1 + n) % n,
  Home: () => 0,
  End: (_, n) => n - 1,
};

/** Lista vertical de pestañas con tabindex itinerante: las flechas, Inicio y Fin enfocan y eligen. */
export function SettingsTabs({ tabs, current, onSelect }: { tabs: readonly SettingsTab[]; current: string; onSelect: (id: string) => void }) {
  const buttons = useRef(new Map<string, HTMLButtonElement>());

  const onKeyDown = (e: KeyboardEvent) => {
    const next = NEXT_INDEX[e.key];
    if (!next) return;
    e.preventDefault();
    const id = tabs[next(tabs.findIndex((s) => s.id === current), tabs.length)].id;
    onSelect(id);
    buttons.current.get(id)?.focus();
  };

  return (
    <div role="tablist" aria-orientation="vertical" aria-label={t("Secciones de ajustes")} className="settings-index" onKeyDown={onKeyDown}>
      {tabs.map((s) => {
        const on = s.id === current;
        return (
          <button
            key={s.id}
            ref={(el) => {
              if (el) buttons.current.set(s.id, el);
              else buttons.current.delete(s.id);
            }}
            type="button"
            role="tab"
            id={tabId(s.id)}
            aria-selected={on}
            aria-controls={panelId(s.id)}
            tabIndex={on ? 0 : -1}
            className={on ? "nav-on" : undefined}
            onClick={() => onSelect(s.id)}
          >
            {t(s.title)}
          </button>
        );
      })}
    </div>
  );
}
