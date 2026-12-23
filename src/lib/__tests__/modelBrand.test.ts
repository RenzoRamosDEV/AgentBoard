import { describe, expect, it } from "vitest";
import { brandName, brandOf, compareBrands, compareModels, type Brand } from "../modelBrand";

const sorted = (b: Brand, models: string[]) => [...models].sort(compareModels(b));
const group = (models: string[]) => {
  const brands = [...new Set(models.map(brandOf))].sort(compareBrands);
  return brands.map((b) => [brandName(b), models.filter((m) => brandOf(m) === b)]);
};

describe("brandOf", () => {
  it.each([
    ["claude-sonnet-5-5", "claude", "Claude"],
    ["gpt-6.2-sol", "gpt", "GPT"],
    ["gpt-4o", "gpt", "GPT"],
    ["o3", "gpt", "GPT"],
    ["o4-mini", "gpt", "GPT"],
    ["codex-mini-latest", "gpt", "GPT"],
    ["gemini-2.5-pro", "gemini", "Gemini"],
    ["gemma3:4b", "gemini", "Gemini"],
    ["deepseek-v4.1-flash-free", "deepseek", "DeepSeek"],
    ["grok-code", "grok", "Grok"],
    ["qwen3-coder", "qwen", "Qwen"],
    ["kimi-k2", "kimi", "Kimi"],
    ["moonshot-v1-8k", "kimi", "Kimi"],
    ["glm-4.6", "glm", "GLM"],
    ["mistral-large", "mistral", "Mistral"],
    ["codestral-2501", "mistral", "Mistral"],
    ["devstral-small", "mistral", "Mistral"],
    ["llama3.1:8b", "llama", "Llama"],
  ])("reconoce la marca de %s", (model, key, name) => {
    expect(brandOf(model)).toBe(key);
    expect(brandName(brandOf(model))).toBe(name);
  });

  it("ignora el prefijo del proveedor o del enrutador", () => {
    expect(brandOf("openrouter/deepseek/deepseek-chat")).toBe("deepseek");
    expect(brandOf("anthropic/claude-opus-5-5")).toBe("claude");
    expect(brandOf("openai/gpt-6.2-astra")).toBe("gpt");
    expect(brandOf("deepseek/muse-spark-1.3")).toBe("muse");
    expect(brandOf("groq/moonshot-v1-8k")).toBe("kimi");
    expect(brandOf("openai/o3")).toBe("gpt");
  });

  it("una marca desconocida es la primera palabra del nombre, con mayúscula", () => {
    expect(brandOf("muse-spark-1.3")).toBe("muse");
    expect(brandName("muse")).toBe("Muse");
    expect(brandOf("big_pickle")).toBe("big");
    expect(brandOf("_nova-7")).toBe("nova");
    expect(brandOf("tiny-llama-2")).toBe("tiny");
    expect(brandOf("my-deepseek-tune")).toBe("my");
    expect(brandOf("claudette-1")).toBe("claudette");
  });

  it("un nombre que empieza por «o» no es de la serie o", () => {
    expect(brandOf("opus-local")).toBe("opus");
    expect(brandOf("o")).toBe("o");
    expect(brandOf("o1")).toBe("gpt");
  });

  it("no distingue mayúsculas", () => {
    expect(brandOf("Claude-Opus-5")).toBe("claude");
    expect(brandOf("MUSE-Wonder-1.0")).toBe("muse");
    expect(brandOf("DeepSeek-R2")).toBe("deepseek");
  });

  it("sin ninguna palabra, el nombre entero es su propia marca", () => {
    expect(brandOf("1234")).toBe("1234");
    expect(brandName("1234")).toBe("1234");
    expect(brandOf("4.5-7")).toBe("4.5-7");
  });

  it("nunca hay un grupo comodín", () => {
    for (const m of ["big-pickle", "x", "1234", "modelo-local"]) {
      expect(["other", "opencode"]).not.toContain(brandOf(m));
      expect(["Otros", "OpenCode"]).not.toContain(brandName(brandOf(m)));
    }
  });
});

