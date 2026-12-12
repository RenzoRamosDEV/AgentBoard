import { describe, expect, it } from "vitest";
import { errorRate, HIGH_ERROR_RATE, pct1 } from "../tools/Tools";
import { isGithubLogin, parseUsd } from "../settings/Settings";
import { errorCode } from "../overview/GithubPanel";

describe("límites", () => {
  it("tasa de error: exactamente 10 % no es alta; sin llamadas es 0", () => {
    expect(errorRate({ calls: 10, errors: 1 }) > HIGH_ERROR_RATE).toBe(false);
    expect(errorRate({ calls: 100, errors: 11 }) > HIGH_ERROR_RATE).toBe(true);
    expect(errorRate({ calls: 0, errors: 0 })).toBe(0);
    expect(pct1(0.0416)).toBe("4.2%");
  });

  it.each([
    ["a", true],
    ["a".repeat(39), true],
    ["a".repeat(40), false],
    ["", false],
    ["-octo", false],
    ["octo-", false],
    ["oc--to", false],
    ["oc-to", true],
    ["oc_to", false],
  ])("usuario de GitHub %s → %s", (login, ok) => expect(isGithubLogin(login)).toBe(ok));

  it.each([
    ["", null],
    ["  ", null],
    ["0", undefined],
    ["-3", undefined],
    ["abc", undefined],
    ["0.01", 0.01],
    ["12,5", 12.5],
    ["$40", 40],
  ])("importe %j → %s", (text, v) => expect(parseUsd(text)).toBe(v));

  it("código de error de GitHub dentro del texto", () => {
    expect(errorCode("github error: rate_limited")).toBe("rate_limited");
    expect(errorCode("boom")).toBeNull();
  });
});
