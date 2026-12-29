import { useState } from "react";
import { api, type SessionDetail as Detail, type SessionRow, type TurnRow } from "../../lib/api";
import { activityLabel, fmt, modelName } from "../../lib/format";
import { t, tn } from "../../lib/i18n";
import { retryQuery, useQuery } from "../../lib/query";
import { Card, ErrorState, Skeleton } from "../../components/Card";
import { Chip, Monogram } from "../../components/controls";
import { DataTable, type Column } from "../../components/table";
import { AreaLine } from "../../components/charts";
import type { ScreenProps } from "../../app/App";
import { sessionColumns } from "../project/ProjectDetail";
import { memoLast } from "../../lib/memoLast";

const PAGE = 25;
/** Sesiones del proyecto revisadas para encontrar la principal y los subagentes. */
const RELATED = 500;

const within = (s: SessionRow, outer: SessionRow) => s.startedAt >= outer.startedAt && s.startedAt <= outer.endedAt;

function Facts({ s }: { s: SessionRow }) {
  const facts: [string, React.ReactNode][] = [
    [
      t("Agente"),
      <span className="cell-icon" key="a">
        <Monogram agentId={s.agentId} name={s.agentName} />
        {s.agentName}
      </span>,
    ],
    [t("Proyecto"), s.project ?? t("(sin proyecto)")],
    [t("Rama"), s.branch ?? "—"],
    [t("Modelo"), s.model ? <span title={s.model}>{modelName(s.model)}</span> : "—"],
    [t("Inicio · fin"), `${fmt.dateTime(s.startedAt)} · ${fmt.time(s.endedAt)}`],
    [t("Duración"), fmt.duration(s.endedAt - s.startedAt)],
    [t("Coste"), <span className="accent" key="c">{fmt.usd(s.costUsd)}</span>],
    [t("Tokens"), t("{a} entrada · {b} salida", { a: fmt.tokens(s.inputTokens), b: fmt.tokens(s.outputTokens) })],
    [t("Acierto de caché"), fmt.pct(s.cacheHit)],
    [t("Turnos · compactaciones"), `${fmt.int(s.turns)} · ${fmt.int(s.compactions)}`],
  ];
  return (
    <dl className="facts session-facts">
      {facts.map(([k, v]) => (
        <div key={k}>
          <dt>{k}</dt>
          <dd>{v}</dd>
        </div>
      ))}
    </dl>
  );
}

const turnColumns = memoLast((): Column<TurnRow>[] => [
  { key: "n", label: "#", render: (r) => fmt.int(r.n) },
  { key: "time", label: t("Hora"), render: (r) => fmt.time(r.ts) },
  { key: "activity", label: t("Actividad"), render: (r) => t(activityLabel(r.activity)) },
  { key: "cost", label: t("Coste"), align: "right", render: (r) => <span className="cost">{fmt.usd(r.costUsd)}</span> },
  { key: "calls", label: t("Llamadas"), align: "right", render: (r) => fmt.int(r.calls) },
  { key: "tokens", label: t("Tokens (ent. · sal.)"), align: "right", render: (r) => `${fmt.tokens(r.inputTokens)} · ${fmt.tokens(r.outputTokens)}` },
  {
    key: "tools",
    label: t("Herramientas"),
    render: (r) => (
      <span className="mono">
        {r.tools.map(([tool, n]) => `${tool} ×${n}`).join(", ") || "—"}
        {r.toolErrors > 0 && <span className="text-error"> · {tn(r.toolErrors, "{n} error", "{n} errores")}</span>}
      </span>
    ),
  },
]);

function Turns({ id }: { id: string }) {
  const [offset, setOffset] = useState(0);
  const key = `${id}|${offset}`;
  const snap = useQuery("list_session_turns", key, () => api.sessionTurns(id, { limit: PAGE, offset }));
  return (
    <Card title={t("Turnos")} snap={snap} retry={() => retryQuery("list_session_turns", key)} isEmpty={(d) => d.total === 0} empty={{ title: t("Sin turnos"), text: t("Esta sesión no tiene turnos registrados.") }}>
      {(d) => <DataTable rows={d.rows} columns={turnColumns()} rowKey={(r) => r.id} minWidth={900} server={{ offset: d.offset, total: d.total, onPage: setOffset, sort: { key: "n", desc: false }, onSort: () => undefined }} />}
    </Card>
  );
}

/** Sesiones del mismo proyecto: de ellas salen la principal (si es subagente) y los subagentes. */
function useRelated(s: SessionRow | undefined) {
  const key = s ? `${s.id}|${s.projectKey ?? ""}` : "-";
  return useQuery<SessionRow[]>("related_sessions", key, async () => {
    if (!s) return [];
    const from = s.startedAt - 864e5;
    const page = await api.sessions({ from, to: s.endedAt + 864e5 }, { limit: RELATED }, s.projectKey ?? undefined);
    return page.rows.filter((x) => x.id !== s.id && x.agentId === s.agentId);
  });
}

function Content({ d, nav }: { d: Detail; nav: ScreenProps["nav"] }) {
  const s = d.session;
  const related = useRelated(s).data ?? [];
  const parent = s.isSubagent ? related.find((x) => !x.isSubagent && within(s, x)) : undefined;
  const subagents = s.isSubagent ? [] : related.filter((x) => x.isSubagent && within(x, s));
  const markers = d.compactions.map((c) => d.timeline.ts.findIndex((ts) => ts >= c)).filter((i) => i >= 0);
  return (
    <>
      <div className="session-head">
        <h1 className="mono">{s.id.slice(0, 8)}</h1>
        {s.isSubagent ? <Chip tone="info">{t("Subagente")}</Chip> : <Chip tone="accent">{t("Sesión principal")}</Chip>}
        {parent && (
          <button type="button" className="btn btn-sm" onClick={() => nav.openSession(parent.id)}>
            {t("Ver sesión principal")}
          </button>
        )}
      </div>
      <Card>
        <Facts s={s} />
      </Card>
      <Card title={t("Coste acumulado")} subtitle={d.compactions.length ? t("Las líneas marcan las compactaciones") : undefined}>
        <AreaLine values={d.timeline.cost} labels={d.timeline.ts.map(fmt.time)} markers={markers} markerLabel={t("Compactación")} ariaLabel={t("Coste acumulado")} format={fmt.usd} />
      </Card>
      <Turns id={s.id} />
      {subagents.length > 0 && (
        <Card title={t("Subagentes lanzados en esta sesión")}>
          <DataTable rows={subagents} columns={sessionColumns()} rowKey={(r) => r.id} onRowClick={(r) => nav.openSession(r.id)} defaultSort={{ key: "started", desc: false }} minWidth={900} />
        </Card>
      )}
    </>
  );
}

export function SessionDetail({ sessionId, nav }: ScreenProps) {
  const id = sessionId ?? "";
  const snap = useQuery<Detail>("get_session_detail", id, () => api.sessionDetail(id));
  if (snap.error && !snap.data)
    return (
      <Card>
        <ErrorState message={snap.error} retry={() => retryQuery("get_session_detail", id)} />
      </Card>
    );
  if (!snap.data) return <Skeleton height={420} />;
  return <Content d={snap.data} nav={nav} />;
}
