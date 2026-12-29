// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { PullRequestDetail } from "../PullRequestDetail";
import { backend, renderScreen, resetAll, SETTINGS } from "../../__tests__/harness";
import { loadLanguage, setLang } from "../../../lib/i18n";
import { fmt } from "../../../lib/format";
import { queryStore } from "../../../lib/query";
import type { PullRequestDetail as Detail } from "../../../lib/api";

beforeEach(resetAll);

const PULL = { owner: "octo", repo: "hello", number: 12, title: "feat: modo oscuro" };
const CREATED = 1_796_990_400_000;
const UPDATED = 1_797_076_800_000;

const detail = (over: Partial<Detail> = {}): Detail => ({
  owner: "octo",
  repo: "hello",
  number: 12,
  title: "feat: modo oscuro",
  state: "open",
  draft: false,
  author: "hubot",
  head: "feat/oscuro",
  base: "main",
  createdAt: CREATED,
  updatedAt: UPDATED,
  labels: [{ name: "enhancement", color: "a2eeef" }],
  body: "## Qué\n\nAñade el **modo oscuro**.\n\n<script>alert(1)</script>",
  url: "https://github.com/octo/hello/pull/12",
  comments: [
    { kind: "comment", author: "octocat", createdAt: CREATED + 3_600_000, body: "¿Puedes añadir *pruebas*?", path: null },
    { kind: "review", author: null, createdAt: CREATED + 7_200_000, body: "No contrasta.", path: "src/theme.ts" },
  ],
  files: [
    { filename: "src/theme.ts", status: "modified", additions: 10, deletions: 2, patch: "@@ -1 +1 @@\n-const a = 1;\n+const a = 2;", truncated: false },
    { filename: "assets/logo.png", status: "added", additions: 0, deletions: 0, patch: null, truncated: false },
    { filename: "big.lock", status: "modified", additions: 9000, deletions: 5, patch: "+x\n+y", truncated: true },
  ],
  filesTruncated: false,
  fetchedAt: UPDATED,
  stale: false,
  ...over,
});

const open = (over: Partial<Detail> = {}) => {
  const calls = backend({ get_pull_request_detail: () => detail(over) });
  const utils = renderScreen(PullRequestDetail, { settings: SETTINGS, pull: PULL });
  return { calls, ...utils };
};

