/** Modo «arcoíris»: el acento recorre el círculo cromático según la hora, tan despacio que no se nota. */
import { DEFAULT_ACCENT } from "./accent";

export const RAINBOW = "rainbow";
export const RAINBOW_CYCLE_MS = 180_000;
export const RAINBOW_TICK_MS = 1000;

export interface RainbowEnv {
  now(): number;
  /** Llama a `fn` cada `ms`; devuelve cómo cancelarlo. */
  every(ms: number, fn: () => void): () => void;
  hidden(): boolean;
  /** Avisa cuando cambia la visibilidad; devuelve cómo dejar de escuchar. */
  onVisibility(fn: () => void): () => void;
  reducedMotion(): boolean;
}

export const isRainbow = (value: string) => value === RAINBOW;

/** Tono en grados: solo depende de la hora, así todas las ventanas coinciden y al reabrir sigue donde iba. */
export const hueAt = (now: number) => ((now % RAINBOW_CYCLE_MS) / RAINBOW_CYCLE_MS) * 360;

const defaultChannels = [1, 3, 5].map((i) => parseInt(DEFAULT_ACCENT.slice(i, i + 2), 16));
const FLOOR = Math.min(...defaultChannels);
const CHROMA = Math.max(...defaultChannels) - FLOOR;

/** El color de la hora con la saturación y luminosidad del acento por defecto. */
export function rainbowHex(now: number): string {
  const sector = hueAt(now) / 60;
  const x = CHROMA * (1 - Math.abs((sector % 2) - 1));
  const rgb = [[CHROMA, x, 0], [x, CHROMA, 0], [0, CHROMA, x], [0, x, CHROMA], [x, 0, CHROMA], [CHROMA, 0, x]][Math.floor(sector)];
  return `#${rgb.map((v) => Math.round(v + FLOOR).toString(16).padStart(2, "0")).join("")}`;
}

/** Pinta ahora y cada segundo mientras la ventana se ve; con movimiento reducido, solo una vez. */
export function startRainbow(paint: (hex: string) => void, env: RainbowEnv): () => void {
  const tick = () => paint(rainbowHex(env.now()));
  tick();
  if (env.reducedMotion()) return () => undefined;
  let cancel: (() => void) | null = null;
  const pause = () => {
    cancel?.();
    cancel = null;
  };
  const sync = () => {
    if (env.hidden()) return pause();
    if (cancel) return;
    tick();
    cancel = env.every(RAINBOW_TICK_MS, tick);
  };
  if (!env.hidden()) cancel = env.every(RAINBOW_TICK_MS, tick);
  const off = env.onVisibility(sync);
  return () => {
    pause();
    off();
  };
}

export const browserRainbowEnv = (): RainbowEnv => ({
  now: () => Date.now(),
  every: (ms, fn) => {
    const id = setInterval(fn, ms);
    return () => clearInterval(id);
  },
  hidden: () => document.hidden,
  onVisibility: (fn) => {
    document.addEventListener("visibilitychange", fn);
    return () => document.removeEventListener("visibilitychange", fn);
  },
  reducedMotion: () => typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches,
});
