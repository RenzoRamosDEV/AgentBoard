import { describe, expect, it } from "vitest";
import { BRANDS, brandOf, compareModels, type Brand } from "../modelBrand";

const brand = (model: string, opencode = false) => brandOf({ model, opencode });
const sorted = (b: Brand, models: string[]) => [...models].sort(compareModels(b));

describe("brandOf", () => {
  it("los grupos van Claude, GPT, OpenCode y Otros", () => {
    expect(BRANDS).toEqual(["claude", "gpt", "opencode", "other"]);
  });

  it("Claude y OpenAI mandan aunque se usen desde OpenCode", () => {
    expect(brand("claude-sonnet-4-5", true)).toBe("claude");
    expect(brand("gpt-5.4", true)).toBe("gpt");
  });

  it("todo lo de OpenAI es GPT", () => {
    for (const m of ["gpt-6.2-sol", "gpt-4o", "o3", "o4-mini", "codex-mini-latest"]) expect(brand(m), m).toBe("gpt");
  });

  it("el resto depende de haberse usado desde OpenCode", () => {
    expect(brand("big-pickle", true)).toBe("opencode");
    expect(brand("gemini-2.5-pro", true)).toBe("opencode");
    expect(brand("gemini-2.5-pro")).toBe("other");
  });

  it("un nombre que empieza por «o» no es de la serie o", () => {
    expect(brand("opus-local")).toBe("other");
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

  it("en OpenCode y Otros las familias van en orden alfabético", () => {
    for (const b of ["opencode", "other"] as const)
      expect(sorted(b, ["kimi-k2", "gemini-2.5-pro", "big-pickle", "gemini-3.8-flash", "grok-code"])).toEqual([
        "big-pickle",
        "gemini-3.8-flash",
        "gemini-2.5-pro",
        "grok-code",
        "kimi-k2",
      ]);
  });
});
