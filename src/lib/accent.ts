/** Color de acento: lectura de HEX, contraste WCAG y ajuste automático hasta AA sobre los fondos. */

export const DEFAULT_ACCENT = "#f2a33a";

export type ThemeId = "piedra" | "oscuro";

/**
 * Fondos de cada tema con los que se mide el acento: `background` es `--bg` (y la tinta oscura) y
 * `lightestText` es `--surface-3`, el fondo más claro con texto de acento. Quien llega a AA sobre él
 * también llega sobre `--bg`, `--surface-1/2` y `--accent-soft` (mezcla del 16 %).
 */
const CONTRAST_REFS: Record<ThemeId, { background: string; lightestText: string }> = {
  oscuro: { background: "#0f0f10", lightestText: "#232326" },
  piedra: { background: "#2f3136", lightestText: "#474a52" },
};
const WHITE = "#ffffff";

/** El acento al que vuelve «Restablecer»: el blanco del logo en gris piedra, el naranja de siempre en oscuro. */
export const defaultAccentFor = (theme: ThemeId) => (theme === "piedra" ? WHITE : DEFAULT_ACCENT);
const AA = 4.5;
const MAX_STEPS = 30;
const STEP = 0.06;

export const PRESETS: { name: string; hex: string }[] = [
  { name: "Naranja", hex: "#f2a33a" },
  { name: "Ámbar", hex: "#e8c547" },
  { name: "Verde", hex: "#57c785" },
  { name: "Turquesa", hex: "#3cc7c0" },
  { name: "Azul", hex: "#5b9cf5" },
  { name: "Índigo", hex: "#7c86f0" },
  { name: "Violeta", hex: "#a77cf0" },
  { name: "Rosa", hex: "#ec6fb0" },
  { name: "Coral", hex: "#f2735e" },
];

export interface AccentSet {
  /** Color que se aplica (el elegido o su versión aclarada). */
  accent: string;
  /** Color elegido, normalizado a `#rrggbb`. */
  raw: string;
  adjusted: boolean;
  /** Contraste del acento aplicado sobre el fondo, con un decimal. */
  ratio: number;
  /** Texto sobre el acento. */
  ink: string;
}

/** `#RGB` o `#RRGGBB` (sin distinguir mayúsculas) a `#rrggbb`; `null` si no es un color. */
export function parseHex(input: string): string | null {
  const s = input.trim().toLowerCase();
  if (/^#[0-9a-f]{6}$/.test(s)) return s;
  if (/^#[0-9a-f]{3}$/.test(s)) return `#${[...s.slice(1)].map((c) => c + c).join("")}`;
  return null;
}

const channels = (hex: string): [number, number, number] => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as [number, number, number];

const toHex = (rgb: number[]) => `#${rgb.map((v) => Math.round(v).toString(16).padStart(2, "0")).join("")}`;

const linear = (v: number) => {
  const c = v / 255;
  return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
};

const luminance = (rgb: number[]) => 0.2126 * linear(rgb[0]) + 0.7152 * linear(rgb[1]) + 0.0722 * linear(rgb[2]);

const ratioOf = (a: number[], b: number[]) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};

/** Contraste WCAG entre dos colores `#rrggbb`. */
export const contrast = (a: string, b: string) => ratioOf(channels(a), channels(b));

/** Texto de mayor contraste sobre `hex`: el fondo del tema o blanco. */
export function inkFor(hex: string, theme: ThemeId = "oscuro") {
  const { background } = CONTRAST_REFS[theme];
  return contrast(hex, background) >= contrast(hex, WHITE) ? background : WHITE;
}

/** El acento a aplicar para `input`, aclarado con blanco en pasos del 6 % hasta `target` en todos los fondos del tema (como mucho `maxSteps`). */
export function accentSet(input: string, theme: ThemeId = "oscuro", target = AA, maxSteps = MAX_STEPS): AccentSet {
  const { background, lightestText } = CONTRAST_REFS[theme];
  const raw = parseHex(input) ?? DEFAULT_ACCENT;
  let rgb: number[] = channels(raw);
  let steps = 0;
  // Se mide el color tal como se pinta, redondeado a `#rrggbb`.
  while (contrast(toHex(rgb), lightestText) < target && steps < maxSteps) {
    rgb = rgb.map((c) => c + (255 - c) * STEP);
    steps++;
  }
  const accent = steps ? toHex(rgb) : raw;
  return { accent, raw, adjusted: steps > 0, ratio: Math.round(contrast(accent, background) * 10) / 10, ink: inkFor(accent, theme) };
}
