import { invoke } from "@tauri-apps/api/core";
import type { ThemeId } from "./accent";

/** Filtro común; campos vacíos = vista general. Fechas en epoch ms UTC. */
export interface Filter {
  from?: number;
  to?: number;
  agents?: string[];
  projects?: number[];
}

export interface Summary {
  costUsd: number;
  calls: number;
  sessions: number;
  inputTokens: number;
  outputTokens: number;
  cacheRead: number;
  cacheWrite: number;
  cacheHit: number;
  cacheSavingsUsd: number;
  burnRateUsdH: number;
  firstTs: number | null;
  lastTs: number | null;
  unpricedModels: string[];
}

export interface Point {
  ts: number;
  costUsd: number;
  calls: number;
  sessions: number;
  inputTokens: number;
  outputTokens: number;
  cacheRead: number;
  cacheWrite: number;
}

export interface SeriesPoint {
  ts: number;
  key: string;
  label: string;
  costUsd: number;
  calls: number;
  outputTokens: number;
}

export interface TodayLiveData {
  today: number;
  lastMinute: number;
  lastHour: number;
  hourly: { ts: number; costUsd: number }[];
  session: Pick<SessionRow, "id" | "agentId" | "agentName" | "project" | "branch" | "startedAt" | "endedAt" | "model" | "costUsd"> | null;
}

export interface BreakdownRow {
  key: string;
  label: string;
  costUsd: number;
  calls: number;
  errors: number;
  cacheHit: number;
  hasPrice: boolean;
  sessions: number;
  overheadTokens: number;
  /** Agente de la fila, en desgloses que mezclan agentes (tipos de subagente). */
  agent?: string;
  /** Solo en el desglose de skills: si la fila es una skill o un subagente. */
  kind?: "skill" | "subagent";
}

export type BreakdownBy = "agent" | "project" | "branch" | "model" | "tool" | "command" | "skill" | "mcp" | "agent_type";

export interface ActivityRow {
  key: string;
  costUsd: number;
  turns: number;
  editTurns: number;
  oneShot: number | null;
}

export interface ActivityReport {
  activities: ActivityRow[];
  models: { model: string; editTurns: number; oneShot: number | null }[];
}

export interface ActivityDay {
  ts: number;
  activity: string;
  costUsd: number;
  turns: number;
}

export interface AgentRow {
  id: string;
  name: string;
  logRoot: string;
  costUsd: number;
  calls: number;
}

export interface ProjectRow {
  id: number;
  name: string;
  cwd: string;
  costUsd: number;
  calls: number;
}

/**
 * Aviso `data:changed` del backend (como mucho uno por segundo): solo la generación de datos y lo
 * que cambió, nunca filas. Listas vacías: puede haber cambiado todo (precios, limpieza,
 * reconstrucción). `days` son días `YYYYMMDD` en la zona horaria de la caché (la del sistema), que
 * puede no ser la de la interfaz; por ahora la interfaz refresca todo con cada aviso.
 */
export interface DataChanged {
  generation: number;
  agents: string[];
  days: number[];
}

/** Estado de la reconstrucción de la caché; cada cambio llega también con `REBUILD_STATUS`. */
export type RebuildStatus = { state: "idle" | "running" | "done" } | { state: "failed"; error: string };

/** Aviso del backend con el `RebuildStatus` nuevo. */
export const REBUILD_STATUS = "rebuild://status";

export interface DataInfo {
  firstTs: number | null;
  calls: number;
  watchedFiles: number;
  lastScan: number | null;
}

/** Tipo genérico de un error de lectura (sin su mensaje, que podría llevar rutas). */
export type ErrorKind = "notFound" | "permissionDenied" | "invalidData" | "database" | "io" | "other";

/** Estado de una fuente de datos tras el último escaneo completo. */
export interface SourceHealth {
  id: string;
  name: string;
  health: "pending" | "ok" | "warning" | "empty";
  lastScan: number | null;
  files: number;
  errors: number;
  unreadable: number;
  lastError: ErrorKind | null;
}

export interface SourcesStatus {
  sources: SourceHealth[];
  watcher: { state: "starting" | "active" | "stopped" } | { state: "failed"; error: ErrorKind };
}

export interface SessionRow {
  id: string;
  agentId: string;
  agentName: string;
  projectId: number | null;
  project: string | null;
  branch: string | null;
  startedAt: number;
  endedAt: number;
  model: string | null;
  costUsd: number;
  calls: number;
  cacheHit: number;
  inputTokens: number;
  outputTokens: number;
  hasPrice: boolean;
  turns: number;
  compactions: number;
  toolCalls: number;
  toolErrors: number;
  subagentCalls: number;
  isSubagent: boolean;
  /** Raíz del repo del proyecto; `null` sin proyecto. */
  projectKey: string | null;
}

