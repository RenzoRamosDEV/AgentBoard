import { useState } from "react";
import { api, type AgentRow, type BreakdownRow, type Filter, type PriceRow, type PriceSource, type PricingStatus, type ScopedBudget, type Settings } from "../lib/api";
import { fmt } from "../lib/format";
import { filterKey, queryStore, useQuery, type QueryStore } from "../lib/query";
import { t } from "../lib/i18n";
import { monthStart, projectMonth } from "../lib/period";
import { BRANDS, brandOf, compareModels, type Brand } from "../lib/modelBrand";
import { DataTable, type Column } from "../components/DataTable";
import { Select } from "../components/Select";

/** Columnas de precio, en el orden de `PriceRow.prices`. */
const FIELD_LABELS = ["Entrada", "Salida", "Caché lect.", "Caché 5 min", "Caché 1 h"];

/** Etiqueta de cada origen; LiteLLM y models.dev son nombres propios y no se traducen. */
export const SOURCES: Record<PriceSource, { label: string; className: string }> = {
  litellm: { label: "LiteLLM", className: "src-catalog" },
  snapshot: { label: "Snapshot", className: "src-catalog" },
  manual: { label: "Manual", className: "src-catalog" },
  modelsdev: { label: "models.dev", className: "src-catalog" },
  local: { label: "Local (gratis)", className: "src-local" },
  reported: { label: "Coste del agente", className: "src-reported" },
  missing: { label: "Falta precio", className: "src-missing" },
};

const CATALOG_KINDS: Record<PricingStatus["catalog"], string> = { live: "en vivo", cache: "en caché", snapshot: "integrado" };

/** «Catálogo: en caché · actualizado 12 dic 2026». */
export function catalogStatusText(status: PricingStatus): string {
  return t("Catálogo: {origen} · actualizado {fecha}", { origen: t(CATALOG_KINDS[status.catalog]), fecha: fmt.date(status.updatedAt) });
}

/**
 * Descarga el catálogo y deja obsoletas todas las consultas: los orígenes de la tabla salen del
 * catálogo vigente y pueden cambiar aunque ningún precio cambie, sin esperar al aviso `data:changed`.
 */
export async function refreshCatalog(refresh: () => Promise<PricingStatus>, store: QueryStore = queryStore): Promise<PricingStatus> {
  const status = await refresh();
  store.invalidateAll();
  return status;
}

/** Aviso de los modelos usados sin precio; `null` si no hay ninguno. */
export function missingPricesText(missing: PriceRow[]): string | null {
  if (!missing.length) return null;
  return t(missing.length === 1 ? "1 modelo sin precio ({m}) · {c} llamadas se cuentan a $0." : "{n} modelos sin precio ({m}) · {c} llamadas se cuentan a $0.", {
    n: missing.length,
    m: missing.map((r) => r.model).join(", "),
    c: fmt.int(missing.reduce((a, r) => a + r.calls, 0)),
  });
}

/** Precio en USD por millón de tokens, sin el ruido de pasar de USD por token a por millón. */
export function formatPrice(n: number): string {
  return String(Number(n.toPrecision(6)));
}

/** Texto del campo → número válido (≥ 0); vacío cuenta como 0; `null` si no es válido. */
export function parsePrice(v: string): number | null {
  const s = v.trim().replace(",", ".");
  if (s === "") return 0;
  const n = Number(s);
  return Number.isFinite(n) && n >= 0 ? n : null;
}

export interface PriceGroup {
  brand: Brand;
  rows: PriceRow[];
  calls: number;
  costUsd: number;
  open: boolean;
}

/**
 * Reparte las filas: arriba las que no tienen precio y el resto por marca. `toggled` es lo que el
 * usuario ha abierto o plegado; sin pulsar, un grupo está abierto si tiene llamadas.
 */
export function groupPrices(rows: PriceRow[], toggled: Partial<Record<Brand, boolean>>): { top: PriceRow[]; groups: PriceGroup[] } {
  const top = rows.filter((r) => r.source === "missing");
  const priced = rows.filter((r) => r.source !== "missing");
  const groups = BRANDS.flatMap((brand): PriceGroup[] => {
    const byName = compareModels(brand);
    const own = priced.filter((r) => brandOf(r) === brand).sort((a, b) => byName(a.model, b.model));
    if (!own.length) return [];
    const calls = own.reduce((a, r) => a + r.calls, 0);
    const costUsd = own.reduce((a, r) => a + r.costUsd, 0);
    return [{ brand, rows: own, calls, costUsd, open: toggled[brand] ?? calls > 0 }];
  });
  return { top, groups };
}

