import { useState } from "react";
import { api, type PriceRow, type PriceSource, type PricingStatus } from "../../lib/api";
import { budgetStatus } from "../../lib/budget";
import { barWidth } from "../../lib/chart";
import { useFilter } from "../../lib/filterStore";
import { fmt } from "../../lib/format";
import { msg, t, tn } from "../../lib/i18n";
import { BRANDS, brandOf, compareModels, type Brand } from "../../lib/modelBrand";
import { filterKey, queryStore, retryQuery, useQuery } from "../../lib/query";
import type { DashboardPart } from "../../lib/useData";
import { Card, EmptyState, ErrorState, Skeleton } from "../../components/Card";
import { Chip, Switch } from "../../components/controls";
import { DataTable, type Column } from "../../components/table";
import { ProgressBar } from "../../components/charts";
import type { Nav, ScreenProps } from "../../app/App";
import { ScreenHeader, useDashboard } from "../common";

/** Los apartados del Resumen que lee esta pantalla. */
const SECTIONS = ["month"] as const;
type Data = DashboardPart<(typeof SECTIONS)[number]>;

const PRICE_LABELS = [msg("Entrada"), msg("Salida"), msg("Caché lect."), msg("Caché 5 min"), msg("Caché 1 h")];

/** LiteLLM y models.dev son nombres propios y no se traducen. */
const SOURCES: Record<PriceSource, string> = {
  litellm: "LiteLLM",
  snapshot: msg("Integrado"),
  manual: "Manual",
  modelsdev: "models.dev",
  local: msg("Local (gratis)"),
  free: msg("Gratis"),
  reported: msg("Coste del agente"),
  missing: msg("Falta precio"),
};
const CATALOG: Record<PricingStatus["catalog"], string> = { live: "LiteLLM", cache: msg("Caché"), snapshot: msg("Integrado") };
const BRAND_NAMES: Record<Brand, string> = { claude: "Claude", gpt: "GPT", opencode: "OpenCode", other: "Otros" };

function SourceTag({ source }: { source: PriceSource }) {
  return (
    <span className={`src-tag src-${source}`}>
      {source === "missing" && (
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden>
          <path d="M12 3 2 21h20zM12 10v5M12 18h.01" />
        </svg>
      )}
      <span>{t(SOURCES[source])}</span>
    </span>
  );
}

const columns = (): Column<PriceRow>[] => [
  { key: "model", label: t("Modelo"), width: "21%", sortValue: (r) => r.model, render: (r) => <span className="mono" title={r.model}>{r.model}</span> },
  ...PRICE_LABELS.map(
    (label, i): Column<PriceRow> => ({ key: `p${i}`, label: t(label), align: "right", width: "9%", sortValue: (r) => r.prices?.[i] ?? -1, render: (r) => (r.prices ? `$${r.prices[i].toFixed(2)}` : "—") }),
  ),
  { key: "source", label: t("Origen"), width: "14%", sortValue: (r) => r.source, render: (r) => <SourceTag source={r.source} /> },
  { key: "calls", label: t("Llamadas"), align: "right", width: "9%", sortValue: (r) => r.calls, render: (r) => (r.calls ? fmt.int(r.calls) : "—") },
  { key: "cost", label: t("Coste"), align: "right", width: "11%", sortValue: (r) => r.costUsd, render: (r) => <span className="cost">{fmt.usd(r.costUsd)}</span> },
];

function Groups({ rows }: { rows: PriceRow[] }) {
  const priced = rows.filter((r) => r.source !== "missing");
  return (
    <>
      {BRANDS.map((brand) => {
        const byName = compareModels(brand);
        const own = priced.filter((r) => brandOf(r) === brand).sort((a, b) => byName(a.model, b.model));
        if (!own.length) return null;
        const calls = own.reduce((a, r) => a + r.calls, 0);
        const cost = own.reduce((a, r) => a + r.costUsd, 0);
        return (
          <details key={brand} className="card price-group" open={calls > 0}>
            <summary className="card-head">
              <span className="card-title">{BRAND_NAMES[brand] === "Otros" ? t("Otros") : BRAND_NAMES[brand]}</span>
              <span className="card-subtitle">{`${tn(own.length, "{n} modelo", "{n} modelos")} · ${tn(calls, "{n} llamada", "{n} llamadas", { n: fmt.int(calls) })} · ${fmt.usd(cost)}`}</span>
            </summary>
            <DataTable rows={own} columns={columns()} rowKey={(r) => r.model} paginate={false} minWidth={1000} fixedLayout />
          </details>
        );
      })}
    </>
  );
}