export interface ProjectSummary {
  /** Raíz del repo; "" para las sesiones sin proyecto. */
  key: string;
  projectId: number | null;
  name: string;
  path: string | null;
  agents: { id: string; name: string }[];
  branches: string[];
  model: string | null;
  sessions: number;
  activeMs: number;
  turns: number;
  compactions: number;
  toolCalls: number;
  toolErrors: number;
  subagentCalls: number;
  costUsd: number;
  calls: number;
  cacheHit: number;
  hasPrice: boolean;
  firstTs: number;
  lastTs: number;
}

/** Proyecto (raíz de su repo) que cuenta como parte de otro, el principal. */
export interface ProjectMerge {
  from: string;
  fromName: string;
  into: string;
  intoName: string;
}

/** Detalle de proyecto sin sus sesiones (se piden por páginas con `sessions`). */
export interface ProjectDetail {
  project: ProjectSummary;
  daily: Point[];
  activities: ActivityRow[];
  models: BreakdownRow[];
  branches: BreakdownRow[];
  tools: ToolStat[];
  /** Sesiones del periodo con alguna compactación, sobre todas las del proyecto. */
  sessionsWithCompactions: number;
}

/** Columnas por las que el servidor ordena las sesiones. */
export type SessionSort = "started" | "agent" | "branch" | "model" | "duration" | "turns" | "compactions" | "cost";

/** Página pedida: como mucho 500 filas (50 por defecto), más recientes primero por defecto. */
export interface PageRequest {
  limit?: number;
  offset?: number;
  sort?: SessionSort;
  desc?: boolean;
}

/** Una página de una lista del servidor, con el total de la lista. */
export interface Page<T> {
  rows: T[];
  total: number;
  offset: number;
}

export interface TurnRow {
  n: number;
  id: string;
  ts: number;
  activity: string;
  costUsd: number;
  calls: number;
  inputTokens: number;
  outputTokens: number;
  tools: [string, number][];
  toolErrors: number;
}

export interface ToolStat {
  tool: string;
  calls: number;
  errors: number;
  p50Ms: number | null;
  p95Ms: number | null;
}

export interface KeyCost {
  key: string;
  costUsd: number;
  calls: number;
}

/** Coste por turno tras la compactación `k` frente al de antes (`ratio` nulo si antes era 0). */
export interface AfterCompaction {
  k: number;
  ratio: number | null;
}

/** Detalle de sesión sin sus turnos (se piden por páginas con `sessionTurns`). */
export interface SessionDetail {
  session: SessionRow;
  /** Coste acumulado llamada a llamada, en columnas. */
  timeline: { ts: number[]; cost: number[] };
  compactions: number[];
  turnsTotal: number;
  afterCompaction: AfterCompaction | null;
  activities: KeyCost[];
  models: KeyCost[];
  tools: ToolStat[];
}

export type Language = "system" | "es" | "en" | "pt" | "fr";

export interface ScopedBudget {
  kind: "project" | "agent";
  /** Raíz del repo (proyecto) o id del agente. */
  key: string;
  label: string;
  monthly: number;
}

export interface Settings {
  language: Language;
  monthlyBudget: number | null;
  dailyBudget: number | null;
  budgets: ScopedBudget[];
  alertAt80: boolean;
  alertAt100: boolean;
  trayShowsToday: boolean;
  /** Sin caché en disco: al abrir la app se vuelven a leer todos los logs. */
  memoryOnly: boolean;
  /** Conservar lo leído de logs que luego se borran; «Reconstruir caché» lo pierde. */
  keepHistory: boolean;
  /** Color de acento `#RRGGBB` elegido (no el ajustado a contraste), o `"rainbow"` para recorrer el círculo cromático. */
  accent: string;
  /** Tema de la interfaz: `piedra` en instalaciones nuevas; `oscuro` en las de antes de los temas. */
  theme: ThemeId;
  /** Login de la cuenta de GitHub conectada; solo lo cambian los comandos de la cuenta. */
  githubUser: string | null;
  /** Emails verificados y noreply de la cuenta: identifican los commits propios. */
  githubEmails: string[];
}

export type SettingsPatch = Partial<Omit<Settings, "githubUser" | "githubEmails">>;

/** Cuenta de GitHub conectada. */
export interface GithubAccount {
  login: string;
  emails: string[];
}

/** Código del inicio de sesión con GitHub (Device Flow); `expiresAt` en epoch ms. */
export interface DeviceCode {
  userCode: string;
  verificationUri: string;
  expiresAt: number;
}

