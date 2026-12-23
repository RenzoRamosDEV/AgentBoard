// @vitest-environment jsdom
import { afterEach, describe, expect, expectTypeOf, it } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { api, tzName, type DeviceCode, type GithubAccount, type Settings } from "../api";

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
});

describe("estado de las fuentes", () => {
  it("sourcesStatus pide sources_status y rescanSources lanza rescan_sources, sin argumentos", async () => {
    const status = { sources: [], watcher: { state: "active" } };
    const calls = fakeIpc((cmd) => (cmd === "sources_status" ? status : null));
    expect(await api.sourcesStatus()).toEqual(status);
    await api.rescanSources();
    expect(calls.map((c) => c.cmd)).toEqual(["sources_status", "rescan_sources"]);
  });
});

describe("cuenta de GitHub", () => {
  it("los ajustes ya no llevan el token y sí los emails de la cuenta", () => {
    expectTypeOf<Settings>().not.toHaveProperty("githubToken");
    expectTypeOf<Settings["githubEmails"]>().toEqualTypeOf<string[]>();
    expectTypeOf<GithubAccount>().toEqualTypeOf<{ login: string; emails: string[] }>();
    expectTypeOf<DeviceCode>().toEqualTypeOf<{ userCode: string; verificationUri: string; expiresAt: number }>();
  });

  it("cada función invoca su comando", async () => {
    const calls = fakeIpc((cmd) => (cmd === "github_logout" ? { revokeUrl: "r" } : null));
    await api.githubLoginStart();
    await api.githubLoginWait();
    await api.githubLoginCancel();
    await api.githubAccount();
    expect(await api.githubLogout()).toEqual({ revokeUrl: "r" });
    await api.githubOpen("device");
    await api.githubOpen("revoke");
    expect(calls).toEqual([
      { cmd: "github_login_start", args: {} },
      { cmd: "github_login_wait", args: {} },
      { cmd: "github_login_cancel", args: {} },
      { cmd: "github_account", args: {} },
      { cmd: "github_logout", args: {} },
      { cmd: "github_open", args: { target: "device" } },
      { cmd: "github_open", args: { target: "revoke" } },
    ]);
  });

  it("pull requests: lista, detalle y abrir en GitHub", async () => {
    const calls = fakeIpc(() => null);
    await api.pullRequests({ from: 1 });
    await api.pullRequests({}, true);
    await api.pullRequestDetail("octo", "hello", 12);
    await api.pullRequestDetail("octo", "hello", 12, true);
    await api.openPullRequest("octo", "hello", 12);
    expect(calls).toEqual([
      { cmd: "get_pull_requests", args: { filter: { from: 1 }, force: false } },
      { cmd: "get_pull_requests", args: { filter: {}, force: true } },
      { cmd: "get_pull_request_detail", args: { owner: "octo", repo: "hello", number: 12, force: false } },
      { cmd: "get_pull_request_detail", args: { owner: "octo", repo: "hello", number: 12, force: true } },
      { cmd: "github_open", args: { target: "pull:octo/hello/12" } },
    ]);
  });
});
