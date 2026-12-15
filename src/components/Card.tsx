import type { ReactNode } from "react";
import type { QuerySnapshot } from "../lib/query";
import { t } from "../lib/i18n";

export interface EmptyInfo {
  title: string;
  text: string;
  /** Icono delante del título. */
  icon?: ReactNode;
  action?: { label: string; onClick: () => void; icon?: ReactNode };
}

interface Base {
  title?: ReactNode;
  subtitle?: ReactNode;
  /** Controles a la derecha de la cabecera. */
  actions?: ReactNode;
  className?: string;
}

type Props<T> =
  | (Base & { snap?: undefined; children: ReactNode })
  | (Base & {
      snap: QuerySnapshot<T>;
      retry: () => void;
      isEmpty?: (data: T) => boolean;
      empty?: EmptyInfo;
      /** Forma del contenido mientras carga; por defecto, un bloque de 160 px. */
      skeleton?: ReactNode;
      children: (data: T) => ReactNode;
    });

export function EmptyState({ title, text, icon, action }: EmptyInfo) {
  return (
    <div className="empty-state">
      <p className={icon ? "empty-title with-icon" : "empty-title"}>
        {icon}
        {title}
      </p>
      <p className="empty-text">{text}</p>
      {action && (
        <button type="button" className={action.icon ? "btn btn-secondary with-icon" : "btn btn-secondary"} onClick={action.onClick}>
          {action.icon}
          {action.label}
        </button>
      )}
    </div>
  );
}

export function ErrorState({ message, retry, title = t("No se pudieron cargar estos datos") }: { message: string; retry: () => void; title?: string }) {
  return (
    <div className="error-state" role="alert">
      <p className="error-title">{title}</p>
      <p className="error-detail mono">{message}</p>
      <button type="button" className="btn btn-secondary" onClick={retry}>
        {t("Reintentar")}
      </button>
    </div>
  );
}

export const Skeleton = ({ height = 160, width = "100%" }: { height?: number; width?: number | string }) => (
  <div className="skeleton" style={{ height, width }} />
);

/** Tarjeta con sus estados: cargando, error (solo de esta consulta), vacío o contenido. */
export function Card<T>(p: Props<T>) {
  let body: ReactNode;
  let busy = false;
  if (p.snap === undefined) body = p.children;
  else if (p.snap.error != null) body = <ErrorState message={p.snap.error} retry={p.retry} />;
  else if (p.snap.data === undefined) {
    busy = true;
    body = p.skeleton ?? <Skeleton />;
  } else if (p.isEmpty?.(p.snap.data) && p.empty) body = <EmptyState {...p.empty} />;
  else body = p.children(p.snap.data);
  return (
    <section className={`card ${p.className ?? ""}`} aria-busy={busy || undefined}>
      {(p.title || p.actions) && (
        <header className="card-head">
          <div className="card-titles">
            {p.title && <h2 className="card-title">{p.title}</h2>}
            {p.subtitle && <p className="card-subtitle">{p.subtitle}</p>}
          </div>
          {p.actions && <div className="card-actions">{p.actions}</div>}
        </header>
      )}
      {body}
    </section>
  );
}
