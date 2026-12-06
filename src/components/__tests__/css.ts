/** Lectura mínima de `styles.css` para los tests (que corren en Node, sin DOM). */

const squash = (s: string) => s.replace(/\s+/g, " ").trim();

/**
 * Declaraciones de primer nivel (fuera de @media) cuyo selector, o alguno de su lista
 * separada por comas, es exactamente `selector`. Si aparece varias veces, gana la última.
 */
export function declarations(source: string, selector: string): Record<string, string> {
  const text = source.replace(/\/\*[\s\S]*?\*\//g, "");
  const out: Record<string, string> = {};
  let depth = 0;
  let start = 0;
  let prelude = "";
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (ch === "{") {
      if (depth === 0) prelude = text.slice(start, i);
      depth++;
      start = i + 1;
    } else if (ch === "}") {
      depth--;
      if (depth === 0) {
        const body = text.slice(start, i);
        const selectors = prelude.split(",").map(squash);
        if (!prelude.trim().startsWith("@") && selectors.includes(squash(selector))) {
          for (const decl of body.split(";")) {
            const colon = decl.indexOf(":");
            if (colon < 0) continue;
            out[squash(decl.slice(0, colon))] = squash(decl.slice(colon + 1));
          }
        }
      }
      start = i + 1;
    }
  }
  return out;
}
