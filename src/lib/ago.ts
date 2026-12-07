/** Texto relativo «hace X» de la última relectura y cuándo vuelve a cambiar. */

export type AgoUnit = "s" | "min" | "h";

const SECOND = 1000;
const MINUTE = 60 * SECOND;

const seconds = (elapsedMs: number) => Math.round(elapsedMs / SECOND);

/** Antigüedad redondeada: segundos por debajo de 60 s, minutos por debajo de 60 min y horas a partir de ahí. */
export function agoParts(elapsedMs: number): { unit: AgoUnit; n: number } {
  const s = Math.max(0, seconds(elapsedMs));
  if (s < 60) return { unit: "s", n: s };
  const m = Math.round(s / 60);
  if (m < 60) return { unit: "min", n: m };
  return { unit: "h", n: Math.round(m / 60) };
}

/**
 * Milisegundos hasta que `agoParts` muestre el valor siguiente. Se avanza en segundos enteros (o en
 * minutos enteros con horas) sobre el valor redondeado actual: así el tic cae en el primer segundo
 * (o minuto) redondeado con el texto nuevo, nunca antes, y la fracción de segundo no se acumula.
 */
export function nextAgoDelay(elapsedMs: number): number {
  const raw = seconds(elapsedMs);
  const { unit, n } = agoParts(elapsedMs);
  if (unit === "s") return (n + 1 - raw) * SECOND;
  if (unit === "min") return (60 * n + 30 - raw) * SECOND;
  // Las horas cambian cuando los minutos redondeados llegan a la media hora siguiente.
  return (60 * n + 30 - Math.round(raw / 60)) * MINUTE;
}

/** Lo que usa `scheduleAgo` de `document` (inyectable en los tests). */
export interface VisibilitySource {
  visibilityState: string;
  addEventListener(type: "visibilitychange", cb: () => void): void;
  removeEventListener(type: "visibilitychange", cb: () => void): void;
}

/**
 * Llama a `tick` cada vez que el texto «hace X» de `ts` cambia, solo con el documento visible; al
 * volver a visible llama de inmediato. Devuelve la baja.
 */
export function scheduleAgo(doc: VisibilitySource, ts: number, tick: () => void): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const cancel = () => clearTimeout(timer);
  const schedule = () => {
    cancel();
    timer = setTimeout(() => {
      tick();
      schedule();
    }, nextAgoDelay(Date.now() - ts));
  };
  const onVisibility = () => {
    if (doc.visibilityState === "hidden") return cancel();
    tick();
    schedule();
  };
  doc.addEventListener("visibilitychange", onVisibility);
  if (doc.visibilityState !== "hidden") schedule();
  return () => {
    cancel();
    doc.removeEventListener("visibilitychange", onVisibility);
  };
}
