import { beforeEach, describe, expect, it } from "vitest";
import type { Finding } from "../api";
import { setLang } from "../i18n";
import { insightAction, insightText, severityLabel } from "../insights";

const f = (kind: string, params: Record<string, unknown>, message = "mensaje del backend"): Finding => ({ kind, severity: "warn", params, message });

beforeEach(() => setLang("es"));

describe("insightText", () => {
  it("herramienta que falla", () => {
    expect(insightText(f("tool_errors", { tool: "Bash", rate: 0.18, errors: 90, calls: 500 }))).toEqual({
      title: "Bash falla a menudo",
      text: "Bash falla en el 18% de sus llamadas (90 de 500).",
    });
  });

  it("compactaciones con proyecto y rama", () => {
    expect(insightText(f("compactions", { n: 3, max: 5, project: "atlas-api", branch: "main" })).text).toBe(
      "3 sesiones con 3 o más compactaciones; la peor (5) en atlas-api · main. Divide la tarea o delega en subagentes.",
    );
  });

  it("modelo caro, pico de gasto, caída de caché y modelos sin precio", () => {
    expect(insightText(f("expensive_model", { model: "claude-opus-5-5", cost: 40, saving: 30.5, share: 0.62, cheaper: "claude-sonnet-5" })).text).toBe(
      "El 62% del gasto en exploración y conversación ($40.00) va a claude-opus-5-5. Con claude-sonnet-5 costaría ≈ $30.50 menos.",
    );
    expect(insightText(f("spend_spike", { ts: new Date(2026, 11, 4).getTime(), cost: 31.2, times: 3.4, mean: 9.1 })).text).toBe(
      "$31.20 el 4 dic, 3.4× la media diaria ($9.10).",
    );
    expect(insightText(f("cache_drop", { before: 0.976, now: 0.964, pp: 1.2 })).text).toBe("Ha bajado 1.2 puntos frente al periodo anterior (97.6% → 96.4%).");
    expect(insightText(f("unpriced_models", { n: 1, models: "gpt-6-luna", calls: 412 })).text).toBe("412 llamadas de gpt-6-luna cuentan como $0.");
  });

  it("un tipo sin texto propio usa el mensaje del backend", () => {
    expect(insightText(f("project_share", { project: "x" }, "x concentra el 80% del gasto"))).toEqual({ title: "x concentra el 80% del gasto", text: "" });
  });

  it("en inglés", () => {
    setLang("en");
    expect(insightText(f("tool_errors", { tool: "Bash", rate: 0.18, errors: 90, calls: 500 })).title).toBe("Bash fails often");
  });
});

describe("insightAction", () => {
  it.each([
    ["tool_errors", "tools"],
    ["expensive_model", "model"],
    ["cache_drop", "model"],
    ["compactions", "projects"],
    ["spend_spike", "daily"],
    ["unpriced_models", "pricing"],
    ["unpriced", "pricing"],
    ["top_session", null],
  ])("%s → %s", (kind, screen) => expect(insightAction(kind)).toBe(screen));
});

describe("severityLabel", () => {
  it.each([
    ["critical", "Alerta"],
    ["warn", "Aviso"],
    ["info", "Info"],
    ["good", "Bien"],
  ] as const)("%s → %s", (s, label) => expect(severityLabel(s)).toBe(label));
});
