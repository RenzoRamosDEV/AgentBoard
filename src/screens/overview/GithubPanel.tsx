import { useMemo, useState } from "react";
import { api, type GithubErrorCode, type GithubProfile } from "../../lib/api";
import { agoParts } from "../../lib/ago";
import { fmt } from "../../lib/format";
import { getLang, t } from "../../lib/i18n";
import { identicon } from "../../lib/identicon";
import { retryQuery, useQuery } from "../../lib/query";
import { Card, EmptyState, ErrorState, Skeleton } from "../../components/Card";
import { Dialog } from "../../components/controls";
import { ContributionCalendar } from "../../components/charts";

const CODES: GithubErrorCode[] = ["offline", "not_found", "unauthorized", "rate_limited"];
export const errorCode = (error: string): GithubErrorCode | null => CODES.find((c) => error.includes(c)) ?? null;

const ago = (ts: number) => {
  const { unit, n } = agoParts(Date.now() - ts);
  return t(unit === "s" ? "hace {n} s" : unit === "min" ? "hace {n} min" : "hace {n} h", { n });
};

function errorText(code: GithubErrorCode | null, user: string, raw: string): string {
  switch (code) {
    case "offline":
      return t("Sin conexión con GitHub");
    case "not_found":
      return t("No existe el usuario @{usuario} en GitHub", { usuario: user });
    case "unauthorized":
      return t("El token de GitHub no es válido");
    case "rate_limited":
      return t("GitHub ha limitado las peticiones. Vuelve a intentarlo más tarde.");
    default:
      return raw;
  }
}

function Identicon({ login }: { login: string }) {
  const cells = identicon(login);
  return (
    <svg className="identicon" viewBox="0 0 5 5" width="48" height="48" aria-hidden>
      {cells.flatMap((row, r) => row.map((on, c) => (on ? <rect key={`${r}-${c}`} x={c} y={r} width="1" height="1" /> : null)))}
    </svg>
  );
}

const days = (n: number) => t(n === 1 ? "1 día" : "{n} días", { n: fmt.int(n) });

function Profile({ p }: { p: GithubProfile }) {
  const [year, setYear] = useState(false);
  const today = useMemo(() => new Date(), []);
  const stats: [string, string][] = [
    [t("Repos públicos"), fmt.int(p.publicRepos)],
    [t("Seguidores"), fmt.compact(p.followers)],
    [p.approximate ? t("Contribuciones (aprox.)") : t("Contribuciones"), fmt.int(p.totalLastYear)],
    [t("Racha actual"), days(p.currentStreak)],
    [t("Racha máxima"), days(p.longestStreak)],
  ];
  return (
    <>
      <div className="gh-id">
        {p.avatarDataUrl ? <img className="gh-avatar" src={p.avatarDataUrl} alt={p.login} width={64} height={64} /> : <Identicon login={p.login} />}
        <div>
          {p.name && <div className="gh-name">{p.name}</div>}
          <div className="mono muted">@{p.login}</div>
        </div>
      </div>
      {p.bio && <p className="gh-bio">{p.bio}</p>}
      <dl className="gh-stats">
        {stats.map(([k, v]) => (
          <div key={k}>
            <dt>{k}</dt>
            <dd>{v}</dd>
          </div>
        ))}
      </dl>
      <div className="gh-cal-head">
        <span className="card-subtitle">{t("Últimos 6 meses")}</span>
        <button type="button" className="btn btn-ghost btn-sm" onClick={() => setYear(true)}>
          {t("Año")}
        </button>
      </div>
      <ContributionCalendar days={p.days} weeks={26} today={today} lang={getLang()} />
      <p className="faint">{p.stale ? t("Sin conexión · actualizado {ago}", { ago: ago(p.fetchedAt) }) : t("Sincronizado {ago}", { ago: ago(p.fetchedAt) })}</p>
      <Dialog open={year} title={t("Contribuciones del último año")} onClose={() => setYear(false)}>
        <button type="button" className="btn btn-ghost btn-sm dialog-close" aria-label={t("Cerrar")} onClick={() => setYear(false)}>
          ×
        </button>
        <ContributionCalendar days={p.days} weeks={53} today={today} lang={getLang()} />
        <div className="dialog-actions">
          <button type="button" className="btn" onClick={() => setYear(false)}>
            {t("6 meses")}
          </button>
        </div>
      </Dialog>
    </>
  );
}

/** Perfil público y contribuciones de la cuenta de GitHub configurada. */
export function GithubPanel({ user, openSettings }: { user: string | null; openSettings: (section: string) => void }) {
  const q = useQuery<GithubProfile | null>("get_github_profile", user ?? "", () => (user ? api.githubProfile() : Promise.resolve(null)));
  const connect = <EmptyState title={t("Conecta GitHub")} text={t("Verás tus contribuciones junto al gasto en IA.")} action={{ label: t("Conectar GitHub"), onClick: () => openSettings("github") }} />;
  let body;
  if (!user) body = connect;
  else if (q.error && !q.data) {
    const code = errorCode(q.error);
    body = code === "offline" ? <ErrorState message={errorText(code, user, q.error)} retry={() => retryQuery("get_github_profile", user)} /> : <EmptyState title={errorText(code, user, q.error)} text="" />;
  } else if (q.data === undefined) body = <Skeleton height={260} />;
  else body = q.data ? <Profile p={q.data} /> : connect;
  return (
    <aside className="gh-panel" aria-label="GitHub">
      <Card title="GitHub">{body}</Card>
    </aside>
  );
}
