import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { MACOS_PENDIENTE, withMacosNote } from "../release-assets.mjs";

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8").replace(/\r\n/g, "\n");
const ci = read(".github/workflows/ci.yml");
const release = read(".github/workflows/release.yml");

// Bloque de un job (o de cualquier clave) a la indentación dada, hasta la siguiente clave hermana.
function block(text, key, indent) {
  const lines = text.split("\n");
  const pad = " ".repeat(indent);
  const start = lines.findIndex((l) => l === `${pad}${key}:` || l.startsWith(`${pad}${key}: `));
  if (start < 0) return null;
  const end = lines.findIndex(
    (l, i) => i > start && l.trim() !== "" && !l.trim().startsWith("#") && l.length - l.trimStart().length <= indent,
  );
  return lines.slice(start, end < 0 ? undefined : end).join("\n");
}

const job = (text, name) => block(block(text, "jobs", 0), name, 2);

// Valor de una clave escalar o plegada (`>-`) dentro de un bloque.
function scalar(text, key, indent) {
  const b = block(text, key, indent);
  if (b == null) return null;
  const [first, ...rest] = b.split("\n");
  const inline = first.slice(first.indexOf(":") + 1).trim();
  return inline === ">-" || inline === "|" ? rest.map((l) => l.trim()).join(" ") : inline;
}

