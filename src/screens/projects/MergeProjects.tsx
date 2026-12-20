import { useState } from "react";
import { api, type ProjectMerge, type ProjectSummary } from "../../lib/api";
import { fmt } from "../../lib/format";
import { t, tn } from "../../lib/i18n";
import { normalize } from "../../lib/palette";
import { filterKey, queryStore, useQuery } from "../../lib/query";
import { Dialog } from "../../components/controls";

const ALL_TIME = filterKey({});

const quoted = (names: string[]) => names.map((n) => `«${n}»`).join(", ");

function ProjectOption({ type, project, checked, onChange }: { type: "radio" | "checkbox"; project: ProjectSummary; checked: boolean; onChange: () => void }) {
  return (
    <label className="menu-check merge-option">
      <input type={type} name={type === "radio" ? "merge-main" : undefined} aria-label={project.name} checked={checked} onChange={onChange} />
      <span className="merge-option-text">
        <span className="ellipsis">{project.name}</span>
        <span className="ellipsis muted">{project.path}</span>
      </span>
    </label>
  );
}

function MergeDialog({ projects, onClose }: { projects: ProjectSummary[]; onClose: () => void }) {
  const [query, setQuery] = useState("");
  const [main, setMain] = useState<string | null>(null);
  const [others, setOthers] = useState<string[]>([]);
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const q = normalize(query);
  const mainOptions = projects.filter((p) => !q || [p.name, p.path ?? ""].some((v) => normalize(v).includes(q)));
  const mainProject = projects.find((p) => p.key === main);
  const chosen = projects.filter((p) => others.includes(p.key));
  const sessions = chosen.reduce((a, p) => a + p.sessions, 0);
  const cost = chosen.reduce((a, p) => a + p.costUsd, 0);
  const choose = (key: string) => {
    setMain(key);
    setOthers((prev) => prev.filter((k) => k !== key));
  };
  const toggle = (key: string) => setOthers((prev) => (prev.includes(key) ? prev.filter((k) => k !== key) : [...prev, key]));
  const confirm = async () => {
    if (!main) return;
    setBusy(true);
    setError(null);
    try {
      await api.mergeProjects(main, others);
      queryStore.invalidateAll();
      onClose();
    } catch (e) {
      setError(t("No se pudo fusionar: {error}", { error: String(e) }));
      setBusy(false);
    }
  };
  return (
    <Dialog open title={t("Fusionar proyectos")} onClose={onClose}>
      {confirming && mainProject ? (
        <>
          <p>
            {tn(
              chosen.length,
              "{names} pasará a contar como parte de «{main}» en todas las vistas. Los logs de los agentes no se modifican y puedes separarlo cuando quieras.",
              "{names} pasarán a contar como parte de «{main}» en todas las vistas. Los logs de los agentes no se modifican y puedes separarlos cuando quieras.",
              { names: quoted(chosen.map((p) => p.name)), main: mainProject.name },
            )}
          </p>
          {error && (
            <p role="alert" className="field-error">
              {error}
            </p>
          )}
          <div className="dialog-actions">
            <button type="button" className="btn" onClick={() => setConfirming(false)} disabled={busy}>
              {t("Volver")}
            </button>
            <button type="button" className="btn btn-primary" onClick={() => void confirm()} disabled={busy}>
              {t("Fusionar")}
            </button>
          </div>
        </>
      ) : (
        <>
          <p>{t("Junta en un proyecto principal los que en realidad son el mismo (por ejemplo, sus worktrees). Solo cambia cómo los agrupa AgentBoard; las cifras son de todo el historial.")}</p>
          <fieldset className="merge-group">
            <legend>{t("Proyecto principal")}</legend>
            <input type="search" className="input" aria-label={t("Buscar proyecto principal")} placeholder={t("Buscar proyecto")} value={query} onChange={(e) => setQuery(e.target.value)} />
            <div className="merge-list">
              {mainOptions.map((p) => (
                <ProjectOption key={p.key} type="radio" project={p} checked={main === p.key} onChange={() => choose(p.key)} />
              ))}
            </div>
          </fieldset>
          {mainProject && (
            <fieldset className="merge-group">
              <legend>{t("Proyectos que se fusionan")}</legend>
              <div className="merge-list">
                {projects
                  .filter((p) => p.key !== main)
                  .map((p) => (
                    <ProjectOption key={p.key} type="checkbox" project={p} checked={others.includes(p.key)} onChange={() => toggle(p.key)} />
                  ))}
              </div>
            </fieldset>
          )}
          {mainProject && chosen.length > 0 && (
            <p className="merge-preview">{tn(sessions, "Se sumará {n} sesión y {cost} a «{main}».", "Se sumarán {n} sesiones y {cost} a «{main}».", { n: fmt.int(sessions), cost: fmt.usd(cost), main: mainProject.name })}</p>
          )}
          <div className="dialog-actions">
            <button type="button" className="btn" onClick={onClose}>
              {t("Cancelar")}
            </button>
            <button type="button" className="btn btn-primary" disabled={!mainProject || chosen.length === 0} onClick={() => setConfirming(true)}>
              {t("Continuar")}
            </button>
          </div>
        </>
      )}
    </Dialog>
  );
}

