/** Búsqueda de la paleta de comandos: sin mayúsculas ni acentos, por grupos y con un tope por grupo. */

export const PALETTE_GROUPS = ["Pantallas", "Periodos", "Proyectos", "Sesiones"] as const;
export type PaletteGroup = (typeof PALETTE_GROUPS)[number];

const PER_GROUP = 8;

export interface PaletteItem<A = unknown> {
  group: PaletteGroup;
  label: string;
  /** Texto secundario a la derecha (coste, fecha…). */
  hint?: string;
  /** Texto extra por el que también se encuentra. */
  keywords?: string;
  action: A;
}

export const normalize = (s: string) =>
  s
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase()
    .trim();

export function searchPalette<A>(items: PaletteItem<A>[], query: string): { group: PaletteGroup; items: PaletteItem<A>[] }[] {
  const q = normalize(query);
  const hits = items.filter((i) => !q || normalize(`${i.label} ${i.keywords ?? ""}`).includes(q));
  return PALETTE_GROUPS.map((group) => ({ group, items: hits.filter((i) => i.group === group).slice(0, PER_GROUP) })).filter((g) => g.items.length);
}

/** Selección tras moverse `delta` filas, sin salirse de la lista. */
export const moveSelection = (i: number, delta: number, total: number) => Math.max(0, Math.min(total - 1, i + delta));
