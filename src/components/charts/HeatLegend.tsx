import { t } from "../../lib/i18n";

/** Leyenda «Menos ▪▪▪▪▪ Más» con los 5 niveles del mapa de calor. */
export function HeatLegend() {
  return (
    <span className="cal-legend">
      {t("Menos")}
      {[0, 1, 2, 3, 4].map((l) => (
        <span key={l} className="cal-cell" style={{ background: `var(--heat-${l})` }} />
      ))}
      {t("Más")}
    </span>
  );
}
