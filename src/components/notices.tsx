import type { PriceRow } from "../lib/api";
import { fmt } from "../lib/format";
import { t, tn } from "../lib/i18n";

/** Llamadas que no suman al total por ser de modelos sin precio; `null` si no hay. */
export function partialInfo(unpriced: string[], prices: PriceRow[] | undefined): { calls: number; models: string[] } | null {
  if (!unpriced.length) return null;
  const set = new Set(unpriced);
  const calls = (prices ?? []).filter((p) => p.source === "missing" && set.has(p.model)).reduce((a, p) => a + p.calls, 0);
  return { calls, models: unpriced };
}

const WarnIcon = () => (
  <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="var(--warning)" strokeWidth="1.7" aria-hidden>
    <path d="M12 3 2 21h20zM12 10v5M12 18h.01" />
  </svg>
);

const SEPARATOR = ", ";

export function PartialNotice({ calls, models, onReview }: { calls: number; models: string[]; onReview: () => void }) {
  return (
    <div role="status" className="partial-notice">
      <WarnIcon />
      <span>
        {tn(models.length, "Cifras parciales: el total no incluye {llamadas} de {modelos}, que no tiene precio conocido.", "Cifras parciales: el total no incluye {llamadas} de {modelos}, que no tienen precio conocido.", { llamadas: tn(calls, "{n} llamada", "{n} llamadas", { n: fmt.int(calls) }), modelos: models.join(SEPARATOR) })}{" "}
        <button type="button" className="link" onClick={onReview}>
          {t("Revisar precios")}
        </button>
      </span>
    </div>
  );
}

/** Primer arranque: nada leído todavía y el escaneo inicial en marcha. */
export function FirstRun() {
  return (
    <div className="first-run">
      <div className="first-run-box">
        <h1>{t("Leyendo tus logs…")}</h1>
        <p>{t("Es la primera vez: tarda un poco. Los datos se quedan en este equipo.")}</p>
        <div role="progressbar" aria-label={t("Leyendo tus logs…")} className="progress progress-indeterminate">
          <span className="progress-fill" />
        </div>
      </div>
    </div>
  );
}
