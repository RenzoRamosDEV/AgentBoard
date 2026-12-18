import { t } from "../../lib/i18n";

/** Leyenda «Menos ▪▪▪▪▪ Más» con los 5 niveles del mapa de calor (`contrib`: el de GitHub). */
export function HeatLegend({ scale = "heat" }: { scale?: "heat" | "contrib" }) {
  return (
    <span className="cal-legend">
      {t("Menos")}
      {[0, 1, 2, 3, 4].map((l) => (
        <span key={l} className="cal-cell" style={{ background: `var(--${scale}-${l})` }} />
      ))}
      {t("Más")}
    </span>
  );
}