// Traduce la expresión de GitHub Actions a JS para evaluarla con un contexto de prueba.
function evaluate(expr, ctx) {
  const js = expr
    .replace(/^\$\{\{|\}\}$/g, "")
    .replace(/contains\(github\.event\.pull_request\.labels\.\*\.name,\s*'([^']+)'\)/g, "ctx.labels.includes('$1')")
    .replace(/needs\.([\w-]+)\.result/g, "ctx.needs['$1']")
    .replace(/\bfromJSON\(/g, "JSON.parse(")
    .replace(/\balways\(\)/g, "true")
    .replace(/!\s*cancelled\(\)/g, "!ctx.cancelled")
    .replace(/\binputs\.(\w+)/g, "ctx.inputs.$1")
    .replace(/\bgithub\.(event_name|workflow)\b/g, "ctx.github.$1")
    .replace(/([^=!])==([^=])/g, "$1===$2")
    .replace(/!=([^=])/g, "!==$1");
  return new Function("ctx", `return (${js});`)(ctx);
}

describe("CI: cuándo se prueba macOS", () => {
  const os = scalar(job(ci, "rust"), "os", 8);
  const matrix = (ctx) =>
    evaluate(os, { inputs: {}, labels: [], github: { event_name: "push", workflow: "CI" }, ...ctx });

  it("workflow_call declara `macos` booleano, desactivado por defecto", () => {
    const input = block(block(ci, "workflow_call", 2), "macos", 6);
    expect(input).toMatch(/type: boolean/);
    expect(input).toMatch(/default: false/);
  });

  it("workflow_dispatch declara `macos` booleano, activado por defecto", () => {
    const input = block(block(ci, "workflow_dispatch", 2), "macos", 6);
    expect(input).toMatch(/type: boolean/);
    expect(input).toMatch(/default: true/);
  });

  it.each([
    ["CI a mano (macos por defecto)", { github: { event_name: "workflow_dispatch", workflow: "CI" }, inputs: { macos: true } }, true],
    ["CI a mano sin macOS", { github: { event_name: "workflow_dispatch", workflow: "CI" }, inputs: { macos: false } }, false],
    ["PR con ci:macos", { github: { event_name: "pull_request", workflow: "CI" }, labels: ["ci:macos"] }, true],
    ["PR sin etiqueta", { github: { event_name: "pull_request", workflow: "CI" }, labels: ["otra"] }, false],
    ["push a main", {}, false],
    ["llamado desde Release (push)", { github: { event_name: "push", workflow: "Release" }, inputs: { macos: false } }, false],
    ["llamado desde Release lanzada a mano", { github: { event_name: "workflow_dispatch", workflow: "Release" }, inputs: { macos: false } }, false],
  ])("%s → macOS: %s", (_, ctx, expected) => {
    expect(matrix(ctx).includes("macos-latest")).toBe(expected);
    expect(matrix(ctx)).toEqual(expect.arrayContaining(["ubuntu-22.04", "windows-latest"]));
  });
});

describe("Release: macOS no bloquea la publicación", () => {
  it("la llamada al CI desactiva los tests de macOS", () => {
    const call = job(release, "ci");
    expect(call).toMatch(/uses: \.\/\.github\/workflows\/ci\.yml/);
    expect(block(call, "with", 4)).toMatch(/macos: false/);
  });

  it("la matriz de build no incluye macOS; macOS va en su propio job", () => {
    expect(job(release, "build")).not.toMatch(/macos/);
    const mac = job(release, "build-macos");
    expect(scalar(mac, "runs-on", 4)).toBe("macos-latest");
    expect(mac).toMatch(/--target universal-apple-darwin/);
    expect(scalar(mac, "needs", 4)).toBe("prepare");
  });

  it("build y build-macos comparten los mismos pasos", () => {
    const action = /uses: \.\/\.github\/actions\/build-instaladores/;
    expect(job(release, "build")).toMatch(action);
    expect(job(release, "build-macos")).toMatch(action);
    expect(read(".github/actions/build-instaladores/action.yml")).toMatch(/tauri-apps\/tauri-action@v1/);
  });

  const publish = job(release, "publish");
  const ok = { prepare: "success", build: "success", "build-macos": "success" };
  const runs = (needs, cancelled = false) => evaluate(scalar(publish, "if", 4), { needs: { ...ok, ...needs }, cancelled });

  it("publish espera a prepare, build y build-macos", () => {
    expect(scalar(publish, "needs", 4)).toBe("[prepare, build, build-macos]");
  });

  it.each([
    ["todo bien", {}, true],
    ["macOS cancelado (sin runner)", { "build-macos": "cancelled" }, true],
    ["macOS falla", { "build-macos": "failure" }, false],
    ["macOS saltado", { "build-macos": "skipped" }, false],
    ["Linux/Windows falla", { build: "failure" }, false],
    ["Linux/Windows cancelado", { build: "cancelled" }, false],
    ["Linux/Windows saltado", { build: "skipped" }, false],
    ["prepare falla", { prepare: "failure", build: "skipped", "build-macos": "skipped" }, false],
  ])("%s → publica: %s", (_, needs, expected) => {
    expect(Boolean(runs(needs))).toBe(expected);
  });

  it("anota la release según el resultado de macOS antes de generar latest.json", () => {
    const note = publish.indexOf("macos-note");
    expect(note).toBeGreaterThan(-1);
    expect(publish).toMatch(/needs\.build-macos\.result/);
    expect(note).toBeLessThan(publish.indexOf("latest-json"));
  });

  it("no vuelve a publicar ni a marcar como última una release ya publicada", () => {
    const step = publish.slice(publish.indexOf("Publicar release"));
    expect(step).toMatch(/\.draft/);
  });
});

describe("withMacosNote", () => {
  const BODY = "## Cambios\n* algo";

  it("macOS cancelado: añade el aviso al final", () => {
    const out = withMacosNote(BODY, "cancelled");
    expect(out.startsWith(BODY)).toBe(true);
    expect(out).toContain(MACOS_PENDIENTE);
    expect(out).toMatch(/macOS.*más tarde/);
  });

  it("es idempotente: un segundo intento no duplica el aviso", () => {
    const twice = withMacosNote(withMacosNote(BODY, "cancelled"), "cancelled");
    expect(twice.split(MACOS_PENDIENTE)).toHaveLength(2);
  });

  it("macOS ya subido: quita el aviso y deja el resto", () => {
    expect(withMacosNote(withMacosNote(BODY, "cancelled"), "success")).toBe(BODY);
  });

  it("macOS bien y sin aviso: no cambia nada", () => {
    expect(withMacosNote(BODY, "success")).toBe(BODY);
  });

  it.each([
    ["vacío", ""],
    ["nulo", null],
  ])("cuerpo %s: el aviso queda solo", (_, body) => {
    expect(withMacosNote(body, "cancelled").trim().startsWith(">")).toBe(true);
    expect(withMacosNote(body, "success")).toBe("");
  });
});
