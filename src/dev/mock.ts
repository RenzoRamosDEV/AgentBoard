/**
 * Datos de ejemplo para desarrollar la UI en un navegador normal (`npm run dev`),
 * sin el núcleo Rust. Solo se carga en modo dev (o en la build `perf` de medición) y fuera de Tauri.
 */
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { REBUILD_STATUS, type AgentRow, type BreakdownRow, type Filter, type Point, type ProjectMerge, type RebuildStatus } from "../lib/api";

const DAY = 864e5;
const now = Date.now();
const monthStart = new Date(new Date().getFullYear(), new Date().getMonth(), 1).getTime();

const models = [
  { key: "claude-fable-5-1", label: "claude-fable-5-1", costUsd: 62.1, calls: 742, errors: 0, cacheHit: 0.971, hasPrice: true, sessions: 0, overheadTokens: 0 },
  { key: "claude-opus-5-5", label: "claude-opus-5-5", costUsd: 41.2, calls: 1840, errors: 0, cacheHit: 0.91, hasPrice: true, sessions: 0, overheadTokens: 0 },
  { key: "claude-sonnet-5", label: "claude-sonnet-5", costUsd: 9.8, calls: 1210, errors: 0, cacheHit: 0.87, hasPrice: true, sessions: 0, overheadTokens: 0 },
  { key: "gpt-5-codex", label: "gpt-5-codex", costUsd: 4.1, calls: 320, errors: 0, cacheHit: 0.62, hasPrice: true, sessions: 0, overheadTokens: 0 },
  { key: "claude-haiku-4-5", label: "claude-haiku-4-5", costUsd: 0.9, calls: 410, errors: 0, cacheHit: 0.8, hasPrice: true, sessions: 0, overheadTokens: 0 },
  { key: "modelo-local", label: "modelo-local", costUsd: 0, calls: 12, errors: 0, cacheHit: 0, hasPrice: false, sessions: 0, overheadTokens: 0 },
];
const row = (label: string, costUsd: number, calls: number, errors = 0, sessions = 0) => ({
  key: label, label, costUsd, calls, errors, cacheHit: 0.85, hasPrice: true, sessions, overheadTokens: sessions ? 10_600 + sessions * 20 : 0,
});

const HOUR = 3_600_000;
const sessionRows = [
  ["s1", "claude-code", "Claude Code", "AgentBoard", "feat/v2-sesiones", "claude-opus-4-5", 0, 6.9, 38.62, 312, 24, 4, 486, 11],
  ["s2", "claude-code", "Claude Code", "tuio-web", "fix/pagos", "claude-opus-4-5", 1.1, 1.86, 27.35, 240, 18, 3, 301, 6],
  ["s3", "codex", "Codex CLI", "tuio-web", "main", "gpt-5-codex", 1.5, 0.8, 6.8, 90, 0, 0, 70, 3],
  ["s4", "claude-code", "Claude Code", "AgentBoard", "main", "claude-sonnet-5", 2.3, 1.16, 9.44, 150, 15, 1, 180, 2],
  ["s5", "opencode", "OpenCode", "scripts", "main", "claude-sonnet-5", 3.1, 0.37, 2.15, 40, 6, 0, 35, 0],
  ["s6", "claude-code", "Claude Code", "infra", "chore/modulos", "claude-opus-4-5", 4.2, 3.07, 24.9, 280, 31, 4, 410, 9],
  ["s7", "claude-code", "Claude Code", "infra", "main", "claude-haiku-4-5", 6.4, 0.23, 0.38, 20, 4, 0, 18, 0],
  ["s8", "opencode", "OpenCode", "tuio-web", "fix/timeouts", "modelo-local", 9.0, 0.66, 0, 60, 10, 0, 50, 1],
] as const;
const sessions = [
  { id: "live-codex", agentId: "codex", agentName: "Codex CLI", projectId: 1, project: "AgentBoard", branch: "feat/v2", startedAt: now - 60_000, endedAt: now - 20_000, model: "gpt-5-codex", costUsd: 0.12, calls: 3, cacheHit: 0.8, inputTokens: 90_000, outputTokens: 900, hasPrice: true, turns: 1, compactions: 0, toolCalls: 2, toolErrors: 0, subagentCalls: 0, isSubagent: false, projectKey: "/AgentBoard" },
  ...sessionRows.map(([id, agentId, agentName, project, branch, model, daysAgo, hours, costUsd, calls, turns, compactions, toolCalls, toolErrors], i) => {
  const startedAt = now - daysAgo * DAY - hours * HOUR;
  return {
    id, agentId, agentName, projectId: i + 1, project, branch, startedAt, endedAt: startedAt + hours * HOUR, model, costUsd, calls,
    cacheHit: 0.9 + (i % 4) * 0.02, inputTokens: calls * 90_000, outputTokens: calls * 900, hasPrice: model !== "modelo-local",
    turns, compactions, toolCalls, toolErrors, subagentCalls: i % 3 === 0 ? 12 : 0, isSubagent: false, projectKey: `/${project}`,
  };
}),
];

