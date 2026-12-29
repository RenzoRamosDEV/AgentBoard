import { memo, useState } from "react";
import { api, type PullComment, type PullFile, type PullRef, type PullRequestDetail as Detail } from "../../lib/api";
import { fmt } from "../../lib/format";
import { msg, t } from "../../lib/i18n";
import { Card, ErrorState, Skeleton } from "../../components/Card";
import { Chip, type Tone } from "../../components/controls";
import { Markdown } from "../../components/Markdown";
import type { ScreenProps } from "../../app/App";
import { MergeButton } from "./PullRequests";
import { useGithubQuery } from "./useGithubQuery";

const QUERY = "get_pull_request_detail";
/** Tope de archivos de `GET /pulls/{n}/files`. */
const GITHUB_MAX_FILES = 3000;

const STATES: Record<string, { label: string; tone: Tone }> = {
  open: { label: msg("Abierta"), tone: "success" },
  merged: { label: msg("Fusionada"), tone: "info" },
  closed: { label: msg("Cerrada"), tone: "neutral" },
};

const FILE_STATUS: Record<string, string> = {
  added: msg("añadido"),
  removed: msg("eliminado"),
  modified: msg("modificado"),
  renamed: msg("renombrado"),
};

const diffClass = (line: string) => (line.startsWith("@@") ? "diff-hunk" : line.startsWith("+") ? "diff-add" : line.startsWith("-") ? "diff-del" : "diff-ctx");

function Counts({ additions, deletions }: { additions: number; deletions: number }) {
  return (
    <span className="pr-counts mono">
      <span className="diff-add-count">{`+${fmt.int(additions)}`}</span> <span className="diff-del-count">{`−${fmt.int(deletions)}`}</span>
    </span>
  );
}

/** Líneas del diff: un `div` por línea, por eso solo se pintan con el archivo desplegado. */
function Patch({ patch }: { patch: string }) {
  return (
    <pre className="diff">
      {patch.split("\n").map((line, i) => (
        <div key={i} className={diffClass(line)}>
          {line}
        </div>
      ))}
    </pre>
  );
}

/** Archivo cambiado, plegado: el diff se pinta al desplegarlo (una PR puede traer 3000 archivos). */
const FileDiff = memo(function FileDiff({ file, d }: { file: PullFile; d: Detail }) {
  const [open, setOpen] = useState(false);
  return (
    <details className="pr-file" onToggle={(e) => setOpen(e.currentTarget.open)}>
      {/* Al pulsar para desplegar se pinta ya, sin esperar al evento toggle (que llega después
          de abrirse y dejaría un fotograma con el archivo abierto y vacío). */}
      <summary
        onClick={(e) => {
          if (!(e.currentTarget.parentElement as HTMLDetailsElement).open) setOpen(true);
        }}
      >
        <span className="mono ellipsis">{file.filename}</span>
        <span className="faint">{FILE_STATUS[file.status] ? t(FILE_STATUS[file.status]) : file.status}</span>
        <Counts additions={file.additions} deletions={file.deletions} />
      </summary>
      {file.patch === null ? (
        <p className="faint">{t("Sin diff: archivo binario o demasiado grande.")}</p>
      ) : (
        open && <Patch patch={file.patch} />
      )}
      {file.truncated && (
        <p className="faint">
          {t("Diff recortado.")}{" "}
          <button type="button" className="link" onClick={() => void api.openPullRequest(d.owner, d.repo, d.number)}>
            {t("Ver en GitHub")}
          </button>
        </p>
      )}
    </details>
  );
});

function Comment({ c }: { c: PullComment }) {
  return (
    <article className="pr-comment">
      <header>
        <strong>{c.author ?? t("(desconocido)")}</strong>
        <span className="faint">{fmt.dateTime(c.createdAt)}</span>
        {c.kind === "review" && <Chip tone="info">{t("Revisión")}</Chip>}
        {c.path && <span className="mono faint">{c.path}</span>}
      </header>
      <Markdown text={c.body} />
    </article>
  );
}

function Content({ d }: { d: Detail }) {
  const state = STATES[d.state] ?? { label: d.state, tone: "neutral" as Tone };
  const additions = d.files.reduce((a, f) => a + f.additions, 0);
  const deletions = d.files.reduce((a, f) => a + f.deletions, 0);
  return (
    <>
      <header className="screen-head">
        <div className="screen-titles">
          <h1>
            {d.title} <span className="faint">{`#${d.number}`}</span>
          </h1>
          <span className="mono muted">{`${d.owner}/${d.repo}`}</span>
          <div className="pr-meta">
            <Chip tone={state.tone}>{t(state.label)}</Chip>
            {d.draft && <Chip tone="neutral">{t("Borrador")}</Chip>}
            <span>{d.author ?? t("(desconocido)")}</span>
            <span className="mono">{`${d.head} → ${d.base}`}</span>
            {d.labels.map((l) => (
              <Chip key={l.name}>{l.name}</Chip>
            ))}
          </div>
          <dl className="pr-dates">
            <dt>{t("Creada")}</dt>
            <dd>{fmt.dateTime(d.createdAt)}</dd>
            <dt>{t("Actualizada")}</dt>
            <dd>{fmt.dateTime(d.updatedAt)}</dd>
          </dl>
          {d.stale && <p className="faint">{t("Sin conexión con GitHub: se muestra la última copia")}</p>}
        </div>
        <MergeButton owner={d.owner} repo={d.repo} number={d.number} open={d.state === "open"} />
      </header>
      <Card title={t("Descripción")}>{d.body?.trim() ? <Markdown text={d.body} /> : <p className="faint">{t("Sin descripción.")}</p>}</Card>
      <Card title={t("Conversación ({n})", { n: fmt.int(d.comments.length) })}>
        {d.comments.length ? d.comments.map((c, i) => <Comment key={i} c={c} />) : <p className="faint">{t("Nadie ha comentado todavía.")}</p>}
      </Card>
      <Card title={t("Archivos cambiados ({n})", { n: fmt.int(d.files.length) })} actions={<Counts additions={additions} deletions={deletions} />}>
        {d.filesTruncated && <p className="warn-text">{t("GitHub solo devuelve los primeros {n} archivos.", { n: fmt.int(GITHUB_MAX_FILES) })}</p>}
        {d.files.map((f) => (
          <FileDiff key={f.filename} file={f} d={d} />
        ))}
      </Card>
    </>
  );
}

function Loaded({ pull }: { pull: PullRef }) {
  const key = `${pull.owner}/${pull.repo}#${pull.number}`;
  const { snap, retry } = useGithubQuery<Detail>(QUERY, key, (force) => api.pullRequestDetail(pull.owner, pull.repo, pull.number, force));
  if (snap.data) return <Content d={snap.data} />;
  if (snap.error)
    return (
      <Card>
        <ErrorState message={snap.error} retry={retry} />
      </Card>
    );
  return <Skeleton height={420} />;
}

/** Detalle de una pull request: descripción, conversación y lo que se va a mergear. */
export function PullRequestDetail({ pull }: ScreenProps) {
  return pull ? <Loaded pull={pull} /> : null;
}
