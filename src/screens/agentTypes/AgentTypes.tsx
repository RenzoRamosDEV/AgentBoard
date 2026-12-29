import { useMemo } from "react";
import type { BreakdownRow } from "../../lib/api";
import { fmt } from "../../lib/format";
import { t } from "../../lib/i18n";
import type { DashboardPart } from "../../lib/useData";
import { Card, EmptyState, ErrorState, Skeleton } from "../../components/Card";
import { Kpi, Monogram } from "../../components/controls";
import { DataTable, type Column } from "../../components/table";
import { Meter } from "../../components/charts";
import { barWidth } from "../../lib/chart";
import type { ScreenProps } from "../../app/App";
import { ScreenHeader, useDashboard } from "../common";
import { pct1 } from "../tools/Tools";

/** Los apartados del Resumen que lee esta pantalla. */
const SECTIONS = ["agentTypes", "agents"] as const;
type Data = DashboardPart<(typeof SECTIONS)[number]>;

interface Split {
  agent: BreakdownRow;
  main: number;
  types: (BreakdownRow & { color: string })[];
}

/** Por agente: gasto de la conversación principal (el total menos sus subagentes) y de cada tipo. */
function splits(d: Data, colorOf: (label: string) => string): Split[] {
  return d.agents
    .map((agent) => {
      const types = d.agentTypes.filter((x) => x.agent === agent.key).sort((a, b) => b.costUsd - a.costUsd);
      const sub = types.reduce((a, x) => a + x.costUsd, 0);
      return { agent, main: Math.max(0, agent.costUsd - sub), types: types.map((x) => ({ ...x, color: colorOf(x.label) })) };
    })
    .filter((s) => s.agent.costUsd > 0);
}

function SplitBar({ s }: { s: Split }) {
  const total = s.agent.costUsd;
  return (
    <div className="split">
      <span className="split-label">
        <Monogram agentId={s.agent.key} name={s.agent.label} />
        {s.agent.label}
      </span>
      <span className="split-bar" role="img" aria-label={t("{agente}: {principal} principal, {sub} en subagentes", { agente: s.agent.label, principal: fmt.usd(s.main), sub: fmt.usd(total - s.main) })}>
        <span className="split-seg" style={{ width: barWidth(s.main, total), background: "var(--chart-neutral)" }} title={`${t("Conversación principal")}: ${fmt.usd(s.main)}`} />
        {s.types.map((x) => (
          <span key={x.key} className="split-seg" style={{ width: barWidth(x.costUsd, total), background: x.color }} title={`${x.label}: ${fmt.usd(x.costUsd)}`} />
        ))}
      </span>
      <span className="mono">{fmt.usd(total)}</span>
    </div>
  );
}

function Content({ d }: { d: Data }) {
  const labels = [...new Set([...d.agentTypes].sort((a, b) => b.costUsd - a.costUsd).map((x) => x.label))];
  const colorOf = (label: string) => `var(--cat-${(labels.indexOf(label) % 8) + 1})`;
  const rows = splits(d, colorOf);
  const total = rows.reduce((a, s) => a + s.agent.costUsd, 0);
  const main = rows.reduce((a, s) => a + s.main, 0);
  const sub = total - main;
  const top = [...d.agentTypes].sort((a, b) => b.costUsd - a.costUsd)[0];
  const agentCost = new Map(d.agents.map((a) => [a.key, a]));
  // Columnas por datos: un array nuevo en cada pintado obligaría a la tabla a reordenar.
  const columns = useMemo((): Column<BreakdownRow>[] => [
    {
      key: "type",
      label: t("Tipo"),
      sortValue: (r) => r.label,
      render: (r) => (
        <span className="cell-icon">
          <span className="legend-swatch" style={{ background: colorOf(r.label) }} />
          {r.label}
        </span>
      ),
    },
    { key: "agent", label: t("Agente"), sortValue: (r) => r.agent ?? "", render: (r) => agentCost.get(r.agent ?? "")?.label ?? r.agent ?? "—" },
    {
      key: "cost",
      label: t("Coste"),
      sortValue: (r) => r.costUsd,
      render: (r) => (
        <span className="meter-cell">
          <span className="cost">{fmt.usd(r.costUsd)}</span>
          <Meter value={r.costUsd} max={top?.costUsd ?? 0} />
        </span>
      ),
    },
    {
      key: "share",
      label: t("% del agente"),
      align: "right",
      sortValue: (r) => r.costUsd / (agentCost.get(r.agent ?? "")?.costUsd || 1),
      render: (r) => {
        const a = agentCost.get(r.agent ?? "")?.costUsd ?? 0;
        return pct1(a > 0 ? r.costUsd / a : 0);
      },
    },
  ], [d]);

  return (
    <>
      <div className="kpis">
        <Kpi label={t("Conversación principal")} value={fmt.usd(main)} sub={pct1(total > 0 ? main / total : 0)} />
        <Kpi highlight label={t("Subagentes")} value={fmt.usd(sub)} sub={pct1(total > 0 ? sub / total : 0)} />
        <Kpi label={t("Tipo de subagente más caro")} value={top.label} sub={fmt.usd(top.costUsd)} />
      </div>
      <Card title={t("Principal frente a subagentes")} subtitle={t("En gris, la conversación principal; en color, cada tipo de subagente")}>
        <div className="splits">
          {rows.map((s) => (
            <SplitBar key={s.agent.key} s={s} />
          ))}
        </div>
      </Card>
      <Card title={t("Desglose por tipo de subagente")}>
        <DataTable rows={d.agentTypes} columns={columns} rowKey={(r) => r.key} defaultSort={{ key: "cost", desc: true }} minWidth={620} />
      </Card>
    </>
  );
}

export function AgentTypes(_: ScreenProps) {
  const { snap, retry } = useDashboard(SECTIONS);
  const d = snap.data;
  return (
    <>
      <ScreenHeader id="agentTypes" />
      {snap.error && !d ? (
        <Card>
          <ErrorState message={snap.error} retry={retry} />
        </Card>
      ) : !d ? (
        <Skeleton height={420} />
      ) : d.agentTypes.length === 0 ? (
        <Card>
          <EmptyState title={t("Sin subagentes en el periodo")} text={t("Cuando un agente lance subagentes, aquí verás cuánto gastan frente a la conversación principal.")} />
        </Card>
      ) : (
        <Content d={d} />
      )}
    </>
  );
}
