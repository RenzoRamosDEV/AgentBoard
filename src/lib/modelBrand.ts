/** Marca de un modelo y orden dentro de ella, para la tabla de precios. */

export const BRANDS = ["claude", "gpt", "opencode", "other"] as const;

export type Brand = (typeof BRANDS)[number];

const OPENAI = /^(gpt-|codex-|o\d+(-|$))/;

/** Claude y OpenAI se reconocen por el nombre; el resto, por haberse usado desde OpenCode. */
export function brandOf({ model, opencode }: { model: string; opencode: boolean }): Brand {
  if (model.startsWith("claude-")) return "claude";
  if (OPENAI.test(model)) return "gpt";
  return opencode ? "opencode" : "other";
}

interface Parts {
  /** Posición de la familia dentro de la marca; a igual posición manda el nombre. */
  rank: number;
  family: string;
  version: number[];
  variantRank: number;
  variant: string;
}

const CLAUDE_FAMILIES = ["fable", "mythos", "opus", "sonnet", "haiku"];
/** La cadena vacía es el modelo base, sin variante. */
const GPT_VARIANTS = ["astra", "sol", "terra", "luna", "pro", "", "mini", "nano"];
/** Posición de los nombres que no encajan en la forma de su marca: detrás de todos. */
const UNKNOWN = 99;

const position = (list: string[], x: string) => {
  const i = list.indexOf(x);
  return i < 0 ? list.length : i;
};

const numbers = (v: string) => v.split(".").map(Number);

const unknown = (model: string): Parts => ({ rank: UNKNOWN, family: model, version: [], variantRank: 0, variant: "" });

function claudeParts(model: string): Parts {
  // La misma forma que reconoce `modelName`: `claude-3-5-haiku` o `claude-haiku-4-5`.
  const m = model.match(/^claude-(?:(\d+)-(\d+)-)?([a-z]+)(?:-(\d+))?(?:-(\d+))?$/);
  if (!m) return unknown(model);
  const [, oldMajor, oldMinor, family, major, minor] = m;
  const version = (oldMajor ? [oldMajor, oldMinor] : [major, minor]).filter(Boolean).map(Number);
  return { rank: position(CLAUDE_FAMILIES, family), family, version, variantRank: 0, variant: "" };
}

function gptParts(model: string): Parts {
  const variantParts = (rank: number, family: string, version: number[], variant: string): Parts => ({
    rank,
    family,
    version,
    variantRank: position(GPT_VARIANTS, variant),
    variant,
  });
  const gpt = model.match(/^gpt-(\d+(?:\.\d+)*)-?(.*)$/);
  if (gpt) return variantParts(0, "gpt", numbers(gpt[1]), gpt[2]);
  const o = model.match(/^o(\d+)(?:-(.*))?$/);
  if (o) return variantParts(1, "o", numbers(o[1]), o[2] ?? "");
  const codex = model.match(/^codex-(.*)$/);
  if (codex) return variantParts(2, "codex", [], codex[1]);
  return unknown(model);
}

/** Para las demás marcas la familia es lo que va antes del primer número. */
function otherParts(model: string): Parts {
  const m = model.match(/^(\D*?)-?(\d+(?:\.\d+)*)-?(.*)$/);
  if (!m) return { rank: 0, family: model, version: [], variantRank: 0, variant: "" };
  return { rank: 0, family: m[1], version: numbers(m[2]), variantRank: 0, variant: m[3] };
}

/** De la versión más nueva a la más vieja, número a número (`5.10` es posterior a `5.9`). */
function newestFirst(a: number[], b: number[]): number {
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    const d = (b[i] ?? 0) - (a[i] ?? 0);
    if (d) return d;
  }
  return 0;
}

/** Comparador de nombres de modelo de una misma marca: familia, versión y variante. */
export function compareModels(brand: Brand): (a: string, b: string) => number {
  const parts = brand === "claude" ? claudeParts : brand === "gpt" ? gptParts : otherParts;
  return (a, b) => {
    const x = parts(a);
    const y = parts(b);
    return (
      x.rank - y.rank ||
      x.family.localeCompare(y.family) ||
      newestFirst(x.version, y.version) ||
      x.variantRank - y.variantRank ||
      x.variant.localeCompare(y.variant) ||
      a.localeCompare(b)
    );
  };
}