/** Botón «Fusionar proyectos» y su diálogo; los proyectos son los de todo el historial. */
export function MergeProjectsButton() {
  const all = useQuery<ProjectSummary[]>("list_project_summaries", ALL_TIME, () => api.projectSummaries({}));
  const [open, setOpen] = useState(false);
  const projects = (all.data ?? []).filter((p) => p.key);
  if (!all.data) return null;
  return (
    <>
      <button type="button" className="btn btn-secondary" onClick={() => setOpen(true)}>
        {t("Fusionar proyectos")}
      </button>
      {open && <MergeDialog projects={projects} onClose={() => setOpen(false)} />}
    </>
  );
}

function MergeItem({ merge, onError }: { merge: ProjectMerge; onError: (message: string | null) => void }) {
  const [busy, setBusy] = useState(false);
  const separate = async () => {
    setBusy(true);
    onError(null);
    try {
      await api.separateProject(merge.from);
      queryStore.invalidateAll();
    } catch (e) {
      onError(t("No se pudo separar: {error}", { error: String(e) }));
      setBusy(false);
    }
  };
  return (
    <li className="merge-item">
      <span className="ellipsis" title={merge.from}>
        {merge.fromName}
      </span>
      <span className="muted" aria-hidden>
        →
      </span>
      <span className="ellipsis" title={merge.into}>
        {merge.intoName}
      </span>
      <button type="button" className="btn btn-sm btn-secondary" aria-label={t("Separar {name}", { name: merge.fromName })} disabled={busy} onClick={() => void separate()}>
        {t("Separar")}
      </button>
    </li>
  );
}

/** Fusiones vigentes, cada una con «Separar»; sin fusiones no se muestra. */
export function ProjectMerges() {
  const merges = useQuery<ProjectMerge[]>("list_project_merges", "", api.projectMerges);
  const [error, setError] = useState<string | null>(null);
  if (!merges.data?.length) return null;
  return (
    <section className="card">
      <header className="card-head">
        <div className="card-titles">
          <h2 className="card-title">{t("Proyectos fusionados")}</h2>
          <p className="card-subtitle">{t("Sus datos cuentan en el proyecto principal. «Separar» los devuelve a su propio proyecto.")}</p>
        </div>
      </header>
      <ul className="merge-items" aria-label={t("Proyectos fusionados")}>
        {merges.data.map((m) => (
          <MergeItem key={m.from} merge={m} onError={setError} />
        ))}
      </ul>
      {error && (
        <p role="alert" className="field-error">
          {error}
        </p>
      )}
    </section>
  );
}