function mockProjects() {
  const by = new Map<string, typeof sessions>();
  for (const x of sessions) by.set(x.project, [...(by.get(x.project) ?? []), x]);
  return [...by.entries()].map(([name, ss], i) => ({
    key: `/${name}`, projectId: i + 1, name, path: `/home/u/Proyectos/${name}`,
    agents: [...new Map(ss.map((x) => [x.agentId, { id: x.agentId, name: x.agentName }])).values()],
    branches: [...new Set(ss.map((x) => x.branch))], model: ss[0].model, sessions: ss.length,
    activeMs: ss.reduce((a, x) => a + x.endedAt - x.startedAt, 0), turns: ss.reduce((a, x) => a + x.turns, 0),
    compactions: ss.reduce((a, x) => a + x.compactions, 0), toolCalls: ss.reduce((a, x) => a + x.toolCalls, 0),
    toolErrors: ss.reduce((a, x) => a + x.toolErrors, 0), subagentCalls: ss.reduce((a, x) => a + x.subagentCalls, 0),
    costUsd: ss.reduce((a, x) => a + x.costUsd, 0), calls: ss.reduce((a, x) => a + x.calls, 0), cacheHit: 0.95,
    hasPrice: ss.every((x) => x.hasPrice), firstTs: Math.min(...ss.map((x) => x.startedAt)), lastTs: Math.max(...ss.map((x) => x.endedAt)),
  })).sort((a, b) => b.costUsd - a.costUsd);
}

function sessionDetail(id: string) {
  const s = sessions.find((x) => x.id === id) ?? sessions[0];
  const n = Math.max(s.turns, 1);
  const weights = Array.from({ length: n }, (_, i) => 1 + i * 0.12 + ((i * 7) % 5) * 0.2);
  const total = weights.reduce((a, b) => a + b, 0);
  const span = s.endedAt - s.startedAt;
  const acts = ["feature", "coding", "testing", "debugging", "exploration"];
  const turns = weights.map((w, i) => ({
    n: i + 1, id: `${id}-t${i}`, ts: s.startedAt + (span * i) / n, activity: acts[(i * 3) % acts.length],
    costUsd: (s.costUsd * w) / total, calls: Math.round(s.calls / n), inputTokens: 400_000 + i * 90_000, outputTokens: 6000 + i * 700,
    tools: [["Edit", 3 + (i % 4)], ["Bash", 1 + (i % 3)], ["Read", 2]] as [string, number][], toolErrors: i % 5 === 2 ? 1 : 0,
  }));
  let acc = 0;
  const timeline = turns.map((t) => ({ ts: t.ts, costUsd: (acc += t.costUsd) }));
  const compactions = Array.from({ length: s.compactions }, (_, i) => s.startedAt + (span * (i + 1.4)) / (s.compactions + 1));
  const byAct = new Map<string, number>();
  for (const t of turns) byAct.set(t.activity, (byAct.get(t.activity) ?? 0) + t.costUsd);
  return {
    session: s, timeline, compactions, turns: s.turns ? turns : [],
    activities: [...byAct.entries()].map(([key, costUsd]) => ({ key, costUsd, calls: 10 })).sort((a, b) => b.costUsd - a.costUsd),
    models: [{ key: s.model, costUsd: s.costUsd * 0.9, calls: s.calls - 20 }, { key: "claude-haiku-4-5", costUsd: s.costUsd * 0.1, calls: 20 }],
    tools: [
      { tool: "Edit", calls: 142, errors: 0, p50Ms: 110, p95Ms: 420 },
      { tool: "Read", calls: 118, errors: 0, p50Ms: 90, p95Ms: 300 },
      { tool: "Bash", calls: 96, errors: 9, p50Ms: 2100, p95Ms: 38_000 },
      { tool: "Grep", calls: 64, errors: 0, p50Ms: 200, p95Ms: 900 },
      { tool: "mcp__agentboard__get_summary", calls: 12, errors: 0, p50Ms: 180, p95Ms: 420 },
      { tool: "Task", calls: 6, errors: 0, p50Ms: 48_000, p95Ms: 130_000 },
      { tool: "WebFetch", calls: 3, errors: 1, p50Ms: null, p95Ms: null },
    ],
  };
}

function mockSettings() {
  return {
    language: "system", monthlyBudget: 60, dailyBudget: 5, alertAt80: true, alertAt100: true, trayShowsToday: false, memoryOnly: false, keepHistory: false,
    accent: "#f2a33a", theme: "piedra", githubUser: "octocat", githubEmails: [MOCK_NOREPLY],
    budgets: [{ kind: "agent", key: "codex", label: "Codex CLI", monthly: 5 }, { kind: "project", key: "AgentBoard", label: "AgentBoard", monthly: 40 }],
    ...JSON.parse(localStorage.getItem("mockSettings") ?? "{}"),
  };
}

/** Retraso simulado del backend con `?latency=<ms>`: el Resumen entero, el resto de comandos ¼. */
function mockLatency(): number {
  const ms = Number(new URLSearchParams(location.search).get("latency"));
  return Number.isFinite(ms) && ms > 0 ? ms : 0;
}

/** Resumen de Git de ejemplo. */
function mockGitOverview() {
  const daily = Array.from({ length: 30 }, (_, i) => ({ ts: now - (29 - i) * DAY, commits: (i * 7) % 6, costUsd: 0.5 + ((i * 13) % 9) * 0.6 }));
  return {
    gitAvailable: true, repos: 4, commits: daily.reduce((a, d) => a + d.commits, 0), commitsPerDay: 2.4,
    activeBranches: 3, mergedBranches: 5, abandonedBranches: 1, costPerCommitUsd: 1.42,
    daily,
    skipped: [{ project: "legacy", reason: "no se pudo leer el repositorio" }],
  };
}