/** Los nombres de marca no se traducen. */
const BRAND_NAMES: Record<Exclude<Brand, "other">, string> = { claude: "Claude", gpt: "GPT", opencode: "OpenCode" };

function Progress({ label, spent, limit, hint }: { label: string; spent: number; limit: number; hint: string }) {
  const ratio = limit > 0 ? spent / limit : 0;
  const tone = ratio >= 1 ? "critical" : ratio >= 0.8 ? "warn" : "good";
  return (
    <div className="budget-progress">
      <div className="budget-progress-head">
        <span>{label}</span>
        <span className={`num ${tone}`}>{fmt.pct(ratio)}</span>
      </div>
      <div className="bar-track">
        <div className={`bar-fill fill-${tone}`} style={{ width: `${Math.min(100, ratio * 100)}%` }} />
      </div>
      <span className="muted small num">{hint}</span>
    </div>
  );
}

/** Apartado Precios y presupuestos: precios del catálogo (solo lectura) y presupuestos. */
export function Pricing({
  filter,
  settings,
  onSave,
  agents,
}: {
  filter: Filter;
  settings: Settings;
  onSave: (s: Settings) => Promise<void>;
  agents: AgentRow[];
}) {
  const pricesQ = useQuery<PriceRow[]>("list_prices", filterKey(filter), () => api.prices(filter));
  const rows = pricesQ.data ?? null;
  const statusQ = useQuery<PricingStatus>("pricing_status", "", () => api.pricingStatus());
  // El estado que devolvió el último «Actualizar precios», más reciente que el de la consulta.
  const [refreshed, setRefreshed] = useState<PricingStatus | null>(null);
  const [refreshing, setRefreshing] = useState(false);
  // Solo lo que el usuario ha pulsado; el resto lo decide `groupPrices`.
  const [toggled, setToggled] = useState<Partial<Record<Brand, boolean>>>({});
  const [saving, setSaving] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [opError, setOpError] = useState<string | null>(null);
  // Gasto del mes (todos los agentes y proyectos) para las barras de presupuesto.
  const now = new Date();
  const m: Filter = { from: monthStart(now).getTime() };
  const today: Filter = { from: new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() };
  const monthQ = useQuery("pricing_month", `${m.from}|${today.from}`, async () => {
    const [sm, st, projects, ags] = await Promise.all([api.summary(m), api.summary(today), api.breakdown(m, "project"), api.breakdown(m, "agent")]);
    return { total: sm.costUsd, today: st.costUsd, projects, agents: ags };
  });
  const month = monthQ.data ?? null;
  const error = pricesQ.error ?? monthQ.error;

  if (error) return <div className="main error">{t("No se pudieron cargar los datos: {e}", { e: error })}</div>;
  if (!rows) return <div className="main muted">{t("Cargando…")}</div>;

  const missingNotice = missingPricesText(rows.filter((r) => r.source === "missing"));
  const { top, groups } = groupPrices(rows, toggled);
  const status = refreshed ?? statusQ.data ?? null;

  const flash = (message: string) => {
    setNotice(message);
    setTimeout(() => setNotice(null), 2500);
  };
  const save = async (next: Settings, message: string) => {
    setSaving(true);
    setOpError(null);
    try {
      await onSave(next);
      flash(message);
      return true;
    } catch (e) {
      setOpError(t("No se pudo guardar: {e}", { e: String(e) }));
      return false;
    } finally {
      setSaving(false);
    }
  };

  const refreshPrices = async () => {
    setRefreshing(true);
    setOpError(null);
    try {
      setRefreshed(await refreshCatalog(api.refreshPrices));
      flash(t("Precios actualizados."));
    } catch (e) {
      setOpError(t("No se pudieron actualizar los precios: {e}", { e: String(e) }));
    } finally {
      setRefreshing(false);
    }
  };

  const columns: Column<PriceRow>[] = [
    { header: t("Modelo"), cell: (r) => <span title={r.model}>{r.model}</span>, className: "mono", width: "minmax(150px, 1fr)" },
    ...FIELD_LABELS.map(
      (label, i): Column<PriceRow> => ({
        header: t(label),
        cell: (r) => (r.prices ? formatPrice(r.prices[i]) : "–"),
        align: "right",
        width: "84px",
        className: "num",
      }),
    ),
    {
      header: t("Origen"),
      cell: (r) => <span className={`src-tag ${SOURCES[r.source].className}`}>{t(SOURCES[r.source].label)}</span>,
      width: "118px",
    },
    { header: t("Llamadas"), cell: (r) => (r.calls ? fmt.int(r.calls) : "–"), align: "right", width: "72px", className: "secondary", sort: (r) => r.calls },
    { header: t("Coste"), cell: (r) => fmt.usd(r.costUsd), align: "right", width: "84px", className: "num", sort: (r) => r.costUsd },
  ];

  const table = (list: PriceRow[]) => <DataTable rows={list} rowKey={(r) => r.model} columns={columns} collapse={false} rowClassName={(r) => (r.source === "missing" ? "row-missing" : "")} />;

  // --- Presupuestos -----------------------------------------------------------------
  const factor = month && month.total > 0 ? projectMonth(month.total) / month.total : 1;
  const spentOf = (b: ScopedBudget) => (month ? ((b.kind === "project" ? month.projects : month.agents).find((r) => r.key === b.key)?.costUsd ?? 0) : 0);

  return (
    <div className="main">
      <header className="page-head">
        <h1>
          {t("Precios y presupuestos")} <span className="muted">· {t("se guardan en settings.json")}</span>
        </h1>
      </header>
      {missingNotice && <div className="notice warn">{missingNotice}</div>}
      {notice && <div className="notice good-notice">{notice}</div>}
      {opError && (
        <div className="notice warn notice-row">
          <span>{opError}</span>
          <button className="button" onClick={() => setOpError(null)}>
            {t("Cerrar")}
          </button>
        </div>
      )}
      <div className="grid-pricing">
        <section className="panel">
          <header className="panel-head">
            <div className="panel-title">
              <h2>{t("Precios por modelo")}</h2>
              <span className="muted">{t("USD por millón de tokens")}</span>
            </div>
            <div className="topbar-spacer" />
            {status && <span className="muted small">{catalogStatusText(status)}</span>}
            <button className="button" onClick={refreshPrices} disabled={refreshing}>
              {t(refreshing ? "Actualizando…" : "Actualizar precios")}
            </button>
          </header>
          {(top.length > 0 || !groups.length) && table(top)}
          {groups.map((g) => (
            <div key={g.brand} className="price-group">
              <button type="button" className="price-group-head" aria-expanded={g.open} onClick={() => setToggled({ ...toggled, [g.brand]: !g.open })}>
                <span aria-hidden="true">{g.open ? "▾" : "▸"}</span>
                <strong>{g.brand === "other" ? t("Otros") : BRAND_NAMES[g.brand]}</strong>
                <span className="muted small num">
                  {t(g.rows.length === 1 ? "1 modelo" : "{n} modelos", { n: g.rows.length })} · {t(g.calls === 1 ? "1 llamada" : "{n} llamadas", { n: fmt.int(g.calls) })} · {fmt.usd(g.costUsd)}
                </span>
              </button>
              {g.open && table(g.rows)}
            </div>
          ))}
        </section>

        <Budgets settings={settings} month={month} factor={factor} spentOf={spentOf} agents={agents} saving={saving} save={save} />
      </div>
    </div>
  );
}

