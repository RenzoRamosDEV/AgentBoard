import { describe, expect, it } from "vitest";
import { agentStyle, byStackOrder, STACK_ORDER } from "../agents";

describe("agentStyle", () => {
  it.each([
    ["claude-code", "CC", "var(--cat-1)"],
    ["codex", "CX", "var(--cat-2)"],
    ["copilot", "CP", "var(--cat-3)"],
    ["gemini", "GM", "var(--cat-4)"],
    ["opencode", "OC", "var(--cat-5)"],
    ["cursor", "CR", "var(--cat-6)"],
  ])("%s → %s sobre %s", (id, mono, color) => expect(agentStyle(id)).toEqual({ mono, color }));

  it("desconocido: dos primeras letras en mayúscula sobre --cat-7", () => {
    expect(agentStyle("aider")).toEqual({ mono: "AI", color: "var(--cat-7)" });
    expect(agentStyle("x")).toEqual({ mono: "X", color: "var(--cat-7)" });
  });
});

describe("orden de apilado", () => {
  it("Claude Code, Codex, Copilot, Gemini, OpenCode y después el resto por nombre", () => {
    expect(STACK_ORDER).toEqual(["claude-code", "codex", "copilot", "gemini", "opencode"]);
    expect(["zed", "opencode", "aider", "claude-code", "codex"].sort(byStackOrder)).toEqual(["claude-code", "codex", "opencode", "aider", "zed"]);
  });
});