/** Pull requests abiertas de ejemplo en dos repos; una en borrador y otra sin autor. */
function mockPullRequests(filter: { from?: number; to?: number }) {
  const pr = (project: string, owner: string, repo: string, number: number, title: string, author: string | null, hoursAgo: number, draft = false) => ({
    project, owner, repo, number, title, author, createdAt: now - hoursAgo * HOUR, updatedAt: now - Math.floor(hoursAgo / 2) * HOUR, draft,
    url: `https://github.com/${owner}/${repo}/pull/${number}`,
  });
  const all = [
    pr("AgentBoard", "RenzoRamosDEV", "AgentBoard", 181, "feat(git): listar las pull requests abiertas", "octocat", 3),
    pr("tuio-web", "tuio", "web", 512, "fix(pagos): reintento del cobro", "hubot", 30),
    pr("AgentBoard", "RenzoRamosDEV", "AgentBoard", 176, "wip: barras de desplazamiento finas", null, 200, true),
  ];
  const pulls = all.filter((p) => (filter.from === undefined || p.createdAt >= filter.from) && (filter.to === undefined || p.createdAt < filter.to));
  return { pulls, repos: 2, failures: [{ project: "infra", repo: "tuio/infra", reason: "not_found" }], authenticated: true, stale: false };
}

function mockPullRequestDetail(owner: string, repo: string, number: number) {
  const row = mockPullRequests({}).pulls.find((p) => p.owner === owner && p.repo === repo && p.number === number);
  return {
    owner, repo, number, title: row?.title ?? `#${number}`, state: "open", draft: row?.draft ?? false, author: row?.author ?? null,
    head: "feat/ejemplo", base: "main", createdAt: row?.createdAt ?? now - DAY, updatedAt: row?.updatedAt ?? now,
    labels: [{ name: "enhancement", color: "a2eeef" }],
    body: "## Qué\n\nLista las **pull requests** abiertas en la pantalla Git.\n\n- Filtra por periodo\n- Abre el detalle",
    url: `https://github.com/${owner}/${repo}/pull/${number}`,
    comments: [
      { kind: "comment", author: "octocat", createdAt: now - 2 * HOUR, body: "¿Puedes añadir *pruebas*?", path: null },
      { kind: "review", author: "hubot", createdAt: now - HOUR, body: "Este nombre no se entiende.", path: "src/screens/git/Git.tsx" },
    ],
    files: [
      { filename: "src/screens/git/Git.tsx", status: "modified", additions: 40, deletions: 52, patch: "@@ -1,3 +1,3 @@\n-import { DataTable } from \"../../components/table\";\n+import { PullRequests } from \"./PullRequests\";\n context", truncated: false },
      { filename: "docs/screenshots/git.png", status: "added", additions: 0, deletions: 0, patch: null, truncated: false },
    ],
    filesTruncated: false, fetchedAt: now, stale: false,
  };
}

const MOCK_NOREPLY = "583231+octocat@users.noreply.github.com";
const mockAccount = () => ({ login: "octocat", emails: [MOCK_NOREPLY] });

/** Perfil de GitHub de ejemplo: 371 días hasta hoy. */
function mockGithubProfile() {
  const days = Array.from({ length: 371 }, (_, i) => {
    const d = new Date(now - (370 - i) * DAY);
    const date = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
    return { date, count: (i * 37) % 11 === 0 ? 0 : (i * 7) % 14 };
  });
  return {
    login: "octocat", name: "Lucía Ferrer", bio: "Backend en Acme. Rust, Go y demasiados agentes en paralelo.", publicRepos: 38, followers: 214,
    days, totalLastYear: days.reduce((a, d) => a + d.count, 0), currentStreak: 9, longestStreak: 34, approximate: false, fetchedAt: now - 12 * 60_000, stale: false,
    // GIF de 1×1 en el color de acento: el avatar real llega del backend como data URL.
    avatarDataUrl: "data:image/gif;base64,R0lGODlhAQABAIAAAPKjOv///ywAAAAAAQABAAACAkQBADs=",
  };
}

function mockSeriesBy(by: "agent" | "model", days: number) {
  const keys: Record<string, [string, string][]> = {
    // Gemini con coste 0 (instalado, sin precio): como en una máquina real.
    agent: [["claude-code", "Claude Code"], ["codex", "Codex CLI"], ["opencode", "OpenCode"], ["gemini", "Gemini CLI"]],
    model: [["claude-fable-5-1", "claude-fable-5-1"], ["claude-opus-5-5", "claude-opus-5-5"], ["claude-sonnet-5", "claude-sonnet-5"], ["gpt-5-codex", "gpt-5-codex"]],
  };
  const out: { ts: number; key: string; label: string; costUsd: number; calls: number; outputTokens: number }[] = [];
  for (let d = days - 1; d >= 0; d--) {
    const ts = Math.floor((now - d * DAY) / DAY) * DAY;
    (keys[by] ?? []).forEach(([key, label], i) => {
      if ((d + i) % 4 === 3) return;
      const w = 1 / (i + 1);
      out.push({ ts, key, label, costUsd: key === "gemini" ? 0 : (1 + ((d * 37) % 11) * 0.5) * w, calls: Math.round(80 * w) + (d % 3) * 5, outputTokens: Math.round(30000 * w) });
    });
  }
  return out;
}