describe("compareBrands", () => {
  it("Claude y GPT primero y el resto en orden alfabético", () => {
    expect(["muse", "gpt", "deepseek", "claude", "gemini", "big"].sort(compareBrands)).toEqual(["claude", "gpt", "big", "deepseek", "gemini", "muse"]);
    expect(["gpt", "claude"].sort(compareBrands)).toEqual(["claude", "gpt"]);
    expect(["aaa", "gpt"].sort(compareBrands)).toEqual(["gpt", "aaa"]);
  });

  it("agrupa los modelos de ejemplo cada uno con su marca", () => {
    const models = ["muse-wonder-1.0", "claude-haiku-5-5", "deepseek-v4.1-flash-free", "gpt-6.2-sol", "muse-ember-1.1-free", "claude-opus-5-5", "muse-spark-1.3", "gpt-6.2-astra", "claude-sonnet-5-5"];
    expect(group(models)).toEqual([
      ["Claude", ["claude-haiku-5-5", "claude-opus-5-5", "claude-sonnet-5-5"]],
      ["GPT", ["gpt-6.2-sol", "gpt-6.2-astra"]],
      ["DeepSeek", ["deepseek-v4.1-flash-free"]],
      ["Muse", ["muse-wonder-1.0", "muse-ember-1.1-free", "muse-spark-1.3"]],
    ]);
  });
});

describe("compareModels", () => {
  it("ordena las familias de Claude y cada familia de la más nueva a la más vieja", () => {
    expect(sorted("claude", ["claude-haiku-5-5", "claude-opus-4-8", "claude-opus-5-5", "claude-opus-5"])).toEqual([
      "claude-opus-5-5",
      "claude-opus-5",
      "claude-opus-4-8",
      "claude-haiku-5-5",
    ]);
    expect(sorted("claude", ["claude-haiku-4-5", "claude-sonnet-5", "claude-mythos-5", "claude-opus-5", "claude-fable-5"])).toEqual([
      "claude-fable-5",
      "claude-mythos-5",
      "claude-opus-5",
      "claude-sonnet-5",
      "claude-haiku-4-5",
    ]);
  });

  it("entiende el nombre antiguo de Claude", () => {
    expect(sorted("claude", ["claude-3-5-haiku", "claude-haiku-4-5"])).toEqual(["claude-haiku-4-5", "claude-3-5-haiku"]);
  });

  it("deja detrás una familia o un nombre de Claude que no conoce", () => {
    expect(sorted("claude", ["claude-instant", "claude-3-opus", "claude-nova-6", "claude-haiku-4-5"])).toEqual([
      "claude-haiku-4-5",
      "claude-instant",
      "claude-nova-6",
      "claude-3-opus",
    ]);
  });

  it("compara las versiones de GPT como números", () => {
    expect(sorted("gpt", ["o3", "gpt-5.4-mini", "gpt-6-astra", "gpt-5.4", "gpt-6.2-sol"])).toEqual([
      "gpt-6.2-sol",
      "gpt-6-astra",
      "gpt-5.4",
      "gpt-5.4-mini",
      "o3",
    ]);
    expect(sorted("gpt", ["gpt-5.9", "gpt-5.10"])).toEqual(["gpt-5.10", "gpt-5.9"]);
  });

  it("a igual versión sigue el orden de variantes", () => {
    const expected = ["gpt-6-astra", "gpt-6-sol", "gpt-6-terra", "gpt-6-luna", "gpt-6-pro", "gpt-6", "gpt-6-mini", "gpt-6-nano", "gpt-6-codex", "gpt-6-codex-mini"];
    expect(sorted("gpt", [...expected].reverse())).toEqual(expected);
  });

  it("pone la serie o y codex detrás de gpt, y lo que no encaja al final", () => {
    expect(sorted("gpt", ["codex-mini-latest", "o3", "gpt-oss", "o3-pro", "o4-mini", "gpt-4o", "gpt-5"])).toEqual([
      "gpt-5",
      "gpt-4o",
      "o4-mini",
      "o3-pro",
      "o3",
      "codex-mini-latest",
      "gpt-oss",
    ]);
  });

  it("en las demás marcas las familias van en orden alfabético", () => {
    expect(sorted("gemini", ["gemini-2.5-pro", "gemma3:4b", "gemini-3.8-flash"])).toEqual(["gemini-3.8-flash", "gemini-2.5-pro", "gemma3:4b"]);
    expect(sorted("muse", ["muse-wonder-1.0", "muse-ember-1.1-free", "muse-spark-1.3"])).toEqual(["muse-ember-1.1-free", "muse-spark-1.3", "muse-wonder-1.0"]);
  });

  it("ordena igual con el prefijo del proveedor", () => {
    expect(sorted("claude", ["anthropic/claude-haiku-5-5", "anthropic/claude-opus-5-5"])).toEqual(["anthropic/claude-opus-5-5", "anthropic/claude-haiku-5-5"]);
    expect(sorted("gpt", ["openai/gpt-6.2-sol", "openai/gpt-6.2-astra"])).toEqual(["openai/gpt-6.2-astra", "openai/gpt-6.2-sol"]);
  });
});
