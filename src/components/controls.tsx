import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { agentStyle } from "../lib/agents";
import type { Delta } from "../lib/delta";
import { t } from "../lib/i18n";

export function Kpi(p: {
  label: ReactNode;
  value: ReactNode;
  sub?: ReactNode;
  delta?: Delta | null;
  /** Cifra en el color de acento (gasto). */
  highlight?: boolean;
  /** 28 px (Resumen) en vez de 24. */
  large?: boolean;
  /** Cifra parcial: se marca con «parcial» junto al valor y esto lo explica en el tooltip y al lector de pantalla. */
  partial?: string;
}) {
  return (
    <div className={`kpi ${p.highlight ? "kpi-money" : ""}`}>
      <span className="kpi-label">{p.label}</span>
      <span className="kpi-row">
        <span className={`kpi-value ${p.large ? "kpi-value-lg" : ""} ${p.highlight ? "kpi-value-accent" : ""}`}>{p.value}</span>
        {p.partial && (
          <span className="kpi-partial" title={p.partial}>
            {t("parcial")}
            {/* El title no lo anuncian todos los lectores de pantalla. */}
            <span className="sr-only">: {p.partial}</span>
          </span>
        )}
        {p.delta && <span className={`delta delta-${p.delta.tone}`}>{p.delta.text}</span>}
      </span>
      {p.sub && <span className="kpi-sub">{p.sub}</span>}
    </div>
  );
}

export function Monogram({ agentId, name, size = 20 }: { agentId: string; name?: string; size?: 16 | 20 | 28 }) {
  const { mono, color } = agentStyle(agentId);
  return (
    <span className={`monogram monogram-${size}`} title={name ?? agentId} style={{ color, background: `color-mix(in srgb, ${color} 14%, transparent)` }}>
      {mono}
    </span>
  );
}

export type Tone = "accent" | "success" | "warning" | "error" | "neutral" | "info";

export const Chip = ({ tone = "neutral", children, title }: { tone?: Tone; children: ReactNode; title?: string }) => (
  <span className={`chip chip-${tone}`} title={title}>
    {children}
  </span>
);

export function Segmented<V extends string>(p: { label: string; value: V | null; onChange: (v: V) => void; options: { value: V; label: ReactNode; title?: string }[]; className?: string }) {
  return (
    <div role="radiogroup" aria-label={p.label} className={`segmented ${p.className ?? ""}`}>
      {p.options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={o.value === p.value}
          aria-label={o.title}
          title={o.title}
          className={`segment ${o.value === p.value ? "segment-on" : ""}`}
          onClick={() => p.onChange(o.value)}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

export function Switch({ label, checked, onChange, disabled }: { label: ReactNode; checked: boolean; onChange: (v: boolean) => void; disabled?: boolean }) {
  return (
    <button type="button" role="switch" aria-checked={checked} disabled={disabled} className="switch-row" onClick={() => onChange(!checked)}>
      <span className={`switch ${checked ? "switch-on" : ""}`} aria-hidden />
      <span>{label}</span>
    </button>
  );
}

const FOCUSABLE = 'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea, [tabindex]:not([tabindex="-1"])';

/**
 * Foco de un modal: mientras `active`, entra en el primer elemento enfocable y el tabulador no
 * sale; al terminar vuelve a `returnTo()` o, si no da ninguno, a quien lo tenía antes.
 */
export function useFocusTrap<T extends HTMLElement>(active: boolean, returnTo?: () => HTMLElement | null) {
  const ref = useRef<T>(null);
  const target = useRef(returnTo);
  target.current = returnTo;
  useEffect(() => {
    if (!active) return;
    const previous = document.activeElement as HTMLElement | null;
    ref.current?.querySelector<HTMLElement>(FOCUSABLE)?.focus();
    return () => (target.current?.() ?? previous)?.focus?.();
  }, [active]);
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key !== "Tab" || !ref.current) return;
    const items = [...ref.current.querySelectorAll<HTMLElement>(FOCUSABLE)];
    if (!items.length) return;
    const [first, last] = [items[0], items[items.length - 1]];
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first.focus();
    }
  };
  return { ref, onKeyDown };
}

/** Diálogo modal: Escape cierra y el tabulador no sale de él. */
export function Dialog({ open, title, onClose, children }: { open: boolean; title: string; onClose: () => void; children: ReactNode }) {
  const { ref, onKeyDown: trapTab } = useFocusTrap<HTMLDivElement>(open);
  if (!open) return null;
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.stopPropagation();
      onClose();
      return;
    }
    trapTab(e);
  };
  // Colgado de body: dentro de un padre con su propio contexto de apilado (p. ej. el panel sticky
  // de GitHub) ningún z-index lo sacaría por encima de lo que se pinta después.
  return createPortal(
    <div className="scrim" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div ref={ref} role="dialog" aria-modal="true" aria-label={title} className="dialog" onKeyDown={onKeyDown}>
        <h2 className="dialog-title">{title}</h2>
        {children}
      </div>
    </div>,
    document.body,
  );
}

/** Menú desplegable anclado a su botón; se cierra con Escape o al pulsar fuera. */
export function Menu({ label, className, buttonClassName = "", perf, children }: { label: ReactNode; className: string; buttonClassName?: string; perf?: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (!root.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    return () => document.removeEventListener("mousedown", onDown);
  }, [open]);
  return (
    <div
      className={`menu ${className}`}
      ref={root}
      onKeyDown={(e) => {
        if (e.key === "Escape") setOpen(false);
      }}
    >
      <button type="button" className={`btn btn-secondary ${buttonClassName}`} aria-expanded={open} data-perf={perf} onClick={() => setOpen((o) => !o)}>
        {label}
        <svg width={14} height={14} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.7} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
          <path d="M6 9l6 6 6-6" />
        </svg>
      </button>
      {open && <div className="popover menu-pop">{children}</div>}
    </div>
  );
}
