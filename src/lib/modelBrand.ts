/** Marca de un modelo y orden dentro de ella, para la tabla de precios. */

/** Clave de la marca: la de la tabla o, si no la conoce, la primera palabra del nombre. */
export type Brand = string;

const OPENAI = /^(gpt-|codex-|o\d+(-|$))/;

/** Las marcas conocidas, por cómo empieza el nombre del modelo. */
const KNOWN: { brand: Brand; name: string; pattern: RegExp }[] = [
  { brand: "claude", name: "Claude", pattern: /^claude-/ },
  { brand: "gpt", name: "GPT", pattern: OPENAI },
  { brand: "gemini", name: "Gemini", pattern: /^gem(ini|ma)/ },
  { brand: "deepseek", name: "DeepSeek", pattern: /^deepseek/ },
  { brand: "grok", name: "Grok", pattern: /^grok/ },
  { brand: "qwen", name: "Qwen", pattern: /^qwen/ },
  { brand: "kimi", name: "Kimi", pattern: /^(kimi|moonshot)/ },
  { brand: "glm", name: "GLM", pattern: /^glm/ },
  { brand: "mistral", name: "Mistral", pattern: /^(mistral|codestral|devstral)/ },
  { brand: "llama", name: "Llama", pattern: /^llama/ },
];

const position = (list: string[], x: string) => {
  const i = list.indexOf(x);
  return i < 0 ? list.length : i;
};

/** Claude y GPT van delante; el resto, en orden alfabético para que los grupos no cambien de sitio con el uso. */
const PINNED: Brand[] = ["claude", "gpt"];

/** El nombre sin el prefijo del proveedor o del enrutador (`openrouter/deepseek/deepseek-chat`). */
const bareName = (model: string) => model.slice(model.lastIndexOf("/") + 1).toLowerCase();

/** La marca sale del nombre del modelo, no del agente que lo usó. */
export function brandOf(model: string): Brand {
  const name = bareName(model);
  return KNOWN.find((k) => k.pattern.test(name))?.brand ?? name.match(/\p{L}+/u)?.[0] ?? name;
}

/** Las marcas son nombres propios y no se traducen. */
export function brandName(brand: Brand): string {
  return KNOWN.find((k) => k.brand === brand)?.name ?? brand.charAt(0).toUpperCase() + brand.slice(1);
}

export function compareBrands(a: Brand, b: Brand): number {
  return position(PINNED, a) - position(PINNED, b) || a.localeCompare(b);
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
    const x = parts(bareName(a));
    const y = parts(bareName(b));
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
