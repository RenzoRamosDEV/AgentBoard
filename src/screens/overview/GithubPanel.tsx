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

/** Perfil de la cuenta conectada: `login` vacío no lo pide (sin cuenta). Comparte caché con Ajustes. */
export const useGithubProfile = (login: string) => useQuery<GithubProfile | null>("get_github_profile", login, () => (login ? api.githubProfile() : Promise.resolve(null)));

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
  if (account.data === undefined && !account.error) body = <Skeleton height={260} />;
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
  } else if (q.data === undefined) body = <Skeleton height={260} />;
  else body = q.data ? <Profile p={q.data} /> : connect;
  return (
    <aside className="gh-panel" aria-labelledby="gh-panel-title">
      <header className="screen-head">
        <div className="screen-titles">
          <h2 id="gh-panel-title">GitHub</h2>
          <p className="screen-question">{t("Tu actividad en GitHub")}</p>
        </div>
      </header>
      <Card>{body}</Card>
    </aside>
  );
}
