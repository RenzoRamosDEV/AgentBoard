import { describe, expect, it } from "vitest";
import { ppDelta, relDelta, signedDelta } from "../delta";

describe("relDelta", () => {
  it("coste al alza es desfavorable", () => {
    expect(relDelta(118, 100, false)).toEqual({ text: "▲ 18%", tone: "bad" });
  });
  it("ahorro a la baja es desfavorable", () => {
    expect(relDelta(90, 100, true)).toEqual({ text: "▼ 10%", tone: "bad" });
  });
  it("sin anterior es nuevo", () => {
    expect(relDelta(5, 0, false)).toEqual({ text: "nuevo", tone: "neutral" });
    expect(relDelta(0, 0, false)).toBeNull();
  });
  it("sin cambio", () => {
    expect(relDelta(100, 100.2, false)).toEqual({ text: "= 0%", tone: "neutral" });
  });
});

describe("ppDelta", () => {
  it("cache hit a la baja en puntos", () => {
    expect(ppDelta(0.964, 0.976, true)).toEqual({ text: "▼ 1.2 pp", tone: "bad" });
  });
});

describe("signedDelta", () => {
  it.each([
    [110.7, 100, { text: "+10.7%", up: true, tone: "bad" }],
    [83.3, 100, { text: "-16.7%", up: false, tone: "good" }],
    [100, 100, { text: "+0.0%", up: true, tone: "neutral" }],
    [99.96, 100, { text: "+0.0%", up: true, tone: "neutral" }],
    [99.94, 100, { text: "-0.1%", up: false, tone: "good" }],
    [5, -10, { text: "+150.0%", up: true, tone: "bad" }],
  ])("%s frente a %s", (cur, prev, expected) => {
    expect(signedDelta(cur, prev, false)).toEqual(expected);
  });

  it("sin preferencia el tono es neutro", () => {
    expect(signedDelta(120, 100, null)?.tone).toBe("neutral");
    expect(signedDelta(120, 100, true)?.tone).toBe("good");
  });

  it("sin valor anterior no hay variación", () => {
    expect(signedDelta(5, 0, false)).toBeNull();
  });
});
