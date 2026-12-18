import { describe, expect, it } from "vitest";
import { fmt, modelName } from "../format";
import { loadLanguage, setLang } from "../i18n";

describe("modelName", () => {
  it("acorta modelos de Claude", () => {
    expect(modelName("claude-opus-5-5")).toBe("Opus 5.5");
    expect(modelName("claude-sonnet-4-5")).toBe("Sonnet 4.5");
    expect(modelName("claude-fable-5-1")).toBe("Fable 5.1");
    expect(modelName("claude-haiku-4-5")).toBe("Haiku 4.5");
  });
  it("pone nombre legible a otras familias conocidas", () => {
    expect(modelName("gpt-5-codex")).toBe("GPT-5 Codex");
    expect(modelName("gpt-4.1-mini")).toBe("GPT-4.1 Mini");
    expect(modelName("gemini-2.5-pro")).toBe("Gemini 2.5 Pro");
    expect(modelName("gemini-3.1-pro-preview")).toBe("Gemini 3.1 Pro Preview");
    expect(modelName("deepseek-v3")).toBe("DeepSeek V3");
    expect(modelName("glm-5.2")).toBe("GLM 5.2");
  });
  it("deja intactos los desconocidos", () => {
    expect(modelName("big-pickle")).toBe("big-pickle");
    expect(modelName("modelo-local")).toBe("modelo-local");
    expect(modelName("openai/gpt-5")).toBe("openai/gpt-5");
    expect(modelName("gpt")).toBe("gpt");
  });
});

describe("duraciones", () => {
  it("formatea minutos y horas", () => {
    expect(fmt.duration(20_000)).toBe("< 1 min");
    expect(fmt.duration(42 * 60_000)).toBe("42 min");
    expect(fmt.duration(155 * 60_000)).toBe("2 h 35 min");
    expect(fmt.duration(120 * 60_000)).toBe("2 h");
  });
  it("formatea latencias", () => {
    expect(fmt.ms(180)).toBe("180 ms");
    expect(fmt.ms(2100)).toBe("2.1 s");
    expect(fmt.ms(38_000)).toBe("38 s");
    expect(fmt.ms(130_000)).toBe("2 m 10 s");
  });
});

describe("formato del nuevo diseño", () => {
  it.each(["es", "en", "pt", "fr"] as const)("dinero con formato estadounidense en %s", async (lang) => {
    await loadLanguage(lang);
    setLang(lang);
    expect(fmt.usd(1234.5)).toBe("$1,234.50");
    expect(fmt.int(3214)).toBe("3,214");
  });

  it.each([
    [0, "0"],
    [950, "950"],
    [141_000, "141 k"],
    [141_499, "141 k"],
    [9_200_000, "9.2 M"],
    [12_000_000, "12 M"],
    [1_500_000_000, "1.5 B"],
  ])("tokens %s → %s", (n, out) => expect(fmt.tokens(n)).toBe(out));

  it("fecha relativa de un commit", async () => {
    setLang("es");
    const now = new Date(2026, 11, 12, 21, 0).getTime();
    expect(fmt.commitDate(new Date(2026, 11, 12, 20, 41).getTime(), now)).toBe("hoy 20:41");
    expect(fmt.commitDate(new Date(2026, 11, 11, 17, 20).getTime(), now)).toBe("ayer 17:20");
    expect(fmt.commitDate(new Date(2026, 11, 11, 0, 0).getTime(), new Date(2026, 11, 12, 0, 5).getTime())).toBe("ayer 00:00");
    expect(fmt.commitDate(new Date(2026, 11, 10, 23, 59).getTime(), now)).toBe("10 dic 23:59");
    await loadLanguage("en");
    setLang("en");
    expect(fmt.commitDate(new Date(2026, 11, 12, 8, 5).getTime(), now)).toBe("today 08:05");
  });
});

describe("día de la semana corto", () => {
  it.each([
    ["es", "dom", "sáb"],
    ["en", "Sun", "Sat"],
    ["pt", "dom", "sáb"],
    ["fr", "dim", "sam"],
  ] as const)("en %s, sin punto final", async (lang, sunday, saturday) => {
    await loadLanguage(lang);
    setLang(lang);
    expect(fmt.weekday(new Date(2026, 11, 13).getTime())).toBe(sunday);
    expect(fmt.weekday(new Date(2026, 11, 5, 23, 59).getTime())).toBe(saturday);
    setLang("es");
  });
});
