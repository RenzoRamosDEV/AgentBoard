import { describe, expect, it } from "vitest";
import { agentStyle, byStackOrder, STACK_ORDER } from "../agents";

describe("agentStyle", () => {
  it.each([
    ["claude-code", "CC", "var(--agent-claude-code)"],
    ["codex", "CX", "var(--agent-codex)"],
    ["copilot", "CP", "var(--agent-copilot)"],
    ["gemini", "GM", "var(--agent-gemini)"],
    ["opencode", "OC", "var(--agent-opencode)"],
    ["cursor", "CR", "var(--agent-cursor)"],
    ["muse-code", "MC", "var(--agent-muse-code)"],
  ])("%s → %s sobre %s", (id, mono, color) => expect(agentStyle(id)).toEqual({ mono, color }));

  it("desconocido: dos primeras letras en mayúscula sobre --agent-unknown", () => {
    expect(agentStyle("aider")).toEqual({ mono: "AI", color: "var(--agent-unknown)" });
    expect(agentStyle("x")).toEqual({ mono: "X", color: "var(--agent-unknown)" });
  });
});

describe("orden de apilado", () => {
  it("Claude Code, Codex, Copilot, Gemini, OpenCode y después el resto por nombre", () => {
    expect(STACK_ORDER).toEqual(["claude-code", "codex", "copilot", "gemini", "opencode"]);
    expect(["zed", "opencode", "aider", "claude-code", "codex"].sort(byStackOrder)).toEqual(["claude-code", "codex", "opencode", "aider", "zed"]);
  });
});