/** Errores del inicio de sesión y de la cuenta. */
export type LoginErrorCode = "expired" | "denied" | "offline" | "cancelled" | "unauthorized" | "keychain" | "unexpected";

export interface GitDay {
  ts: number;
  commits: number;
  costUsd: number;
}

export interface GitOverview {
  gitAvailable: boolean;
  repos: number;
  commits: number;
  commitsPerDay: number;
  activeBranches: number;
  mergedBranches: number;
  abandonedBranches: number;
  costPerCommitUsd: number | null;
  daily: GitDay[];
  skipped: { project: string; reason: string }[];
  /** Proyectos cuyos repos quedaron sin leer al agotarse el tiempo del informe. */
  unread?: string[];
}

/** Pull request abierta de un repo de GitHub de los proyectos; fechas en epoch ms. */
export interface PullRequestRow {
  project: string;
  owner: string;
  repo: string;
  number: number;
  title: string;
  author: string | null;
  createdAt: number;
  updatedAt: number;
  draft: boolean;
  url: string;
}

/** `reason`: `not_found`, `unauthorized`, `rate_limited`, `offline` o un mensaje. */
export interface PullRequestFailure {
  project: string;
  repo: string;
  reason: string;
}

export interface PullRequestList {
  pulls: PullRequestRow[];
  /** Repos de GitHub distintos consultados. */
  repos: number;
  failures: PullRequestFailure[];
  authenticated: boolean;
  /** Copia anterior porque GitHub no respondió. */
  stale: boolean;
}

/** La vista de detalle de una pull request. */
export interface PullRef {
  owner: string;
  repo: string;
  number: number;
  title: string;
}

export interface PullComment {
  kind: "comment" | "review";
  author: string | null;
  createdAt: number;
  body: string;
  /** Archivo de un comentario de revisión. */
  path: string | null;
}

export interface PullFile {
  filename: string;
  status: string;
  additions: number;
  deletions: number;
  /** `null` en binarios o diffs que GitHub no devuelve. */
  patch: string | null;
  truncated: boolean;
}

export interface PullRequestDetail {
  owner: string;
  repo: string;
  number: number;
  title: string;
  state: "open" | "closed" | "merged" | string;
  draft: boolean;
  author: string | null;
  head: string;
  base: string;
  createdAt: number;
  updatedAt: number;
  labels: { name: string; color: string }[];
  body: string | null;
  url: string;
  comments: PullComment[];
  files: PullFile[];
  /** Hay más archivos de los que GitHub devuelve. */
  filesTruncated: boolean;
  fetchedAt: number;
  stale: boolean;
}

export interface ContributionDay {
  /** `AAAA-MM-DD`. */
  date: string;
  count: number;
}

export interface GithubProfile {
  login: string;
  name: string | null;
  bio: string | null;
  publicRepos: number;
  followers: number;
  days: ContributionDay[];
  totalLastYear: number;
  currentStreak: number;
  longestStreak: number;
  approximate: boolean;
  fetchedAt: number;
  stale: boolean;
  /** `data:image/…;base64,…`; `null` si no se pudo descargar (se dibuja el identicon). */
  avatarDataUrl: string | null;
}

export type GithubErrorCode = "offline" | "not_found" | "unauthorized" | "rate_limited";

/** Origen de un precio: su entrada en el catálogo, coste del agente o sin precio. */
export type PriceSource = "litellm" | "snapshot" | "manual" | "modelsdev" | "local" | "free" | "reported" | "missing";

/** Catálogo de precios vigente: descargado en esta sesión, leído de la caché o el integrado. */
export interface PricingStatus {
  catalog: "live" | "cache" | "snapshot";
  /** Epoch ms de la descarga o de la generación del integrado. */
  updatedAt: number;
}

export interface PriceRow {
  model: string;
  /** Entrada, salida, lectura de caché, escritura 5 min y 1 h (USD por millón). */
  prices: [number, number, number, number, number] | null;
  source: PriceSource;
  calls: number;
  costUsd: number;
  /** Usado alguna vez desde OpenCode, dentro o fuera del filtro. */
  opencode: boolean;
}

/** Zona horaria IANA del navegador: el backend agrupa cada fecha con sus reglas históricas. */
export const tzName = () => {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";
  } catch {
    return "UTC";
  }
};

