import { useEffect, useMemo, useRef, useState } from "react";
import { accentSet, defaultAccentFor, parseHex, PRESETS, type ThemeId } from "../../lib/accent";
import { debounce } from "../../lib/debounce";
import { t } from "../../lib/i18n";
import { isRainbow, RAINBOW } from "../../lib/rainbow";
import { applyAccent, applyThemeAndAccent } from "../../lib/theme";
import { Sparkline } from "../../components/charts";
import { Segmented } from "../../components/controls";

const SAVE_DELAY_MS = 400;
const DERIVED = ["--accent", "--accent-soft", "--accent-muted", "--accent-line", "--accent-ink"];
const PREVIEW_SERIES = [18, 22, 16, 30, 26, 40, 34, 46, 38, 50, 44];
/** La muestra enseña el fondo de cada tema con independencia del activo. */
const THEMES: { id: ThemeId; name: string; swatch: string }[] = [
  { id: "piedra", name: "Gris piedra", swatch: "#2f3136" },
  { id: "oscuro", name: "Oscuro", swatch: "#0f0f10" },
];

const browserStorage = () => {
  try {
    return localStorage;
  } catch {
    return null;
  }
};

/** Tema y acento: preajustes, HEX propio con su ajuste a AA, derivados y vista previa; se aplica al momento. */
export function Appearance({ accent, theme: savedTheme, onSave, onSaveTheme }: { accent: string; theme: ThemeId; onSave: (hex: string) => void; onSaveTheme: (theme: ThemeId) => void }) {
  const [theme, setTheme] = useState(savedTheme);
  const [current, setCurrent] = useState(accent);
  const [text, setText] = useState(isRainbow(accent) ? "" : accent);
  const lastValid = useRef(text);
  const [invalid, setInvalid] = useState(false);
  const save = useMemo(() => debounce(onSave, SAVE_DELAY_MS), [onSave]);
  useEffect(() => () => save.flush(), [save]);
  const rainbow = isRainbow(current);

  const choose = (value: string) => {
    const set = applyAccent(value, document.documentElement, browserStorage(), theme);
    setCurrent(set.raw);
    if (!isRainbow(set.raw)) lastValid.current = set.raw;
    setText(lastValid.current);
    setInvalid(false);
    save(set.raw);
  };
  const onText = (value: string) => {
    setText(value);
    const hex = /^#[0-9a-fA-F]{6}$/.test(value.trim()) ? parseHex(value) : null;
    setInvalid(!hex);
    if (hex) choose(hex);
  };
  const chooseTheme = (next: ThemeId) => {
    applyThemeAndAccent(next, current, document.documentElement, browserStorage());
    setTheme(next);
    onSaveTheme(next);
  };
  const set = accentSet(current, theme);

  return (
    <div className="appearance">
      <Segmented<ThemeId>
        label={t("Tema")}
        value={theme}
        onChange={chooseTheme}
        options={THEMES.map((option) => ({
          value: option.id,
          label: (
            <span className="theme-option">
              <span className="theme-swatch" style={{ background: option.swatch }} />
              {t(option.name)}
            </span>
          ),
        }))}
      />
      <div className="presets" role="group" aria-label={t("Colores predefinidos")}>
        {PRESETS.map((p) => (
          <button key={p.hex} type="button" className={`preset ${current === p.hex ? "preset-on" : ""}`} aria-label={t(p.name)} aria-pressed={current === p.hex} title={`${t(p.name)} ${p.hex}`} onClick={() => choose(p.hex)}>
            <span className="preset-swatch" style={{ background: p.hex }} />
          </button>
        ))}
        <button type="button" className={`preset ${rainbow ? "preset-on" : ""}`} aria-label={t("Arcoíris")} aria-pressed={rainbow} title={t("Arcoíris")} onClick={() => choose(RAINBOW)}>
          <span className="preset-swatch preset-swatch-rainbow" />
        </button>
      </div>
      {rainbow && <p className="note">{t("El acento recorre todos los colores poco a poco")}</p>}
      <div className="hex-row">
        <label className="field">
          <span>{t("Color personalizado (HEX)")}</span>
          <input className={`input mono ${invalid ? "input-invalid" : ""}`} value={text} onChange={(e) => onText(e.target.value)} aria-invalid={invalid} spellCheck={false} />
        </label>
        <button type="button" className="btn btn-ghost" onClick={() => choose(defaultAccentFor(theme))}>
          {t("Restablecer")}
        </button>
      </div>
      {invalid && <p className="field-error">{t("Escribe un color en formato #RRGGBB.")}</p>}
      {!invalid && set.adjusted && <p className="note">{t("Se usa {hex}, algo más claro, para llegar a contraste AA ({ratio}:1).", { hex: set.accent, ratio: set.ratio })}</p>}
      <div className="derived">
        {DERIVED.map((v) => (
          <span key={v} className="derived-item">
            <span className="derived-swatch" style={{ background: `var(${v})` }} />
            <span className="mono">{v}</span>
          </span>
        ))}
      </div>
      <div className="heat-scale" aria-hidden>
        {[0, 1, 2, 3, 4].map((l) => (
          <span key={l} className="cal-cell" style={{ background: `var(--heat-${l})` }} />
        ))}
      </div>
      <div className="preview" aria-label={t("Vista previa")}>
        <div className="kpi">
          <span className="kpi-label">{t("Gasto total")}</span>
          <span className="kpi-value kpi-value-accent">$56.00</span>
        </div>
        <div className="segmented" aria-hidden>
          <span className="segment segment-on">{t("7 días")}</span>
          <span className="segment">{t("30 días")}</span>
        </div>
        <div className="preview-budget">
          <span className="note">{t("Presupuesto {pct}", { pct: "37%" })}</span>
          <span className="progress">
            <span className="progress-fill" style={{ width: "37%" }} />
          </span>
        </div>
        <Sparkline className="preview-chart" values={PREVIEW_SERIES} color="var(--accent)" areaFill="var(--accent-area)" width={300} height={60} />
        <span className="btn btn-primary">{t("Botón primario")}</span>
        <span className="btn preview-focus">{t("Con foco")}</span>
      </div>
    </div>
  );
}
