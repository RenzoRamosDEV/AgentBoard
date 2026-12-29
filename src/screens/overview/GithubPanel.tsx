import { useMemo } from "react";
import { api, type GithubErrorCode, type GithubProfile } from "../../lib/api";
import { agoParts } from "../../lib/ago";
import { fmt } from "../../lib/format";
import { getLang, t } from "../../lib/i18n";
import { identicon } from "../../lib/identicon";
import { NOT_LIVE, retryQuery, useQuery } from "../../lib/query";
import { EmptyState, ErrorState, Skeleton } from "../../components/Card";
import { ContributionCalendar } from "../../components/charts";
import { yearTotal } from "../../lib/calendar";
import { GithubMark } from "../../components/GithubMark";
import { useGithubAccount } from "../../lib/githubAccount";

const CODES: GithubErrorCode[] = ["offline", "not_found", "unauthorized", "rate_limited"];
export const errorCode = (error: string): GithubErrorCode | null => CODES.find((c) => error.includes(c)) ?? null;

const ago = (ts: number) => {
  const { unit, n } = agoParts(Date.now() - ts);
  return t(unit === "s" ? "hace {n} s" : unit === "min" ? "hace {n} min" : "hace {n} h", { n });
};

export function errorText(code: GithubErrorCode | null, user: string, raw: string): string {
  switch (code) {
    case "offline":
      return t("Sin conexión con GitHub");
    case "not_found":
      return t("No existe el usuario @{usuario} en GitHub", { usuario: user });
    case "unauthorized":
      return t("GitHub ha rechazado la conexión. Vuelve a conectar tu cuenta.");
    case "rate_limited":
      return t("GitHub ha limitado las peticiones. Vuelve a intentarlo más tarde.");
    default:
      return raw;
  }
}

export function Identicon({ login }: { login: string }) {
  const cells = identicon(login);
  return (
    <svg className="identicon" viewBox="0 0 5 5" width="48" height="48" aria-hidden>
      {cells.flatMap((row, r) => row.map((on, c) => (on ? <rect key={`${r}-${c}`} x={c} y={r} width="1" height="1" /> : null)))}
    </svg>
  );
}

const synced = (p: GithubProfile) => (p.stale ? t("Sin conexión · actualizado {ago}", { ago: ago(p.fetchedAt) }) : t("Sincronizado {ago}", { ago: ago(p.fetchedAt) }));

const days = (n: number) => t(n === 1 ? "1 día" : "{n} días", { n: fmt.int(n) });

function Profile({ p }: { p: GithubProfile }) {
  const today = useMemo(() => new Date(), []);
  const stats: [string, string][] = [
    [t("Repos públicos"), fmt.int(p.publicRepos)],
    [t("Seguidores"), fmt.compact(p.followers)],
    [p.approximate ? t("Contribuciones (aprox.)") : t("Contribuciones"), fmt.int(yearTotal(p.days, today))],
    [t("Racha actual"), days(p.currentStreak)],
    [t("Racha máxima"), days(p.longestStreak)],
  ];
  return (
    <div className="gh-body">
      <div className="gh-who">
        <div className="gh-id">
          {p.avatarDataUrl ? <img className="gh-avatar" src={p.avatarDataUrl} alt={p.login} width={64} height={64} /> : <Identicon login={p.login} />}
          <div className="gh-names">
            {p.name && <div className="gh-name">{p.name}</div>}
            <div className="mono muted">@{p.login}</div>
          </div>
        </div>
        {p.bio && <p className="gh-bio">{p.bio}</p>}
      </div>
      <dl className="gh-stats">
        {stats.map(([k, v]) => (
          <div key={k} className="gh-stat">
            <dt className="kpi-label">{k}</dt>
            <dd className="kpi-value">{v}</dd>
          </div>
        ))}
      </dl>
      <div className="gh-cal">
        <div className="gh-cal-head">
          <span className="card-subtitle">{today.getFullYear()}</span>
        </div>
        <ContributionCalendar days={p.days} today={today} lang={getLang()} />
      </div>
    </div>
  );
}

/** Perfil de la cuenta conectada: `login` vacío no lo pide (sin cuenta). Comparte caché con Ajustes. */
export const useGithubProfile = (login: string) => useQuery<GithubProfile | null>("get_github_profile", login, () => (login ? api.githubProfile() : Promise.resolve(null)), NOT_LIVE);

/** Perfil público y contribuciones de la cuenta de GitHub conectada. */
export function GithubPanel({ openSettings }: { openSettings: (section: string) => void }) {
  const account = useGithubAccount();
  const user = account.data?.login ?? "";
  const q = useGithubProfile(user);
  const toSettings = () => openSettings("github");
  const connect = (
    <EmptyState title={t("Conecta GitHub")} text={t("Verás tus contribuciones junto al gasto en IA.")} action={{ label: t("Conectar GitHub"), onClick: toSettings, icon: <GithubMark /> }} />
  );
  let body;
  if (account.data === undefined && !account.error) body = <Skeleton height={180} />;
  else if (!user) body = connect;
  else if (q.error && !q.data) {
    const code = errorCode(q.error);
    const text = errorText(code, user, q.error);
    body =
      code === "offline" ? (
        <ErrorState message={text} retry={() => retryQuery("get_github_profile", user)} />
      ) : (
        <EmptyState title={text} text="" action={code === "unauthorized" ? { label: t("Ir a Ajustes"), onClick: toSettings } : undefined} />
      );
  } else if (q.data === undefined) body = <Skeleton height={180} />;
  else body = q.data ? <Profile p={q.data} /> : connect;
  return (
    <aside className="gh-panel card" aria-labelledby="gh-panel-title">
      <header className="card-head gh-head">
        <div className="gh-title">
          <GithubMark />
          <h2 id="gh-panel-title" className="card-title">
            GitHub
          </h2>
        </div>
        {user && q.data && <span className="faint">{synced(q.data)}</span>}
      </header>
      {body}
    </aside>
  );
}