function mockActivity() {
  return {
    activities: [
      { key: "coding", costUsd: 24.3, turns: 268, editTurns: 250, oneShot: 0.96 },
      { key: "exploration", costUsd: 14.2, turns: 31, editTurns: 0, oneShot: null },
      { key: "testing", costUsd: 9.9, turns: 30, editTurns: 0, oneShot: null },
      { key: "delegation", costUsd: 2.6, turns: 9, editTurns: 0, oneShot: null },
      { key: "conversation", costUsd: 1.2, turns: 90, editTurns: 0, oneShot: null },
      { key: "build", costUsd: 1.1, turns: 7, editTurns: 0, oneShot: null },
      { key: "feature", costUsd: 0.9, turns: 4, editTurns: 4, oneShot: 1 },
      { key: "debugging", costUsd: 0.8, turns: 6, editTurns: 6, oneShot: 0.83 },
      { key: "brainstorming", costUsd: 0.6, turns: 6, editTurns: 0, oneShot: null },
      { key: "other", costUsd: 0.4, turns: 9, editTurns: 0, oneShot: null },
    ],
    models: [{ model: "claude-opus-5-5", editTurns: 200, oneShot: 0.92 }, { model: "claude-fable-5-1", editTurns: 60, oneShot: 1 }],
  };
}

function mockActivityDaily(days: number) {
  const out = [];
  for (let i = days - 1; i >= 0; i--) {
    const ts = Math.floor((now - i * DAY) / DAY) * DAY;
    out.push({ ts, activity: "coding", costUsd: 1 + ((i * 7) % 5) * 0.5, turns: 10 });
    out.push({ ts, activity: "exploration", costUsd: 0.4 + ((i * 3) % 4) * 0.3, turns: 3 });
    out.push({ ts, activity: "testing", costUsd: 0.3 + (i % 3) * 0.3, turns: 2 });
    out.push({ ts, activity: "conversation", costUsd: 0.1, turns: 4 });
  }
  return out;
}