describe("PullRequestDetail", () => {
  it("pide el detalle de la PR de la vista", async () => {
    const { calls } = open();
    await screen.findByRole("heading", { level: 1 });
    expect(calls).toContainEqual({ cmd: "get_pull_request_detail", args: { owner: "octo", repo: "hello", number: 12, force: false } });
  });

  it("cabecera: título, estado, autor, ramas, fechas y etiquetas", async () => {
    open({ draft: true });
    const h1 = await screen.findByRole("heading", { level: 1 });
    expect(h1.textContent).toBe("feat: modo oscuro #12");
    expect(screen.getByText("Abierta").className).toContain("chip-success");
    expect(screen.getByText("Borrador").className).toContain("chip");
    expect(screen.getByText("octo/hello")).toBeTruthy();
    expect(screen.getByText("hubot")).toBeTruthy();
    expect(screen.getByText("feat/oscuro → main")).toBeTruthy();
    expect(screen.getByText(fmt.dateTime(CREATED))).toBeTruthy();
    expect(screen.getByText(fmt.dateTime(UPDATED))).toBeTruthy();
    expect(screen.getByText("enhancement")).toBeTruthy();
  });

  it.each([
    ["merged", "Fusionada", "chip-info"],
    ["closed", "Cerrada", "chip-neutral"],
  ])("estado %s", async (state, label, tone) => {
    open({ state });
    expect((await screen.findByText(label)).className).toContain(tone);
  });

  it("la descripción se pinta como Markdown sin interpretar HTML", async () => {
    const { container } = open();
    const section = within((await screen.findByRole("heading", { name: "Descripción" })).closest("section")!);
    expect(section.getByRole("heading", { name: "Qué" })).toBeTruthy();
    expect(section.getByText("modo oscuro").tagName).toBe("STRONG");
    expect(section.getByText("<script>alert(1)</script>")).toBeTruthy();
    expect(container.querySelector("script")).toBeNull();
  });

  it("sin descripción lo dice", async () => {
    open({ body: null });
    expect(await screen.findByText("Sin descripción.")).toBeTruthy();
  });

  it("conversación y comentarios de revisión con autor, fecha y archivo", async () => {
    open();
    const section = within((await screen.findByRole("heading", { name: "Conversación (2)" })).closest("section")!);
    expect(section.getByText("octocat")).toBeTruthy();
    expect(section.getByText("pruebas").tagName).toBe("EM");
    expect(section.getByText(fmt.dateTime(CREATED + 3_600_000))).toBeTruthy();
    expect(section.getByText("src/theme.ts")).toBeTruthy();
    expect(section.getByText("Revisión")).toBeTruthy();
    expect(section.getByText("(desconocido)")).toBeTruthy();
  });

  it("sin comentarios lo dice", async () => {
    open({ comments: [] });
    expect(await screen.findByText("Nadie ha comentado todavía.")).toBeTruthy();
  });

  it("archivos con líneas añadidas y quitadas y el diff plegado", async () => {
    open();
    const section = within((await screen.findByRole("heading", { name: "Archivos cambiados (3)" })).closest("section")!);
    expect(section.getByText("+9,010")).toBeTruthy();
    expect(section.getByText("−7")).toBeTruthy();
    const theme = section.getByText("src/theme.ts").closest("details")!;
    expect(within(theme).getByText("+10")).toBeTruthy();
    expect(within(theme).getByText("−2")).toBeTruthy();
    expect(theme.open).toBe(false);
    // Plegado no pinta las líneas del diff; se pintan al desplegarlo.
    expect(theme.querySelector(".diff")).toBeNull();
    act(() => {
      theme.open = true;
      fireEvent(theme, new Event("toggle"));
    });
    expect(theme.querySelector(".diff-add")!.textContent).toBe("+const a = 2;");
    expect(theme.querySelector(".diff-del")!.textContent).toBe("-const a = 1;");
    expect(within(section.getByText("assets/logo.png").closest("details")!).getByText("Sin diff: archivo binario o demasiado grande.")).toBeTruthy();
  });

  it("al volver a plegar un archivo deja de pintar su diff", async () => {
    open();
    const theme = (await screen.findByText("src/theme.ts", { selector: ".ellipsis" })).closest("details")!;
    act(() => {
      theme.open = true;
      fireEvent(theme, new Event("toggle"));
    });
    expect(theme.querySelector(".diff")).not.toBeNull();
    act(() => {
      theme.open = false;
      fireEvent(theme, new Event("toggle"));
    });
    expect(theme.querySelector(".diff")).toBeNull();
  });

  it("al pulsar el archivo para desplegarlo pinta el diff sin esperar al evento toggle", async () => {
    open();
    const summary = (await screen.findByText("src/theme.ts", { selector: ".ellipsis" })).closest("summary")!;
    fireEvent.click(summary);
    expect(summary.parentElement!.querySelector(".diff-add")!.textContent).toBe("+const a = 2;");
  });

  it("un diff recortado enlaza a GitHub", async () => {
    const { calls } = open();
    const big = within((await screen.findByText("big.lock")).closest("details")!);
    expect(big.getByText("Diff recortado.")).toBeTruthy();
    fireEvent.click(big.getByRole("button", { name: "Ver en GitHub" }));
    await waitFor(() => expect(calls).toContainEqual({ cmd: "github_open", args: { target: "pull:octo/hello/12" } }));
  });

  it("con más archivos de los que se leen lo avisa", async () => {
    open({ filesTruncated: true });
    expect(await screen.findByText("GitHub solo devuelve los primeros 3,000 archivos.")).toBeTruthy();
  });

  it("«Mergear» abre la PR en GitHub; cerrada solo «Abrir en GitHub»", async () => {
    const { calls, unmount } = open();
    fireEvent.click(await screen.findByRole("button", { name: "Mergear" }));
    await waitFor(() => expect(calls).toContainEqual({ cmd: "github_open", args: { target: "pull:octo/hello/12" } }));
    unmount();
    queryStore.clear();
    open({ state: "merged" });
    expect(await screen.findByRole("button", { name: "Abrir en GitHub" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Mergear" })).toBeNull();
  });

  it("copia sin conexión: lo avisa", async () => {
    open({ stale: true });
    expect(await screen.findByText("Sin conexión con GitHub: se muestra la última copia")).toBeTruthy();
  });

  it("no encontrada: explica que puede ser privada", async () => {
    backend({
      get_pull_request_detail: () => {
        throw "not_found";
      },
    });
    renderScreen(PullRequestDetail, { settings: SETTINGS, pull: PULL });
    expect(await screen.findByText("No se encontró la pull request o la cuenta de GitHub conectada no tiene acceso.")).toBeTruthy();
  });

  it("sin red ofrece reintentar forzando la descarga", async () => {
    let fail = true;
    const calls = backend({
      get_pull_request_detail: () => {
        if (fail) throw "offline";
        return detail();
      },
    });
    renderScreen(PullRequestDetail, { settings: SETTINGS, pull: PULL });
    expect(await screen.findByText("No se pudo conectar con GitHub")).toBeTruthy();
    fail = false;
    fireEvent.click(screen.getByRole("button", { name: "Reintentar" }));
    expect(await screen.findByRole("heading", { level: 1 })).toBeTruthy();
    expect(calls.filter((c) => c.cmd === "get_pull_request_detail").at(-1)!.args.force).toBe(true);
  });

  it("traducido al inglés", async () => {
    await loadLanguage("en");
    setLang("en");
    open();
    expect(await screen.findByRole("button", { name: "Merge" })).toBeTruthy();
    expect(screen.getByText("Open")).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Description" })).toBeTruthy();
  });
});
