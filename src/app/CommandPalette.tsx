import { useEffect, useId, useMemo, useRef, useState } from "react";
import type { ProjectSummary, SessionRow } from "../lib/api";
import { fmt } from "../lib/format";
import { msg, t } from "../lib/i18n";
import { NAV_GROUPS, type ScreenId } from "../lib/nav";
import { moveSelection, searchPalette, type PaletteItem } from "../lib/palette";
import { PERIODS, type Period } from "../lib/period";
import { useFocusTrap } from "../components/controls";
import { Icon } from "./Sidebar";

export type PaletteAction = { kind: "screen"; id: ScreenId } | { kind: "period"; period: Period } | { kind: "project"; key: string; name: string } | { kind: "session"; id: string };

const RECENT_SESSIONS = 10;

/** Lo que se puede buscar: pantallas, periodos, proyectos del filtro y las sesiones más recientes. */
export function paletteItems(projects: Pick<ProjectSummary, "key" | "name" | "costUsd">[], sessions: SessionRow[]): PaletteItem<PaletteAction>[] {
  return [
    ...NAV_GROUPS.flatMap((g) => g.items.map((i): PaletteItem<PaletteAction> => ({ group: msg("Pantallas"), label: t(i.title), action: { kind: "screen", id: i.id } }))),
    ...PERIODS.map((p): PaletteItem<PaletteAction> => ({ group: msg("Periodos"), label: t(p.label), action: { kind: "period", period: { kind: p.kind } } })),
    ...projects.map((p): PaletteItem<PaletteAction> => ({ group: msg("Proyectos"), label: p.key ? p.name : t("(sin proyecto)"), hint: fmt.usd(p.costUsd), action: { kind: "project", key: p.key, name: p.name } })),
    ...sessions.slice(0, RECENT_SESSIONS).map(
      (s): PaletteItem<PaletteAction> => ({
        group: msg("Sesiones"),
        label: `${s.project ?? t("(sin proyecto)")} · ${s.id.slice(0, 8)}`,
        hint: fmt.dateTime(s.startedAt),
        keywords: `${s.agentName} ${s.id}`,
        action: { kind: "session", id: s.id },
      }),
    ),
  ];
}

/** Ctrl+K (⌘K en macOS) desde cualquier pantalla. */
export function usePaletteHotkey(toggle: () => void) {
  const ref = useRef(toggle);
  ref.current = toggle;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        ref.current();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}

/** Encabezado del contenido nuevo tras navegar (enfocable solo por código). */
function contentHeading(): HTMLElement | null {
  const el = document.querySelector<HTMLElement>("main h1") ?? document.querySelector<HTMLElement>("main");
  if (el && !el.hasAttribute("tabindex")) el.tabIndex = -1;
  return el;
}

export function CommandPalette({ items, onPick, onClose }: { items: PaletteItem<PaletteAction>[]; onPick: (a: PaletteAction) => void; onClose: () => void }) {
  const [query, setQuery] = useState("");
  const [sel, setSel] = useState(0);
  const navigated = useRef(false);
  const { ref, onKeyDown } = useFocusTrap<HTMLDivElement>(true, () => (navigated.current ? contentHeading() : null));
  const base = useId();
  const groups = useMemo(() => searchPalette(items, query), [items, query]);
  const flat = groups.flatMap((g) => g.items);
  const optionId = (i: number) => `${base}-o${i}`;

  const pick = (i: number) => {
    const item = flat[i];
    if (!item) return;
    navigated.current = item.action.kind !== "period";
    onClose();
    onPick(item.action);
  };

  let index = 0;
  return (
    <div className="scrim" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div ref={ref} className="palette" role="dialog" aria-modal="true" aria-label={t("Buscar")} onKeyDown={onKeyDown}>
        <div className="palette-input">
          <Icon d="M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4" />
          <input
            role="combobox"
            aria-label={t("Buscar")}
            aria-expanded="true"
            aria-controls={`${base}-list`}
            aria-activedescendant={flat.length ? optionId(sel) : undefined}
            placeholder={t("Buscar pantallas, periodos, proyectos o sesiones…")}
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setSel(0);
            }}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault();
                setSel((s) => moveSelection(s, e.key === "ArrowDown" ? 1 : -1, flat.length));
              } else if (e.key === "Enter") {
                e.preventDefault();
                pick(sel);
              } else if (e.key === "Escape") {
                e.preventDefault();
                onClose();
              }
            }}
          />
          <kbd>Esc</kbd>
        </div>
        <div className="palette-list" id={`${base}-list`} role="listbox" aria-label={t("Resultados")}>
          {flat.length === 0 && <p className="palette-empty">{t("Sin resultados. Prueba con el nombre de un proyecto o «7 días».")}</p>}
          {groups.map((g) => (
            <div key={g.group} role="group" aria-label={t(g.group)}>
              <div className="palette-group" aria-hidden>
                {t(g.group)}
              </div>
              {g.items.map((item) => {
                const i = index++;
                return (
                  <div
                    key={i}
                    id={optionId(i)}
                    role="option"
                    aria-selected={i === sel}
                    className={`palette-item ${i === sel ? "palette-on" : ""}`}
                    onMouseMove={() => i !== sel && setSel(i)}
                    onClick={() => pick(i)}
                  >
                    <span className="ellipsis">{item.label}</span>
                    {item.hint && <span className="palette-hint">{item.hint}</span>}
                  </div>
                );
              })}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