export const api = {
  summary: (filter: Filter) => invoke<Summary>("get_summary", { filter }),
  timeseries: (filter: Filter, bucket: "day" | "hour") =>
    invoke<Point[]>("get_timeseries", { filter, bucket, tz: tzName() }),
  hourlyByAgent: (filter: Filter) =>
    invoke<SeriesPoint[]>("get_agent_groups", { filter, group: "hour", tz: tzName() }),
  categoriesByAgent: (filter: Filter, group: "tool" | "model") =>
    invoke<Record<string, string[]>>("get_agent_groups", { filter, group }),
  todayLive: (filter: Filter, at: number) =>
    invoke<TodayLiveData>("get_today_live", { filter, at, tz: tzName() }),
  breakdown: (filter: Filter, by: BreakdownBy) => invoke<BreakdownRow[]>("get_breakdown", { filter, by }),
  agents: (filter: Filter) => invoke<AgentRow[]>("list_agents", { filter }),
  projects: (filter: Filter) => invoke<ProjectRow[]>("list_projects", { filter }),
  prices: (filter: Filter) => invoke<PriceRow[]>("list_prices", { filter }),
  pricingStatus: () => invoke<PricingStatus>("pricing_status"),
  refreshPrices: () => invoke<PricingStatus>("refresh_prices"),
  sessions: (filter: Filter, page?: PageRequest, projectKey?: string) =>
    invoke<Page<SessionRow>>("list_sessions", { filter, page, projectKey }),
  sessionTurns: (id: string, page?: { limit?: number; offset?: number }) => invoke<Page<TurnRow>>("list_session_turns", { id, page }),
  projectSummaries: (filter: Filter) => invoke<ProjectSummary[]>("list_project_summaries", { filter }),
  projectDetail: (key: string, filter: Filter) => invoke<ProjectDetail>("get_project_detail", { key, filter, tz: tzName() }),
  sessionDetail: (id: string) => invoke<SessionDetail>("get_session_detail", { id }),
  dataInfo: () => invoke<DataInfo>("get_data_info"),
  settings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: SettingsPatch) => invoke<Settings>("set_settings", { settings }),
  /** Guarda la copia de ajustes en la carpeta de descargas; devuelve la ruta del archivo. */
  exportSettingsFile: (contents: string) => invoke<string | null>("export_settings_file", { contents }),
  sourcesStatus: () => invoke<SourcesStatus>("sources_status"),
  /** Escaneo completo de las fuentes (sin vaciar la caché); al terminar llega `sources://status`. */
  rescanSources: () => invoke<void>("rescan_sources"),
  /** Vacía la caché y relee todos los logs; si ya hay una reconstrucción en curso no lanza otra. */
  rebuildCache: () => invoke<void>("rebuild_cache"),
  rebuildStatus: () => invoke<RebuildStatus>("rebuild_status"),
  projectMerges: () => invoke<ProjectMerge[]>("list_project_merges"),
  /** Fusiona `from` en `into` (raíces de repo); responde cuando los datos ya lo reflejan. */
  mergeProjects: (into: string, from: string[]) => invoke<ProjectMerge[]>("merge_projects", { into, from }),
  separateProject: (from: string) => invoke<ProjectMerge[]>("separate_project", { from }),
  gitOverview: (filter: Filter) => invoke<GitOverview>("get_git_overview", { filter, tz: tzName() }),
  /** `null` = sin cuenta de GitHub. */
  githubProfile: (force = false) => invoke<GithubProfile | null>("get_github_profile", { force }),
  /** Pide un código de dispositivo; cancela cualquier inicio anterior. */
  githubLoginStart: () => invoke<DeviceCode>("github_login_start"),
  /** Espera a que el usuario autorice; falla con un `LoginErrorCode`. */
  githubLoginWait: () => invoke<GithubAccount>("github_login_wait"),
  githubLoginCancel: () => invoke<void>("github_login_cancel"),
  /** `null` = sin cuenta conectada. */
  githubAccount: () => invoke<GithubAccount | null>("github_account"),
  githubLogout: () => invoke<{ revokeUrl: string }>("github_logout"),
  /** Abre en el navegador del sistema la verificación o la revocación de la app. */
  githubOpen: (target: "device" | "revoke") => invoke<void>("github_open", { target }),
  /** Pull requests abiertas de los repos de GitHub de los proyectos del filtro, por fecha de creación. */
  pullRequests: (filter: Filter, force = false) => invoke<PullRequestList>("get_pull_requests", { filter, force }),
  pullRequestDetail: (owner: string, repo: string, number: number, force = false) =>
    invoke<PullRequestDetail>("get_pull_request_detail", { owner, repo, number, force }),
  /** Abre la pull request en github.com, donde se mergea. */
  openPullRequest: (owner: string, repo: string, number: number) => invoke<void>("github_open", { target: `pull:${owner}/${repo}/${number}` }),
};
