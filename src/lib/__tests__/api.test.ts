// @vitest-environment jsdom
import { afterEach, describe, expect, it } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { api, tzName } from "../api";

/** IPC falso: guarda cada comando con sus argumentos y responde lo que diga `reply`. */
function fakeIpc(reply: (cmd: string) => unknown = () => null) {
  const calls: { cmd: string; args: unknown }[] = [];
  mockIPC((cmd, args) => {
    calls.push({ cmd, args });
    return reply(cmd);
  });
  return calls;
}

afterEach(() => clearMocks());

describe("contratos nuevos de api", () => {
  const filter = { from: 1, agents: ["codex"] };

  it("gitOverview pide get_git_overview con el filtro y la zona", async () => {
    const calls = fakeIpc(() => ({ repos: 0 }));
    expect(await api.gitOverview(filter)).toEqual({ repos: 0 });
    expect(calls).toEqual([{ cmd: "get_git_overview", args: { filter, tz: tzName() } }]);
  });

  it("githubProfile pide get_github_profile con force, falso por defecto", async () => {
    const calls = fakeIpc();
    expect(await api.githubProfile()).toBeNull();
    await api.githubProfile(true);
    expect(calls).toEqual([
      { cmd: "get_github_profile", args: { force: false } },
      { cmd: "get_github_profile", args: { force: true } },
    ]);
  });

  it("insights pide get_insights con el filtro y la zona", async () => {
    const calls = fakeIpc(() => []);
    expect(await api.insights(filter)).toEqual([]);
    expect(calls).toEqual([{ cmd: "get_insights", args: { filter, tz: tzName() } }]);
  });
});
