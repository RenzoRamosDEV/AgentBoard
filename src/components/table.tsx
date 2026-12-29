import { Fragment, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { t } from "../lib/i18n";
import { shouldVirtualize, visibleRange } from "../lib/virtual";

export interface Column<R> {
  key: string;
  label: ReactNode;
  render: (row: R) => ReactNode;
  /** Sin valor de orden, la columna no se puede ordenar. */
  sortValue?: (row: R) => number | string | null;
  align?: "right";
  /** Título accesible si `label` no es texto. */
  title?: string;
  className?: string;
  /** Ancho CSS de la columna (p. ej. "20%"); con `fixedLayout` lo respeta exactamente. */
  width?: string;
}

export interface Sort {
  key: string;
  desc: boolean;
}

const PAGE = 25;
const ROW_HEIGHT = 37;
/** Alto del contenedor virtualizado cuando aún no se ha medido (tests, primer pintado). */
const FALLBACK_VIEWPORT = 600;

function sortRows<R>(rows: R[], columns: Column<R>[], sort: Sort | null): R[] {
  const col = sort && columns.find((c) => c.key === sort.key);
  if (!col?.sortValue || !sort) return rows;
  const value = col.sortValue;
  const sign = sort.desc ? -1 : 1;
  return [...rows].sort((a, b) => {
    const x = value(a);
    const y = value(b);
    if (x == null || y == null) return x == null ? (y == null ? 0 : 1) : -1;
    return sign * (typeof x === "number" && typeof y === "number" ? x - y : String(x).localeCompare(String(y)));
  });
}

export function Pager({ offset, count, total, onPage }: { offset: number; count: number; total: number; onPage: (offset: number) => void }) {
  return (
    <div className="pager">
      <span>{t("{a}–{b} de {n}", { a: offset + 1, b: offset + count, n: total })}</span>
      <button type="button" className="pager-btn" aria-label={t("Página anterior")} disabled={offset === 0} onClick={() => onPage(Math.max(0, offset - PAGE))}>
        ‹
      </button>
      <button type="button" className="pager-btn" aria-label={t("Página siguiente")} disabled={offset + count >= total} onClick={() => onPage(offset + PAGE)}>
        ›
      </button>
    </div>
  );
}

/**
 * Tabla con orden por columna, paginación de 25 (o virtualización sin paginar), scroll
 * horizontal dentro de su tarjeta, fila de totales y filas desplegables. Con `server`, el
 * orden y la paginación los hace el backend.
 */
export function DataTable<R>(p: {
  rows: R[];
  columns: Column<R>[];
  rowKey: (row: R) => string;
  defaultSort?: Sort;
  paginate?: boolean;
  minWidth?: number;
  /** Anchos de columna fijos: varias tablas con las mismas columnas quedan alineadas. */
  fixedLayout?: boolean;
  totals?: Record<string, ReactNode>;
  expand?: (row: R) => ReactNode;
  onRowClick?: (row: R) => void;
  server?: { offset: number; total: number; onPage: (offset: number) => void; sort: Sort; onSort: (s: Sort) => void };
  caption?: string;
}) {
  const [localSort, setLocalSort] = useState<Sort | null>(p.defaultSort ?? null);
  const [page, setPage] = useState(0);
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  // Desplazamiento guardado en estado solo cuando cambia el rango de filas visibles; el último
  // valor real va en una ref para recalcular el rango al cambiar el alto del contenedor.
  const [scrollTop, setScrollTop] = useState(0);
  const lastScrollTop = useRef(0);
  const [viewport, setViewport] = useState(0);
  const scroller = useRef<HTMLDivElement>(null);
  const sort = p.server ? p.server.sort : localSort;
  const sorted = useMemo(() => (p.server ? p.rows : sortRows(p.rows, p.columns, localSort)), [p.rows, p.columns, localSort, p.server]);

  const paginate = p.paginate !== false && !p.server;
  const virtual = !p.server && p.paginate === false && shouldVirtualize(sorted.length);
  const offset = paginate ? Math.min(page * PAGE, Math.max(0, Math.floor((sorted.length - 1) / PAGE) * PAGE)) : 0;
  let shown = paginate ? sorted.slice(offset, offset + PAGE) : sorted;
  const rangeAt = (top: number) => visibleRange({ scrollTop: top, viewport: viewport || FALLBACK_VIEWPORT, offsetTop: ROW_HEIGHT, rowHeight: ROW_HEIGHT, count: sorted.length, overscan: 10 });
  let range = { start: 0, end: shown.length };
  if (virtual) {
    range = rangeAt(scrollTop);
    shown = sorted.slice(range.start, range.end);
  }

  // Alto visible medido con ResizeObserver (no en cada evento de scroll).
  useLayoutEffect(() => {
    const el = scroller.current;
    if (!virtual || !el || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => {
      setViewport(el.clientHeight);
      setScrollTop(lastScrollTop.current);
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, [virtual]);

  const toggleSort = (key: string) => {
    const next = { key, desc: sort?.key === key ? !sort.desc : true };
    if (p.server) p.server.onSort(next);
    else {
      setLocalSort(next);
      setPage(0);
    }
  };
  const toggleOpen = (k: string) =>
    setOpen((s) => {
      const n = new Set(s);
      if (n.has(k)) n.delete(k);
      else n.add(k);
      return n;
    });
  const span = p.columns.length + (p.expand ? 1 : 0);

  return (
    <div className="table-wrap">
      <div
        ref={scroller}
        className={`table-scroll ${virtual ? "table-virtual" : ""}`}
        data-virtual={virtual || undefined}
        onScroll={
          virtual
            ? (e) => {
                const top = e.currentTarget.scrollTop;
                lastScrollTop.current = top;
                const next = rangeAt(top);
                if (next.start !== range.start || next.end !== range.end) setScrollTop(top);
              }
            : undefined
        }
      >
        <table className={p.fixedLayout ? "table table-fixed" : "table"} style={p.minWidth ? { minWidth: `${p.minWidth}px` } : undefined}>
          {p.caption && <caption className="sr-only">{p.caption}</caption>}
          {p.columns.some((c) => c.width) && (
            <colgroup>
              {p.expand && <col className="col-expand" />}
              {p.columns.map((c) => (
                <col key={c.key} style={c.width ? { width: c.width } : undefined} />
              ))}
            </colgroup>
          )}
          <thead>
            <tr>
              {p.expand && <th aria-hidden className="col-expand" />}
              {p.columns.map((c) => {
                const active = sort?.key === c.key;
                return (
                  <th
                    key={c.key}
                    scope="col"
                    className={`${c.align === "right" ? "num" : ""} ${c.className ?? ""}`}
                    aria-sort={active ? (sort!.desc ? "descending" : "ascending") : undefined}
                    title={c.title}
                  >
                    {c.sortValue ? (
                      <button type="button" className="sort" onClick={() => toggleSort(c.key)}>
                        {c.label}
                        <span className="sort-arrow" aria-hidden>
                          {active ? (sort!.desc ? "↓" : "↑") : "↕"}
                        </span>
                      </button>
                    ) : (
                      c.label
                    )}
                  </th>
                );
              })}
            </tr>
          </thead>
          <tbody>
            {virtual && range.start > 0 && <tr style={{ height: range.start * ROW_HEIGHT }} aria-hidden />}
            {shown.map((r) => {
              const k = p.rowKey(r);
              const isOpen = open.has(k);
              return (
                <Fragment key={k}>
                  <tr className={p.onRowClick ? "row-link" : undefined} onClick={p.onRowClick ? () => p.onRowClick!(r) : undefined}>
                    {p.expand && (
                      <td className="col-expand">
                        <button
                          type="button"
                          className="expand-btn"
                          aria-label={t(isOpen ? "Plegar" : "Desplegar")}
                          aria-expanded={isOpen}
                          onClick={(e) => {
                            e.stopPropagation();
                            toggleOpen(k);
                          }}
                        >
                          {isOpen ? "▾" : "▸"}
                        </button>
                      </td>
                    )}
                    {p.columns.map((c, i) =>
                      i === 0 ? (
                        <th key={c.key} scope="row" className={c.className}>
                          {c.render(r)}
                        </th>
                      ) : (
                        <td key={c.key} className={`${c.align === "right" ? "num" : ""} ${c.className ?? ""}`}>
                          {c.render(r)}
                        </td>
                      ),
                    )}
                  </tr>
                  {isOpen && p.expand && (
                    <tr className="row-detail">
                      <td colSpan={span}>{p.expand(r)}</td>
                    </tr>
                  )}
                </Fragment>
              );
            })}
            {virtual && range.end < sorted.length && <tr style={{ height: (sorted.length - range.end) * ROW_HEIGHT }} aria-hidden />}
          </tbody>
          {p.totals && (
            <tfoot>
              <tr>
                {p.expand && <td />}
                {p.columns.map((c) => (
                  <td key={c.key} className={c.align === "right" ? "num" : undefined}>
                    {p.totals![c.key]}
                  </td>
                ))}
              </tr>
            </tfoot>
          )}
        </table>
      </div>
      {p.server && p.server.total > PAGE && <Pager offset={p.server.offset} count={p.rows.length} total={p.server.total} onPage={p.server.onPage} />}
      {paginate && sorted.length > PAGE && <Pager offset={offset} count={shown.length} total={sorted.length} onPage={(o) => setPage(Math.floor(o / PAGE))} />}
    </div>
  );
}
