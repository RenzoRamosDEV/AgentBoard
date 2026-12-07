/** Lectura mínima de `styles.css` para los tests (que corren en Node, sin DOM). */

const squash = (s: string) => s.replace(/\s+/g, " ").trim();

/** Bloques de primer nivel (reglas y at-rules) con su preludio normalizado y su cuerpo sin tocar. */
export function topLevelBlocks(source: string): { prelude: string; body: string }[] {
  const text = source.replace(/\/\*[\s\S]*?\*\//g, "");
  const out: { prelude: string; body: string }[] = [];
  let depth = 0;
  let start = 0;
  let prelude = "";
  for (let i = 0; i < text.length; i++) {
    if (text[i] === "{") {
      if (depth === 0) {
        prelude = squash(text.slice(start, i));
        start = i + 1;
      }
      depth++;
    } else if (text[i] === "}") {
      depth--;
      if (depth === 0) {
        out.push({ prelude, body: text.slice(start, i) });
        start = i + 1;
      }
    }
  }
  return out;
}

/**
 * Declaraciones de primer nivel (fuera de @media) cuyo selector, o alguno de su lista
 * separada por comas, es exactamente `selector`. Si aparece varias veces, gana la última.
 */
export function declarations(source: string, selector: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const { prelude, body } of topLevelBlocks(source)) {
    if (prelude.startsWith("@") || !prelude.split(",").map(squash).includes(squash(selector))) continue;
    for (const decl of body.split(";")) {
      const colon = decl.indexOf(":");
      if (colon < 0) continue;
      out[squash(decl.slice(0, colon))] = squash(decl.slice(colon + 1));
    }
  }
  return out;
}
