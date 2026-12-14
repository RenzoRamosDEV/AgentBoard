import { useState } from "react";
import { api, type ErrorKind, type SourceHealth, type SourcesStatus } from "../../lib/api";
import { agoParts } from "../../lib/ago";
import { fmt } from "../../lib/format";
import { msg, t } from "../../lib/i18n";
import { useQuery } from "../../lib/query";

const HEALTH: Record<SourceHealth["health"], string> = {
  pending: msg("Leyendo…"),
  ok: msg("OK"),
  warning: msg("Con avisos"),
  empty: msg("Sin datos"),
};

const ERROR: Record<ErrorKind, string> = {
  notFound: msg("archivo no encontrado"),
  permissionDenied: msg("permiso denegado"),
  invalidData: msg("datos no válidos"),
  database: msg("base de datos ilegible"),
  io: msg("error de lectura"),
  other: msg("error desconocido"),
};

const AGO = {
  s: (n: number) => t("hace {n} s", { n }),
  min: (n: number) => t("hace {n} min", { n }),
  h: (n: number) => t("hace {n} h", { n }),
};

function ago(ts: number | null): string {
  if (ts === null) return "—";
  const { unit, n } = agoParts(Date.now() - ts);
  return AGO[unit](n);
}

/** Qué pasó en una fuente con avisos, con mensajes genéricos (sin rutas). */
function warningDetail(s: SourceHealth): string {
  const parts: string[] = [];
  if (s.unreadable === 1) parts.push(t("1 carpeta no se pudo leer"));
  else if (s.unreadable > 1) parts.push(t("{n} carpetas no se pudieron leer", { n: fmt.int(s.unreadable) }));
  if (s.lastError) parts.push(t("Último error: {e}", { e: t(ERROR[s.lastError]) }));
  return parts.join(" · ");
}

function HealthCell({ source }: { source: SourceHealth }) {
  const label = t(HEALTH[source.health]);
  if (source.health === "warning") {
    return (
      <span className="warn-text" title={warningDetail(source)}>
        {label}
      </span>
    );
  }
  return <span className={source.health === "ok" ? undefined : "muted"}>{label}</span>;
}

function Watcher({ watcher }: { watcher: SourcesStatus["watcher"] }) {
  switch (watcher.state) {
    case "active":
      return <p className="muted">{t("Vigilante en vivo: activo")}</p>;
    case "starting":
      return <p className="muted">{t("Vigilante en vivo: arrancando…")}</p>;
    case "stopped":
      return <p className="warn-text">{t("Vigilante en vivo: detenido; los cambios se verán al volver a escanear")}</p>;
    case "failed":
      return <p className="warn-text">{t("Vigilante en vivo: no se pudo iniciar ({e}); los cambios se verán al volver a escanear", { e: t(ERROR[watcher.error]) })}</p>;
  }
}

/** Salud de cada fuente de datos: si dejó de aportar datos, se ve aquí y no solo como «menos gasto». */
export function SourcesStatusSection() {
  const status = useQuery<SourcesStatus>("sources_status", "", () => api.sourcesStatus());
  const [scanning, setScanning] = useState(false);
  const rescan = () => {
    setScanning(true);
    void api.rescanSources().finally(() => setScanning(false));
  };
  const data = status.data;
  return (
    <div className="settings-stack">
      {!data ? (
        <span className="muted">{t("Cargando…")}</span>
      ) : data.sources.length === 0 ? (
        <span className="muted">{t("No hay fuentes de datos configuradas.")}</span>
      ) : (
        <div className="table-wrap table-scroll">
          <table className="table">
            <thead>
              <tr>
                <th>{t("Fuente")}</th>
                <th>{t("Estado")}</th>
                <th>{t("Última lectura")}</th>
                <th className="num">{t("Archivos")}</th>
                <th className="num">{t("Errores")}</th>
              </tr>
            </thead>
            <tbody>
              {data.sources.map((s) => (
                <tr key={s.id}>
                  <td>{s.name}</td>
                  <td>
                    <HealthCell source={s} />
                  </td>
                  <td className="muted">{ago(s.lastScan)}</td>
                  <td className="num">{fmt.int(s.files)}</td>
                  <td className="num">{fmt.int(s.errors)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {data && <Watcher watcher={data.watcher} />}
      <div>
        <button type="button" className="btn" disabled={scanning} onClick={rescan}>
          {t("Volver a escanear")}
        </button>
      </div>
    </div>
  );
}
