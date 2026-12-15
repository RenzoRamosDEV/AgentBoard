/** Identicon 5 × 5 simétrico generado localmente a partir del usuario de GitHub. */

/** FNV-1a de 32 bits sobre los códigos UTF-16 (los logins de GitHub son ASCII). */
export function fnv1a(s: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h >>> 0;
}

/** Celdas encendidas por fila: las 3 columnas izquierdas salen de los bits 0–14 y se reflejan. */
export function identicon(login: string): boolean[][] {
  const h = fnv1a(login.toLowerCase());
  const on = (r: number, c: number) => ((h >>> (c * 5 + r)) & 1) === 1;
  return Array.from({ length: 5 }, (_, r) => [0, 1, 2, 1, 0].map((c) => on(r, c)));
}
