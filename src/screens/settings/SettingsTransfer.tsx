import { useRef, useState } from "react";
import { api, type Settings as S, type SettingsPatch } from "../../lib/api";
import { fmt } from "../../lib/format";
import { LANGS, t } from "../../lib/i18n";
import { isRainbow } from "../../lib/rainbow";
import { exportSettings, hasProjectBudgets, MAX_FILE_CHARS, parseSettings, resolvePatch } from "../../lib/settingsTransfer";
import { Dialog, Switch } from "../../components/controls";

const FEEDBACK_MS = 2_000;

const yesNo = (v: boolean) => (v ? t("Sí") : t("No"));
const usdOrNone = (v: number | null) => (v === null ? t("Sin presupuesto") : fmt.usd(v));

/** Líneas «ajuste: valor» de lo que aplicaría el parche, para la vista previa. */
function previewRows(patch: SettingsPatch, includeProjects: boolean): [string, string][] {
  const rows: [string, string | undefined][] = [
    [t("Idioma"), patch.language ? LANGS.find((l) => l.value === patch.language)?.label : undefined],
    [t("Tema"), patch.theme ? (patch.theme === "piedra" ? t("Gris piedra") : t("Oscuro")) : undefined],
    [t("Color de acento"), patch.accent && (isRainbow(patch.accent) ? t("Arcoíris") : patch.accent)],
    [t("Presupuesto mensual (USD)"), patch.monthlyBudget !== undefined ? usdOrNone(patch.monthlyBudget) : undefined],
    [t("Presupuesto diario (USD)"), patch.dailyBudget !== undefined ? usdOrNone(patch.dailyBudget) : undefined],
    [t("Avisar al llegar al 80%"), patch.alertAt80 !== undefined ? yesNo(patch.alertAt80) : undefined],
    [t("Avisar al llegar al 100%"), patch.alertAt100 !== undefined ? yesNo(patch.alertAt100) : undefined],
    [t("Mostrar el gasto de hoy en la bandeja"), patch.trayShowsToday !== undefined ? yesNo(patch.trayShowsToday) : undefined],
    [t("Presupuestos por agente"), patch.budgets ? String(patch.budgets.filter((b) => b.kind === "agent").length) : undefined],
    [t("Presupuestos por proyecto"), patch.budgets && includeProjects ? String(patch.budgets.filter((b) => b.kind === "project").length) : undefined],
  ];
  return rows.filter((r): r is [string, string] => r[1] !== undefined);
}

/** Exportar los ajustes a un archivo (o al portapapeles) e importarlos con vista previa. */
export function SettingsTransfer({ settings, save }: { settings: S; save: (p: SettingsPatch) => Promise<unknown> }) {
  const [withProjects, setWithProjects] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [text, setText] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [patch, setPatch] = useState<SettingsPatch | null>(null);
  const [includeProjects, setIncludeProjects] = useState(false);
  const picker = useRef<HTMLInputElement>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  const say = (message: string) => {
    setNotice(message);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setNotice(null), FEEDBACK_MS);
  };
  const json = () => JSON.stringify(exportSettings(settings, { projectBudgets: withProjects }), null, 2);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(json());
      say(t("Ajustes copiados"));
    } catch {
      say(t("No se pudo copiar"));
    }
  };
  // Un enlace `download` no descarga nada en el WebView de macOS (ni en WebKitGTK) sin un
  // gestor de descargas en Tauri: el backend pide dónde guardarlo y lo escribe; `null` es cancelar.
  const download = async () => {
    try {
      const path = await api.exportSettingsFile(json());
      if (path !== null) say(t("Guardado en {ruta}", { ruta: path }));
    } catch (e) {
      setError(t("No se pudo guardar el archivo: {error}", { error: String(e) }));
    }
  };
  const review = (source: string) => {
    const parsed = parseSettings(source);
    if (!parsed.ok) return setError(t(parsed.error, { campo: parsed.field ?? "" }));
    setError(null);
    setIncludeProjects(false);
    setPatch(parsed.patch);
  };
  const apply = async () => {
    if (!patch) return;
    setPatch(null);
    try {
      await save(resolvePatch(patch, settings.budgets, includeProjects));
      setText("");
      say(t("Ajustes importados"));
    } catch (e) {
      setError(t("No se pudieron guardar los ajustes: {error}", { error: String(e) }));
    }
  };

  return (
    <div className="settings-stack">
      <p className="muted">{t("Lleva tus ajustes a otro equipo. El archivo no incluye la cuenta de GitHub ni la configuración de la caché.")}</p>
      <Switch label={t("Incluir presupuestos por proyecto (usan rutas de este equipo)")} checked={withProjects} onChange={setWithProjects} />
      <div className="settings-row">
        <button type="button" className="btn" onClick={() => void copy()}>
          {t("Copiar ajustes")}
        </button>
        <button type="button" className="btn" onClick={() => void download()}>
          {t("Descargar archivo")}
        </button>
        {notice && (
          <span role="status" className="muted">
            {notice}
          </span>
        )}
      </div>
      <div className="settings-stack">
        <p className="field-label">{t("Importar ajustes")}</p>
        <div className="settings-row">
          <button type="button" className="btn" onClick={() => picker.current?.click()}>
            {t("Elegir archivo…")}
          </button>
          <input
            ref={picker}
            type="file"
            accept="application/json,.json"
            hidden
            aria-label={t("Elegir archivo…")}
            onChange={(e) => {
              const file = e.target.files?.[0];
              e.target.value = "";
              if (file && file.size > MAX_FILE_CHARS) setError(t("El archivo es demasiado grande."));
              else if (file) void file.text().then((content) => { setText(content); review(content); }, () => setError(t("No se pudo leer el archivo.")));
            }}
          />
        </div>
        <textarea className="input mono" rows={4} aria-label={t("Contenido del archivo de ajustes")} placeholder={t("O pega aquí el contenido del archivo")} value={text} onChange={(e) => { setText(e.target.value); setError(null); }} />
        {error && (
          <p role="alert" className="field-error">
            {error}
          </p>
        )}
        <div>
          <button type="button" className="btn" disabled={!text.trim()} onClick={() => review(text)}>
            {t("Revisar")}
          </button>
        </div>
      </div>
      <Dialog open={patch !== null} title={t("Importar ajustes")} onClose={() => setPatch(null)}>
        {patch && (
          <>
            <p>{t("Se aplicarán estos ajustes:")}</p>
            <ul className="folders">
              {previewRows(patch, includeProjects).map(([label, value]) => (
                <li key={label}>
                  <span>{label}</span>
                  <span className="mono muted">{value}</span>
                </li>
              ))}
            </ul>
            {hasProjectBudgets(patch) && <Switch label={t("Aplicar también los presupuestos por proyecto del archivo (rutas de otro equipo)")} checked={includeProjects} onChange={setIncludeProjects} />}
            <div className="dialog-actions">
              <button type="button" className="btn" onClick={() => setPatch(null)}>
                {t("Cancelar")}
              </button>
              <button type="button" className="btn btn-primary" onClick={() => void apply()}>
                {t("Importar")}
              </button>
            </div>
          </>
        )}
      </Dialog>
    </div>
  );
}