/** Respuestas de ejemplo de cada comando (también para los tests de pantallas). */
export function createMockHandler() {
  // `?history=<días>`: con «Todo» (sin `from`), series de ese número de días (medición con historial largo).
  const history = Math.max(0, Math.floor(Number(new URLSearchParams(location.search).get("history")) || 0));
  const longHistory = (f: { from?: number }) => history > 0 && f.from == null;
  let rebuild: RebuildStatus = { state: "idle" };
  // Fusiones de proyectos de la sesión de desarrollo: los fusionados desaparecen del listado.
  let merges: ProjectMerge[] = [];
  const unmerged = <T extends { key: string }>(rows: T[]) => rows.filter((r) => !merges.some((m) => m.from === r.key));
  const setRebuild = (s: RebuildStatus) => {
    rebuild = s;
    void emit(REBUILD_STATUS, s);
  };
  const handle = (cmd: string, args: unknown): unknown => {
    const a = args as Record<string, unknown>;
    // El Resumen en una petición: los apartados pedidos, como los comandos sueltos.
    if (cmd === "get_dashboard_snapshot") {
      const r = a.request as { filter: { from?: number }; tz: string; monthFrom: number; previous: object | null; sections: string[] };
      const q = (c: string, extra: Record<string, unknown> = {}, filter: object = r.filter) => handle(c, { filter, tz: r.tz, ...extra });
      const by = (k: string) => q("get_breakdown", { by: k });
      const days = longHistory(r.filter ?? {}) ? history : 14;
      const all: Record<string, unknown> = {
        summary: q("get_summary"),
        agents: by("agent"),
        daily: q("get_timeseries", { bucket: "day" }),
        hourly: q("get_timeseries", { bucket: "hour" }),
        dailyByAgent: mockSeriesBy("agent", days),
        dailyByModel: mockSeriesBy("model", days),
        month: q("get_timeseries", { bucket: "day" }, { ...r.filter, from: r.monthFrom, to: undefined }),
        projects: by("project"),
        models: by("model"),
        activity: mockActivity(),
        activityDaily: mockActivityDaily(days),
        tools: by("tool"),
        commands: by("command"),
        skills: by("skill"),
        mcp: by("mcp"),
        agentTypes: by("agent_type"),
        prev: r.previous
          ? {
              summary: q("get_summary", {}, r.previous),
              daily: q("get_timeseries", { bucket: "day" }, r.previous),
              projects: q("get_breakdown", { by: "project" }, r.previous),
            }
          : null,
      };
      for (const section of r.sections) {
        if (!Object.hasOwn(all, section)) throw new Error(`unknown variant \`${section}\``);
      }
      // Como el backend: omite lo que no se pide y el periodo anterior sin comparación.
      return Object.fromEntries(r.sections.filter((k) => all[k] != null).map((k) => [k, all[k]]));
    }
    // Un filtro con `to` es el periodo anterior (comparación): cifras algo distintas.
    const f = (a.filter ?? {}) as Filter;
    if (f.to != null) {
      if (cmd === "get_summary")
        return {
          costUsd: 47.4, calls: 3310, sessions: 58, inputTokens: 19000, outputTokens: 1_210_000,
          cacheRead: 160_000_000, cacheWrite: 7_100_000, cacheHit: 0.962, cacheSavingsUsd: 501.2,
          burnRateUsdH: 0, firstTs: f.from ?? null, lastTs: f.to, unpricedModels: [],
        };
      if (cmd === "get_timeseries" && a.bucket === "day") {
        const out = [];
        for (let ts = f.from ?? f.to - 30 * DAY, i = 0; ts < f.to; ts += DAY, i++)
          if (i % 4 !== 2) out.push({ ts, costUsd: 0.8 + ((i * 29) % 9) * 0.45, calls: 90, sessions: 2, inputTokens: 0, outputTokens: 0, cacheRead: 0, cacheWrite: 0 });
        return out;
      }
      if (cmd === "get_breakdown" && (a.by === "project" || a.by === "branch"))
        return [{ ...row("AgentBoard", 17.0, 700, 0, 10), key: "/w" }, { ...row("tuio-web", 19.9, 1200, 0, 9), key: "/t" }, { ...row("infra", 9.0, 650, 0, 4), key: "/i" }, row("main", 10, 400, 0, 4)];
    }
    switch (cmd) {
      case "get_summary":
        return {
          costUsd: 56.0, calls: 3792, sessions: 64, inputTokens: 21000, outputTokens: 1_450_000,
          cacheRead: 182_000_000, cacheWrite: 9_400_000, cacheHit: 0.95, cacheSavingsUsd: 612.4,
          burnRateUsdH: 2.35, firstTs: now - 42 * DAY, lastTs: now, unpricedModels: ["modelo-local"],
        };
      case "get_timeseries": {
        const pt = (ts: number, costUsd: number, calls: number) => ({
          ts, costUsd, calls, sessions: Math.max(1, Math.round(calls / 40)),
          inputTokens: calls * 120, outputTokens: calls * 350, cacheRead: calls * 9000, cacheWrite: calls * 400,
        });
        if (a.bucket === "hour") {
          const out = [];
          for (let d = 0; d < 14; d++) for (const h of [9, 10, 11, 12, 15, 16, 17, 18, 22]) {
            const ts = new Date(new Date(now - d * DAY).setHours(h, 0, 0, 0)).getTime();
            out.push(pt(ts, 0.2 + ((d * h) % 7) * 0.15, 10 + ((d + h) % 9)));
          }
          return out;
        }
        // Solo algunos días tienen actividad, como en la realidad.
        if (longHistory(f)) {
          const first = Math.floor(now / DAY) * DAY - (history - 1) * DAY;
          return Array.from({ length: history }, (_, i) => pt(first + i * DAY, 1 + ((i * 37) % 11) * 0.6, 100 + (i % 5) * 20)).filter((_, i) => i % 3 !== 1);
        }
        const days = Math.floor((now - monthStart) / DAY) + 1;
        return Array.from({ length: days }, (_, i) => pt(monthStart + i * DAY, 1 + ((i * 37) % 11) * 0.6, 100 + (i % 5) * 20)).filter((_, i) => i % 3 !== 1);
      }
      case "get_agent_groups": {
        const agents = (handle("list_agents", {}) as AgentRow[])
          .filter((agent) => !f.agents || f.agents.includes(agent.id));
        if (a.group === "hour") {
          const points = handle("get_timeseries", { ...a, bucket: "hour" }) as Point[];
          return agents.flatMap(({ id, name }) => points
            .filter((p) => p.ts >= (f.from ?? -Infinity) && p.ts < (f.to ?? Infinity))
            .map(({ ts, costUsd, calls, outputTokens }) => ({ ts, costUsd, calls, outputTokens, key: id, label: name })));
        }
        return Object.fromEntries(agents.map(({ id }) => {
          const rows = handle("get_breakdown", { filter: { ...f, agents: [id] }, by: a.group }) as BreakdownRow[];
          return [id, rows.map((r) => r.key)];
        }));
      }
      case "get_today_live": {
        const at = Number(a.at);
        const today = new Date(at).setHours(0, 0, 0, 0);
        const points = handle("get_timeseries", { filter: f, bucket: "hour" }) as Point[];
        const hourly = points.filter((p) => p.ts >= today && p.ts <= at).map(({ ts, costUsd }) => ({ ts, costUsd }));
        const session = sessions.find((s) => s.endedAt >= today && s.endedAt <= at && at - s.endedAt < 15 * 60_000
          && (!f.agents || f.agents.includes(s.agentId)) && (!f.projects || f.projects.includes(s.projectId)));
        return {
          today: hourly.reduce((sum, p) => sum + p.costUsd, 0),
          lastMinute: hourly.filter((p) => p.ts >= at - 60_000).reduce((sum, p) => sum + p.costUsd, 0),
          lastHour: points.filter((p) => p.ts >= at - 3_600_000 && p.ts <= at).reduce((sum, p) => sum + p.costUsd, 0),
          hourly,
          session: session ?? null,
        };
      }
      case "get_breakdown":
        switch (a.by) {
          case "agent": return [row("Claude Code", 51.9, 3460, 0, 58).key === "Claude Code" ? { ...row("Claude Code", 51.9, 3460, 0, 58), key: "claude-code" } : row("x", 0, 0), { ...row("Codex CLI", 4.1, 332, 0, 6), key: "codex" }, { ...row("OpenCode", 0, 84, 0, 3), key: "opencode" }];
          case "model": return models;
          // Clave = raíz del repo, como en el núcleo (y en la serie diaria por proyecto).
          case "project": return [{ ...row("AgentBoard", 22.1, 900, 0, 12), key: "/w" }, { ...row("tuio-web", 18.4, 1300, 0, 9), key: "/t" }, { ...row("infra", 9.2, 700, 0, 4), key: "/i" }, { ...row("scripts", 6.3, 890, 0, 3), key: "/s" }];
          case "branch": return [row("main", 12.0, 500, 0, 5), row("feat/dashboard", 8.1, 300, 0, 3), row("fix/ingesta", 2.0, 100, 0, 1)];
          // Importes pequeños (suman < $1), como en una máquina real.
          case "skill": return [row("claude-in-chrome", 0.15, 2), row("claude-api", 0.07, 1), row("dataviz", 0.05, 1), row("anthropic-skills:docs", 0.02, 1)];
          case "mcp": return [row("figma", 0, 23), row("claude_ai_Slack", 0, 5), row("claude_ai_Supabase", 0, 1)];
          // Cada tipo cuesta menos que su agente (Claude Code $51.90, Codex $4.10): el resto es la conversación principal.
          case "agent_type": return [
            { ...row("general-purpose", 14.6, 412), key: "claude-code:general-purpose", agent: "claude-code" },
            { ...row("code-reviewer", 4.2, 104), key: "claude-code:code-reviewer", agent: "claude-code" },
            { ...row("Explore", 2.3, 82), key: "claude-code:Explore", agent: "claude-code" },
            { ...row("worker", 1.2, 95), key: "codex:worker", agent: "codex" },
          ];
          case "tool": return [row("Bash", 0, 1204, 96), row("Read", 0, 980, 4), row("Edit", 0, 702, 21), row("Grep", 0, 410, 0), row("Write", 0, 120, 2)].map((r) => ({ ...r, costUsd: 0 }));
          case "command": return [row("git", 0, 402, 3), row("cargo", 0, 310, 44), row("npm", 0, 280, 20), row("ls", 0, 150, 0), row("rg", 0, 62, 1)].map((r) => ({ ...r, costUsd: 0 }));
        }
        return [];
      case "list_agents":
        return [
          { id: "claude-code", name: "Claude Code", logRoot: "~/.claude/projects", costUsd: 51.9, calls: 3460 },
          { id: "codex", name: "Codex CLI", logRoot: "~/.codex/sessions", costUsd: 4.1, calls: 332 },
        ];
      case "list_projects":
        return [
          { id: 1, name: "AgentBoard", cwd: "/home/u/Proyectos/AgentBoard", costUsd: 22.1, calls: 900 },
          { id: 2, name: "tuio-web", cwd: "/home/u/Proyectos/tuio-web", costUsd: 18.4, calls: 1300 },
          { id: 3, name: "infra", cwd: "/home/u/infra", costUsd: 9.2, calls: 700 },
          { id: 4, name: "scripts", cwd: "/home/u/scripts", costUsd: 6.3, calls: 890 },
        ];
      case "list_prices": {
        const base: [string, number[] | null, number][] = [
          ["modelo-local", null, 12], ["kimi-k2", null, 148], ["claude-fable-5-1", [10, 50, 0.25, 12.5, 20], 742], ["claude-opus-5-5", [4, 20, 0.2, 5, 8], 1840],
          ["claude-sonnet-5", [2, 10, 0.2, 2.5, 4], 1210], ["claude-haiku-4-5", [1, 5, 0.1, 1.25, 2], 410], ["gpt-5-codex", [1.25, 10, 0.125, 0, 0], 320],
          ["big-pickle", [0, 0, 0, 0, 0], 40], ["gemini-3-pro", [2, 12, 0.2, 0, 0], 0], ["o3", [2, 8, 0.5, 0, 0], 0],
          ["gpt-6.2-sol", [2, 10, 0.1, 2.5, 0], 96], ["gemini-3.8-flash", [0.75, 4.5, 0.075, 0, 0], 55], ["qwen3-coder", [0.3, 1.2, 0.03, 0, 0], 18],
          ["llama3.1:8b", [0, 0, 0, 0, 0], 64],
        ];
        // Modelos usados alguna vez desde OpenCode; `big-pickle` es gratuito (OpenCode Zen).
        const fromOpencode = new Set(["big-pickle", "qwen3-coder", "claude-sonnet-5"]);
        // Origen de algunos modelos (en el catálogo, local o gratuito); el resto viene de LiteLLM.
        const origins: Record<string, string> = { "gpt-6.2-sol": "snapshot", "gemini-3.8-flash": "manual", "qwen3-coder": "modelsdev", "llama3.1:8b": "local", "big-pickle": "free" };
        // Solo los modelos usados, como el backend.
        return base.filter(([, , calls]) => calls > 0).map(([model, prices, calls]) => {
          const source = prices ? (origins[model] ?? "litellm") : "missing";
          return { model, prices, source, calls, costUsd: prices && source !== "local" && source !== "free" ? calls * 0.01 : 0, opencode: fromOpencode.has(model) };
        }).sort((a, b) => Number(b.source === "missing") - Number(a.source === "missing") || b.calls - a.calls);
      }
      case "pricing_status":
        return { catalog: "cache", updatedAt: Date.now() - 3 * 3_600_000 };
      case "refresh_prices":
        return { catalog: "live", updatedAt: Date.now() };
      case "list_project_summaries":
        return unmerged(mockProjects());
      case "list_project_merges":
        return merges;
      case "merge_projects": {
        const nameOf = (key: string) => mockProjects().find((x) => x.key === key)?.name ?? key;
        const into = a.into as string;
        merges = [...merges, ...(a.from as string[]).map((from) => ({ from, fromName: nameOf(from), into, intoName: nameOf(into) }))];
        return merges;
      }
      case "separate_project":
        merges = merges.filter((m) => m.from !== a.from);
        return merges;
      case "get_project_detail": {
        const proj = mockProjects().find((x) => x.key === a.key) ?? mockProjects()[0];
        const ses = sessions.filter((x) => `/${x.project}` === proj.key);
        const detail = sessionDetail(ses[0]?.id ?? "s1");
        const days = Math.floor((now - monthStart) / DAY) + 1;
        return {
          project: proj,
          daily: Array.from({ length: days }, (_, i) => ({ ts: monthStart + i * DAY, costUsd: (proj.costUsd / days) * (0.4 + ((i * 7) % 5) * 0.3), calls: 20, sessions: 1, inputTokens: 0, outputTokens: 0, cacheRead: 0, cacheWrite: 0 })).filter((_, i) => i % 3 !== 1),
          activities: [{ key: "feature", costUsd: proj.costUsd * 0.4, turns: 20, editTurns: 18, oneShot: 0.9 }, { key: "coding", costUsd: proj.costUsd * 0.3, turns: 30, editTurns: 30, oneShot: 0.95 }, { key: "testing", costUsd: proj.costUsd * 0.2, turns: 8, editTurns: 0, oneShot: null }, { key: "exploration", costUsd: proj.costUsd * 0.1, turns: 6, editTurns: 0, oneShot: null }],
          models: detail.models.map((m) => ({ ...row(m.key, m.costUsd, m.calls), key: m.key })),
          branches: [...new Set(ses.map((x) => x.branch))].map((b, i) => row(b, proj.costUsd / (i + 2), 100 - i * 20)),
          tools: detail.tools,
          sessionsWithCompactions: ses.filter((x) => x.compactions > 0).length,
        };
      }
      case "list_sessions": {
        // Como el backend: del proyecto pedido, ordenadas por la columna y por páginas.
        const page = (a.page ?? {}) as { limit?: number; offset?: number; sort?: string; desc?: boolean };
        const key = a.projectKey as string | undefined;
        const rows = sessions.filter((x) => key == null || `/${x.project}` === key);
        const value: Record<string, (x: (typeof sessions)[number]) => number | string> = {
          agent: (x) => x.agentName, branch: (x) => x.branch ?? "", model: (x) => x.model ?? "", duration: (x) => x.endedAt - x.startedAt,
          turns: (x) => x.turns, compactions: (x) => x.compactions, cost: (x) => x.costUsd,
        };
        const by = value[page.sort ?? ""] ?? ((x) => x.startedAt);
        const sign = page.desc === false ? 1 : -1;
        rows.sort((x, y) => sign * (by(x) < by(y) ? -1 : by(x) > by(y) ? 1 : 0) || x.id.localeCompare(y.id));
        const offset = page.offset ?? 0;
        return { rows: rows.slice(offset, offset + Math.min(page.limit ?? 50, 500)), total: rows.length, offset };
      }
      case "get_session_detail": {
        const d = sessionDetail(String(a.id));
        const k = Math.min(3, d.compactions.length);
        const cut = d.compactions[k - 1];
        const avg = (xs: { costUsd: number }[]) => xs.reduce((acc, x) => acc + x.costUsd, 0) / xs.length;
        const before = d.turns.filter((x) => x.ts < cut);
        const after = d.turns.filter((x) => x.ts >= cut);
        return {
          session: d.session,
          timeline: { ts: d.timeline.map((p) => p.ts), cost: d.timeline.map((p) => p.costUsd) },
          compactions: d.compactions,
          turnsTotal: d.turns.length,
          afterCompaction: k && before.length && after.length ? { k, ratio: avg(before) > 0 ? avg(after) / avg(before) : null } : null,
          activities: d.activities,
          models: d.models,
          tools: d.tools,
        };
      }
      case "list_session_turns": {
        const turns = sessionDetail(String(a.id)).turns;
        const page = (a.page ?? {}) as { limit?: number; offset?: number };
        const offset = page.offset ?? 0;
        return { rows: turns.slice(offset, offset + (page.limit ?? 30)), total: turns.length, offset };
      }
      case "get_data_info":
        return { firstTs: now - 42 * DAY, calls: 3792, watchedFiles: 212, lastScan: now - 60_000 };
      case "get_git_overview":
        return mockGitOverview();
      case "get_pull_requests":
        return mockPullRequests((a.filter ?? {}) as { from?: number; to?: number });
      case "get_pull_request_detail":
        return mockPullRequestDetail(String(a.owner), String(a.repo), Number(a.number));
      case "get_github_profile":
        return mockGithubProfile();
      case "github_account":
        return mockAccount();
      case "github_login_start":
        return { userCode: "WDJB-MJHT", verificationUri: "https://github.com/login/device", expiresAt: Date.now() + 900_000 };
      case "github_login_wait":
        return mockAccount();
      case "github_login_cancel":
      case "github_open":
        return null;
      case "github_logout":
        return { revokeUrl: "https://github.com/settings/connections/applications/Ov23libfMjeskbWAXMVm" };
      case "get_settings":
        return mockSettings();
      case "set_settings": {
        const patch = { ...(a.settings as Record<string, unknown>) };
        delete patch.githubUser;
        delete patch.githubEmails;
        delete patch.githubToken;
        const saved = { ...mockSettings(), ...patch };
        localStorage.setItem("mockSettings", JSON.stringify(saved));
        return saved;
      }
      case "export_settings_file":
        return downloadInBrowser(EXPORT_FILE_NAME, a.contents as string);
      case "rebuild_status":
        return rebuild;
      case "sources_status":
        return mockSourcesStatus();
      case "rescan_sources":
        // Como el backend: el estado nuevo llega al terminar el escaneo completo.
        setTimeout(() => {
          sourcesScan = Date.now();
          void emit("sources://status", mockSourcesStatus());
        }, 800);
        return null;
      case "rebuild_cache":
        // Como el backend: una sola a la vez; avisa de que pudo cambiar todo y la relectura
        // termina un poco después con `ingest://done` y el estado «terminada».
        if (rebuild.state === "running") return null;
        setRebuild({ state: "running" });
        setTimeout(() => void emit("data:changed", { generation: ++generation, agents: [], days: [] }), 400);
        setTimeout(() => {
          void emit("ingest://done", { files: 212, lines: 0, records: 0, errors: 0, full: true });
          setRebuild({ state: "done" });
        }, 800);
        return null;
    }
    console.warn("mock sin implementar:", cmd, args);
    return null;
  };
  return handle;
}

