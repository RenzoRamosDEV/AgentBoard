import { api, type PullRequestList, type PullRequestRow } from "../../lib/api";
import { useFilter } from "../../lib/filterStore";
import { fmt } from "../../lib/format";
import { t, tn } from "../../lib/i18n";
import { filterKey } from "../../lib/query";
import { Card, EmptyState } from "../../components/Card";
import { Chip } from "../../components/controls";
import { DataTable, type Column } from "../../components/table";
import type { Nav } from "../../app/App";
import { repoFailureText } from "./githubErrors";
import { useGithubQuery } from "./useGithubQuery";

const QUERY = "get_pull_requests";

export function MergeButton({ owner, repo, number, open = true }: { owner: string; repo: string; number: number; open?: boolean }) {
  return (
    <button
      type="button"
      className={`btn btn-sm ${open ? "btn-primary" : "btn-ghost"}`}
      title={open ? t("Abre la pull request en GitHub para mergearla") : undefined}
      onClick={(e) => {
        e.stopPropagation();
        void api.openPullRequest(owner, repo, number);
      }}
    >
      {open ? t("Mergear") : t("Abrir en GitHub")}
    </button>
  );
}

const columns = (now: number): Column<PullRequestRow>[] => [
  {
    key: "title",
    label: t("Pull request"),
    sortValue: (r) => r.title,
    render: (r) => (
      <div className="pr-title">
        <span className="ellipsis" title={r.title}>
          {r.title}
        </span>
        {r.draft && <Chip tone="neutral">{t("Borrador")}</Chip>}
        <span className="faint mono">{`${r.project} · ${r.owner}/${r.repo}#${r.number}`}</span>
      </div>
    ),
  },
  { key: "author", label: t("Autor"), sortValue: (r) => r.author ?? "", render: (r) => r.author ?? "—" },
  { key: "created", label: t("Creada"), align: "right", sortValue: (r) => r.createdAt, render: (r) => fmt.commitDate(r.createdAt, now) },
  { key: "merge", label: "", title: t("Mergear"), align: "right", render: (r) => <MergeButton owner={r.owner} repo={r.repo} number={r.number} /> },
];

function Notes({ list, nav }: { list: PullRequestList; nav: Nav }) {
  const failed = list.failures.length;
  return (
    <>
      {list.stale && <p className="faint">{t("Sin conexión con GitHub: se muestra la última copia")}</p>}
      {failed > 0 && (
        <p className="warn-text" title={list.failures.map((f) => `${f.repo}: ${repoFailureText(f.reason)}`).join("\n")}>
          {tn(failed, "{n} repositorio no se pudo consultar en GitHub", "{n} repositorios no se pudieron consultar en GitHub", { n: fmt.int(failed) })}
        </p>
      )}
      {list.failures.some((f) => f.reason === "not_found") && (
        <p className="faint">
          {t("Para ver las de repos privados, la cuenta de GitHub conectada debe tener acceso a ellos.")}{" "}
          <button type="button" className="link" onClick={() => nav.openSettings("github")}>
            {t("Ir a Ajustes")}
          </button>
        </p>
      )}
    </>
  );
}

/** Pull requests abiertas (de cualquier autor) de los repos de GitHub de los proyectos del filtro. */
export function PullRequests({ nav }: { nav: Nav }) {
  const { filter } = useFilter();
  const key = filterKey(filter);
  const { snap, retry } = useGithubQuery<PullRequestList>(QUERY, key, (force) => api.pullRequests(filter, force));
  return (
    <Card title={t("Pull requests")} snap={snap} retry={retry}>
      {(list) => (
        <>
          <Notes list={list} nav={nav} />
          {list.repos === 0 ? (
            <EmptyState title={t("Ningún proyecto tiene un remoto origin en GitHub")} text={t("Las pull requests se leen del repo de GitHub al que apunta el remoto origin de cada proyecto.")} />
          ) : list.pulls.length === 0 ? (
            <EmptyState title={t("No hay pull requests abiertas en este periodo")} text={t("Se cuentan por su fecha de creación.")} />
          ) : (
            <DataTable
              rows={list.pulls}
              columns={columns(Date.now())}
              rowKey={(r) => `${r.owner}/${r.repo}#${r.number}`}
              defaultSort={{ key: "created", desc: true }}
              onRowClick={(r) => nav.openPullRequest({ owner: r.owner, repo: r.repo, number: r.number, title: r.title })}
              minWidth={720}
            />
          )}
        </>
      )}
    </Card>
  );
}