function Budgets({
  settings,
  month,
  factor,
  spentOf,
  agents,
  saving,
  save,
}: {
  settings: Settings;
  month: { total: number; today: number; projects: BreakdownRow[]; agents: BreakdownRow[] } | null;
  factor: number;
  spentOf: (b: ScopedBudget) => number;
  agents: AgentRow[];
  saving: boolean;
  save: (s: Settings, message: string) => Promise<boolean>;
}) {
  const [monthly, setMonthly] = useState(settings.monthlyBudget?.toString() ?? "");
  const [daily, setDaily] = useState(settings.dailyBudget?.toString() ?? "");
  const [kind, setKind] = useState<"project" | "agent">("project");
  const [key, setKey] = useState("");
  const [amount, setAmount] = useState("");
  const num = (v: string) => (v.trim() === "" ? null : parsePrice(v));
  const validTop = num(monthly) !== null || monthly.trim() === "";
  const validDay = num(daily) !== null || daily.trim() === "";
  const dirtyTop = (settings.monthlyBudget?.toString() ?? "") !== monthly.trim() || (settings.dailyBudget?.toString() ?? "") !== daily.trim();

  const options = kind === "project"
    ? (month?.projects ?? []).map((r) => ({ key: r.key, label: r.label }))
    : agents.map((a) => ({ key: a.id, label: a.name }));
  const free = options.filter((o) => !settings.budgets.some((b) => b.kind === kind && b.key === o.key));
  const amountN = parsePrice(amount);

  const add = () => {
    const opt = free.find((o) => o.key === key) ?? free[0];
    if (!opt || !amountN) return;
    save({ ...settings, budgets: [...settings.budgets, { kind, key: opt.key, label: opt.label, monthly: amountN }] }, t("Presupuesto añadido."));
    setAmount("");
    setKey("");
  };
  const remove = (b: ScopedBudget) => save({ ...settings, budgets: settings.budgets.filter((x) => x !== b) }, t("Presupuesto quitado."));

  return (
    <section className="panel budgets">
      <header className="panel-head">
        <div className="panel-title">
          <h2>{t("Presupuestos")}</h2>
        </div>
      </header>
      <div className="budget-fields">
        <label className="field">
          <span>{t("Mensual (USD)")}</span>
          <input inputMode="decimal" placeholder={t("sin límite")} value={monthly} onChange={(e) => setMonthly(e.target.value)} className={validTop ? "" : "invalid"} />
        </label>
        <label className="field">
          <span>{t("Diario (USD)")}</span>
          <input inputMode="decimal" placeholder={t("sin límite")} value={daily} onChange={(e) => setDaily(e.target.value)} className={validDay ? "" : "invalid"} />
        </label>
      </div>
      <button
        className="button primary budget-save"
        disabled={!dirtyTop || !validTop || !validDay || saving}
        onClick={() => save({ ...settings, monthlyBudget: num(monthly), dailyBudget: num(daily) }, t("Presupuestos guardados."))}
      >
        {t("Guardar")}
      </button>
      {month && settings.monthlyBudget != null && settings.monthlyBudget > 0 && (
        <Progress
          label={t("Este mes")}
          spent={month.total * factor}
          limit={settings.monthlyBudget}
          hint={t("{s} gastado · proyección {p} de {b}", { s: fmt.usd(month.total), p: fmt.usd(month.total * factor), b: fmt.usd(settings.monthlyBudget) })}
        />
      )}
      {month && settings.dailyBudget != null && settings.dailyBudget > 0 && (
        <Progress label={t("Hoy")} spent={month.today} limit={settings.dailyBudget} hint={t("{s} de {b}", { s: fmt.usd(month.today), b: fmt.usd(settings.dailyBudget) })} />
      )}

      <div className="budget-scoped">
        <h3>{t("Por proyecto y agente")}</h3>
        {settings.budgets.map((b) => (
          <div key={`${b.kind}:${b.key}`} className="scoped-row">
            <Progress
              label={`${b.label} · ${t(b.kind === "project" ? "proyecto" : "agente")}`}
              spent={spentOf(b) * factor}
              limit={b.monthly}
              hint={t("{s} gastado · proyección {p} de {b}", { s: fmt.usd(spentOf(b)), p: fmt.usd(spentOf(b) * factor), b: fmt.usd(b.monthly) })}
            />
            <button className="link" onClick={() => remove(b)} disabled={saving} aria-label={t("Quitar el presupuesto de {n}", { n: b.label })}>
              {t("Quitar")}
            </button>
          </div>
        ))}
        {!settings.budgets.length && <p className="muted small">{t("Acota el gasto de un proyecto o de un agente concreto.")}</p>}
        <div className="scoped-add">
          <Select
            ariaLabel={t("Tipo")}
            value={kind}
            options={[
              { value: "project", label: t("Proyecto") },
              { value: "agent", label: t("Agente") },
            ]}
            onChange={(k: "project" | "agent") => (setKind(k), setKey(""))}
          />
          {free.length ? (
            <Select ariaLabel={t(kind === "project" ? "Proyecto" : "Agente")} value={key || free[0].key} options={free.map((o) => ({ value: o.key, label: o.label }))} onChange={setKey} />
          ) : (
            <span className="muted small">{t("Todos tienen ya presupuesto")}</span>
          )}
          <input inputMode="decimal" placeholder={t("USD/mes")} value={amount} onChange={(e) => setAmount(e.target.value)} aria-label={t("Importe mensual")} />
          <button className="button" onClick={add} disabled={!free.length || !amountN || saving}>
            {t("Añadir")}
          </button>
        </div>
      </div>
      <fieldset className="alert-prefs">
        <legend>{t("Avisos")}</legend>
        {(
          [
            ["alertAt80", "Notificar al llegar al 80 %"],
            ["alertAt100", "Notificar al superar el 100 %"],
            ["trayShowsToday", "Mostrar el gasto de hoy en la bandeja"],
          ] as const
        ).map(([k, label]) => (
          <label key={k} className="check">
            <input type="checkbox" checked={settings[k]} disabled={saving} onChange={(e) => save({ ...settings, [k]: e.target.checked }, t("Avisos guardados."))} />
            {t(label)}
          </label>
        ))}
      </fieldset>
      <p className="muted small">{t("Los mensuales comparan la proyección del mes; el diario, el gasto de hoy.")}</p>
    </section>
  );
}