const EXPORT_FILE_NAME = "agentboard-settings.json";

/** Sin el diálogo nativo de guardar, el navegador descarga el archivo con su nombre propuesto. */
function downloadInBrowser(name: string, contents: string): string {
  const url = URL.createObjectURL(new Blob([contents], { type: "application/json" }));
  const link = Object.assign(document.createElement("a"), { href: url, download: name });
  link.click();
  URL.revokeObjectURL(url);
  return name;
}

export function installMocks() {
  const latency = mockLatency();
  const handle = createMockHandler();
  const delayed = latency
    ? async (cmd: string, args: unknown) => {
        const out = handle(cmd, args);
        await new Promise((r) => setTimeout(r, cmd === "get_dashboard_snapshot" ? latency : latency / 4));
        return out;
      }
    : handle;
  mockIPC(delayed, { shouldMockEvents: true });
  // El arnés de medición emite sus propios avisos: sin relecturas simuladas que lo enturbien.
  if (new URLSearchParams(location.search).get("perf") === "1") return;
  // Relecturas simuladas del vigilante: un aviso de datos cambiados de vez en cuando.
  setInterval(() => {
    const d = new Date();
    const day = d.getFullYear() * 10_000 + (d.getMonth() + 1) * 100 + d.getDate();
    void emit("data:changed", { generation: ++generation, agents: ["claude-code"], days: [day] });
  }, 20_000);
}

