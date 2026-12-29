import { useMemo } from "react";
import type { BreakdownRow, PriceRow } from "../../lib/api";
import { fmt, modelName } from "../../lib/format";
import { t, tn } from "../../lib/i18n";
import type { DashboardPart } from "../../lib/useData";
import { Card, ErrorState, Skeleton } from "../../components/Card";
import { Chip } from "../../components/controls";
import { DataTable, type Column } from "../../components/table";
import { HBars, Meter } from "../../components/charts";
import type { ScreenProps } from "../../app/App";
import { ModelsShare, Partial, ScreenHeader, useDashboard, usePrices } from "../common";
import { memoLast } from "../../lib/memoLast";

/** Los apartados del Resumen que lee esta pantalla. */
const SECTIONS = ["summary", "models", "activity"] as const;
type Data = DashboardPart<(typeof SECTIONS)[number]>;

type Quality = { editTurns: number; oneShot: number | null };

function CostCell({ row, source, max }: { row: BreakdownRow; source: PriceRow["source"] | undefined; max: number }) {
  if (source === "local") return <Chip tone="success">{t("Local · gratis")}</Chip>;
  if (source === "free") return <Chip tone="success">{t("Gratis")}</Chip>;
  if (!row.hasPrice || source === "missing")
    return (
      <span title={t("No suma al total")}>
        <Chip tone="warning">{t("Sin precio")}</Chip>
      </span>
    );
  return (
    <span className="meter-cell">
      <span className="cost">{fmt.usd(row.costUsd)}</span>
      <Meter value={row.costUsd} max={max} />
    </span>
  );
}

/** Columnas recordadas mientras no cambien sus argumentos ni el idioma. */
const ranking = memoLast(buildRanking);

function buildRanking(quality: Map<string, Quality>, sources: Map<string, PriceRow["source"]>, maxCost: number): Column<BreakdownRow>[] {
  const q = (r: BreakdownRow) => quality.get(r.key);
  return [
    { key: "model", label: t("Modelo"), sortValue: (r) => r.label, render: (r) => (
        <span className="cell-two">
          <span>{modelName(r.label)}</span>
          <small className="mono">{r.label}</small>
        </span>
      ),
    },
    { key: "cost", label: t("Coste"), sortValue: (r) => r.costUsd, render: (r) => <CostCell row={r} source={sources.get(r.key)} max={maxCost} /> },
    { key: "calls", label: t("Llamadas"), align: "right", sortValue: (r) => r.calls, render: (r) => fmt.int(r.calls) },
    { key: "sessions", label: t("Sesiones"), align: "right", sortValue: (r) => r.sessions, render: (r) => fmt.int(r.sessions) },
    { key: "perCall", label: t("$/llamada"), align: "right", sortValue: (r) => (r.calls ? r.costUsd / r.calls : 0), render: (r) => fmt.usd(r.calls ? r.costUsd / r.calls : 0) },
    { key: "cache", label: t("Caché"), align: "right", sortValue: (r) => r.cacheHit, render: (r) => fmt.pct(r.cacheHit) },
    { key: "edit", label: t("Turnos edición"), align: "right", sortValue: (r) => q(r)?.editTurns ?? 0, render: (r) => fmt.int(q(r)?.editTurns ?? 0) },
    { key: "oneShot", label: t("A la primera"), align: "right", sortValue: (r) => q(r)?.oneShot ?? -1, render: (r) => (q(r)?.oneShot == null ? "—" : fmt.pct(q(r)!.oneShot!)) },
  ];
}

function Content({ d, prices }: { d: Data; prices: PriceRow[] | undefined }) {
  // Mapas estables por datos: las columnas del ranking se recuerdan mientras no cambien.
  const quality = useMemo(() => new Map(d.activity.models.map((m) => [m.model, m])), [d.activity.models]);
  const sources = useMemo(() => new Map((prices ?? []).map((p) => [p.model, p.source])), [prices]);
  const withData = d.activity.models;
  return (
    <>
      <div className="row">
        <Card title={t("Reparto del gasto")}>
          <ModelsShare rows={d.models.filter((m) => m.costUsd > 0)} footer={(total) => t("{total} con precio", { total: fmt.usd(total) })} />
        </Card>
        <Card title={t("Edición y acierto a la primera")} subtitle={t("Turnos de edición y proporción que no necesitó corrección")}>
          <div className="quality">
            {withData.map((m) => (
              <div key={m.model} className="quality-row">
                <span className="ellipsis">{modelName(m.model)}</span>
                <span className="muted">{tn(m.editTurns, "{n} turno de edición", "{n} turnos de edición", { n: fmt.int(m.editTurns) })}</span>
                {m.oneShot == null ? (
                  <span className="faint">{t("sin datos suficientes")}</span>
                ) : (
                  <HBars ariaLabel={t("Acierto a la primera de {modelo}", { modelo: modelName(m.model) })} items={[{ key: m.model, label: "", value: m.oneShot, text: fmt.pct(m.oneShot), color: "var(--success)" }]} />
                )}
              </div>
            ))}
          </div>
        </Card>
      </div>
      <Card title={t("Ranking de modelos")}>
        <DataTable rows={d.models} columns={ranking(quality, sources, Math.max(0, ...d.models.map((m) => m.costUsd)))} rowKey={(r) => r.key} defaultSort={{ key: "cost", desc: true }} minWidth={900} />
      </Card>
    </>
  );
}

export function Models({ nav }: ScreenProps) {
  const { snap, retry } = useDashboard(SECTIONS);
  const prices = usePrices();
  const d = snap.data;
  return (
    <>
      <ScreenHeader id="model" />
      <Partial unpriced={d?.summary.unpricedModels} nav={nav} />
      {snap.error && !d ? (
        <Card>
          <ErrorState message={snap.error} retry={retry} />
        </Card>
      ) : !d ? (
        <Skeleton height={420} />
      ) : (
        <Content d={d} prices={prices.snap.data} />
      )}
    </>
  );
}