function Budgets({ d, monthly, daily, nav }: { d: Data; monthly: number | null; daily: number | null; nav: Nav }) {
  const now = new Date();
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const monthSpent = d.month.reduce((a, p) => a + p.costUsd, 0);
  const todaySpent = d.month.filter((p) => p.ts >= today).reduce((a, p) => a + p.costUsd, 0);
  const define = () => nav.openSettings("presupuesto");
  const none = <EmptyState title={t("Sin presupuesto")} text={t("Define un límite para seguir el gasto frente a él.")} action={{ label: t("Definir en Ajustes"), onClick: define }} />;
  const edit = (
    <button type="button" className="btn btn-ghost btn-sm" onClick={define}>
      {t("Editar en Ajustes")}
    </button>
  );
  const m = monthly ? budgetStatus(monthSpent, monthly, now) : null;
  const dayFraction = (now.getTime() - today) / 864e5;
  const daysOver = daily ? d.month.filter((p) => p.costUsd > daily).length : 0;
  return (
    <div className="row">
      <Card title={t("Presupuesto mensual")} actions={m && edit}>
        {m && monthly ? (
          <div className="budget">
            <div className="kpi-row">
              <span className="live-value">{fmt.usd(monthSpent)}</span>
              <span className="muted">{t("de {x}", { x: fmt.usd(monthly) })}</span>
              <span className="muted">{fmt.pct(m.pct)}</span>
            </div>
            <div className="budget-track">
              <ProgressBar value={monthSpent} max={monthly} label={t("Presupuesto mensual")} tone={m.over ? "error" : m.near ? "warning" : "accent"} />
              <span className="budget-projection" aria-hidden="true" style={{ left: barWidth(Math.min(m.projected, monthly), monthly) }} title={t("Proyección: {x}", { x: fmt.usd(m.projected) })} />
            </div>
            <p className="note">
              {t("Proyección: {x}", { x: fmt.usd(m.projected) })} · {t("Margen: {x}", { x: fmt.usd(monthly - monthSpent) })}
            </p>
          </div>
        ) : (
          none
        )}
      </Card>
      <Card title={t("Presupuesto diario")} actions={daily ? edit : undefined}>
        {daily ? (
          <div className="budget">
            <div className="kpi-row">
              <span className="live-value">{fmt.usd(todaySpent)}</span>
              <span className="muted">{t("de {x}", { x: fmt.usd(daily) })}</span>
              <span className="muted">{fmt.pct(todaySpent / daily)}</span>
            </div>
            <ProgressBar value={todaySpent} max={daily} label={t("Presupuesto diario")} tone={todaySpent > daily ? "error" : todaySpent >= daily * 0.8 ? "warning" : "accent"} />
            <p className="note">{t("Proyección al cierre del día: {x}", { x: fmt.usd(dayFraction > 0 ? todaySpent / dayFraction : todaySpent) })}</p>
            <p className={daysOver ? "note text-error" : "note"}>{tn(daysOver, "{n} día sobre el límite este mes", "{n} días sobre el límite este mes", { n: fmt.int(daysOver) })}</p>
          </div>
        ) : (
          none
        )}
      </Card>
    </div>
  );
}

export function Pricing({ nav, settings }: ScreenProps) {
  const { filter } = useFilter();
  const key = filterKey(filter);
  const prices = useQuery<PriceRow[]>("list_prices", key, () => api.prices(filter));
  const [showUnused, setShowUnused] = useState(false);
  const allTime = useQuery<PriceRow[]>("list_prices", showUnused ? "{}" : "-", () => (showUnused ? api.prices({}) : Promise.resolve([])));
  const status = useQuery<PricingStatus>("pricing_status", "", () => api.pricingStatus());
  const dash = useDashboard(SECTIONS);
  const [refreshing, setRefreshing] = useState(false);
  const [failed, setFailed] = useState(false);

  const refresh = async () => {
    setRefreshing(true);
    setFailed(false);
    try {
      await api.refreshPrices();
      queryStore.invalidateAll();
    } catch {
      setFailed(true);
    } finally {
      setRefreshing(false);
    }
  };

  const used = prices.data ?? [];
  const seen = new Set(used.map((r) => r.model));
  const unused = showUnused ? (allTime.data ?? []).filter((r) => !seen.has(r.model) && r.prices).map((r) => ({ ...r, calls: 0, costUsd: 0 })) : [];
  const rows = [...used, ...unused];
  const missing = used.filter((r) => r.source === "missing");

  return (
    <>
      <ScreenHeader
        id="pricing"
        actions={
          <>
            {status.data && <Chip tone="neutral">{`${t(CATALOG[status.data.catalog])} · ${fmt.date(status.data.updatedAt)}`}</Chip>}
            <button type="button" className="btn" onClick={refresh} disabled={refreshing}>
              <svg className={refreshing ? "spin" : undefined} width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden>
                <path d="M20 12a8 8 0 1 1-2.3-5.7M20 4v5h-5" />
              </svg>
              {refreshing ? t("Actualizando…") : t("Actualizar precios")}
            </button>
          </>
        }
      />
      {failed && (
        <div className="partial-notice" role="alert">
          <span>
            {t("No se pudo conectar con el catálogo de LiteLLM. Se mantienen los precios en caché del {fecha}.", { fecha: status.data ? fmt.date(status.data.updatedAt) : "—" })}{" "}
            <button type="button" className="link" onClick={refresh}>
              {t("Reintentar")}
            </button>
          </span>
        </div>
      )}
      <p className="note">{t("Precios en USD por millón de tokens. Son de solo lectura: salen del catálogo de precios y no se editan aquí.")}</p>
      {prices.error && !prices.data ? (
        <Card>
          <ErrorState message={prices.error} retry={() => retryQuery("list_prices", key)} />
        </Card>
      ) : !prices.data ? (
        <Skeleton height={300} />
      ) : (
        <>
          {missing.length > 0 && (
            <Card title={t("Requiere atención")} subtitle={t("Modelos sin precio conocido: sus llamadas no suman al total")}>
              <DataTable rows={missing} columns={columns()} rowKey={(r) => r.model} paginate={false} minWidth={1000} fixedLayout />
            </Card>
          )}
          <div className="price-toolbar">
            <Switch label={t("Mostrar modelos sin usar")} checked={showUnused} onChange={setShowUnused} />
          </div>
          <Groups rows={rows} />
        </>
      )}
      {dash.snap.data && <Budgets d={dash.snap.data} monthly={settings?.monthlyBudget ?? null} daily={settings?.dailyBudget ?? null} nav={nav} />}
    </>
  );
}