/** Fin del último escaneo completo simulado. */
let sourcesScan = now - 60_000;

function mockSourcesStatus() {
  const source = (id: string, name: string, health: string, files: number, errors = 0, unreadable = 0, lastError: string | null = null) => ({
    id, name, health, lastScan: sourcesScan, files, errors, unreadable, lastError,
  });
  return {
    sources: [
      source("claude-code", "Claude Code", "ok", 184),
      source("codex", "Codex CLI", "ok", 21),
      source("opencode", "OpenCode", "warning", 1, 1, 0, "database"),
      source("gemini", "Gemini CLI", "empty", 0),
      source("cursor", "Cursor", "warning", 6, 0, 1),
      source("muse-code", "Muse Code", "empty", 0),
    ],
    watcher: { state: "active" },
  };
}

/** Generación de datos simulada de `data:changed`. */
let generation = 0;

/**
 * Sonda de maquetación (solo dev, con `?probe=1`): busca elementos que desbordan en
 * horizontal sin ser scroll a propósito y pinta una chapa con el resultado, visible
 * también en las capturas. Verde = nada roto; rojo = lista de clases culpables.
 */
export function installOverflowProbe() {
  // Los errores también delatan una vista rota en las capturas.
  window.addEventListener("error", (e) => console.log("[probe-error]", String(e.message)));
  window.addEventListener("unhandledrejection", (e) => console.log("[probe-reject]", String(e.reason)));
  const badge = document.createElement("div");
  badge.id = "probe-badge";
  badge.style.cssText =
    "position:fixed;left:8px;bottom:8px;z-index:9999;font:11px monospace;padding:4px 8px;border-radius:6px;color:#fff;max-width:70vw;pointer-events:none;white-space:pre-wrap";
  document.body.appendChild(badge);
  const scrollable = (el: Element | null): boolean => {
    for (; el && el !== document.body; el = el.parentElement) {
      const o = getComputedStyle(el).overflowX;
      if (o === "auto" || o === "scroll") return true;
    }
    return false;
  };
  const mark = () => {
    const vw = document.documentElement.clientWidth;
    const bad = new Set<string>();
    const name = (el: Element) => (typeof el.className === "string" && el.className ? el.className.split(" ")[0] : el.tagName.toLowerCase());
    document.querySelectorAll("body *").forEach((el) => {
      if (el.id === "probe-badge") return;
      const cs = getComputedStyle(el);
      if (cs.display === "none" || cs.position === "fixed") return;
      // Contenido recortado de verdad (overflow hidden/clip) sin puntos suspensivos: datos perdidos.
      if (el.scrollWidth - el.clientWidth > 2 && /(hidden|clip)/.test(cs.overflowX) && cs.textOverflow !== "ellipsis") bad.add(name(el));
      // Se sale del ancho de la ventana (y no está dentro de un scroll a propósito).
      const r = el.getBoundingClientRect();
      if (r.right > vw + 2 && r.width > 0 && !scrollable(el)) bad.add("↦" + name(el));
    });
    const list = [...bad].slice(0, 6).join(" · ");
    badge.textContent = bad.size ? `DESBORDA (${bad.size}): ${list}` : `OK ${vw}px`;
    badge.style.background = bad.size ? "#c43434" : "#16813f";
  };
  // Marca enseguida y a menudo: las capturas headless pueden llegar muy pronto.
  mark();
  setInterval(mark, 200);
}
