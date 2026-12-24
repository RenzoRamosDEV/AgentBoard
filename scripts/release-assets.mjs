// Nombres finales de los assets de la release y su manifiesto del updater (`latest.json`).
// Uso: node scripts/release-assets.mjs rename <tag>       renombra instaladores y firmas
//      node scripts/release-assets.mjs latest-json <tag>  genera y sube latest.json (tras renombrar)
//      node scripts/release-assets.mjs macos-note <tag> <resultado de build-macos>
//                                                         pone o quita el aviso de macOS pendiente
//      node scripts/release-assets.mjs macos-result <run id> <intento>
//                                                         conclusión real de build-macos en ese intento
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const PREFIX = "AgentBoard-App_";

const KINDS = [
  { suffix: "-setup.exe", final: "windows_x64-setup.exe", signed: true },
  { suffix: ".msi", final: "windows_x64.msi", signed: true },
  { suffix: ".AppImage", final: "linux_x86_64.AppImage", signed: true },
  { suffix: ".deb", final: "linux_x86_64.deb", signed: false },
  { suffix: ".rpm", final: "linux_x86_64.rpm", signed: false },
  { suffix: ".dmg", final: "macos_universal.dmg", signed: false },
  { suffix: ".app.tar.gz", final: "macos_universal.app.tar.gz", signed: true },
];

const PLATFORMS = [
  ["windows-x86_64", "windows_x64-setup.exe"],
  ["windows-x86_64-nsis", "windows_x64-setup.exe"],
  ["windows-x86_64-msi", "windows_x64.msi"],
  ["linux-x86_64", "linux_x86_64.AppImage"],
  ["linux-x86_64-appimage", "linux_x86_64.AppImage"],
  ["darwin-aarch64", "macos_universal.app.tar.gz"],
  ["darwin-x86_64", "macos_universal.app.tar.gz"],
  ["darwin-aarch64-app", "macos_universal.app.tar.gz"],
  ["darwin-x86_64-app", "macos_universal.app.tar.gz"],
];

export function finalName(name, version) {
  if (name.startsWith(PREFIX)) return null;
  const isSig = name.endsWith(".sig");
  const base = isSig ? name.slice(0, -".sig".length) : name;
  const kind = KINDS.find((k) => base.endsWith(k.suffix));
  if (!kind || (isSig && !kind.signed)) return null;
  return `${PREFIX}${version}_${kind.final}${isSig ? ".sig" : ""}`;
}

export function buildLatestJson({ version, tag, repo, pubDate, notes, assets }) {
  const names = new Set(assets.map((a) => a.name));
  const signatures = new Map(assets.map((a) => [a.name, a.content?.trim()]));
  const platforms = {};
  for (const [platform, final] of PLATFORMS) {
    const name = `${PREFIX}${version}_${final}`;
    const signature = signatures.get(`${name}.sig`);
    if (names.has(name) && signature) {
      platforms[platform] = { signature, url: `https://github.com/${repo}/releases/download/${tag}/${name}` };
    }
  }
  if (Object.keys(platforms).length === 0) {
    throw new Error(`latest.json: ninguna plataforma con instalador firmado en ${tag}`);
  }
  return { version, ...(notes ? { notes } : {}), pub_date: pubDate, platforms };
}

export const MACOS_PENDIENTE = "<!-- macos-pendiente -->";

const MACOS_NOTE =
  "> **macOS:** los instaladores de macOS se añadirán más tarde " +
  `(GitHub no tenía un runner de macOS libre). ${MACOS_PENDIENTE}`;

// Una sola línea marcada: se puede quitar sin tocar el resto y repetir sin duplicarla.
export function withMacosNote(body, macosResult) {
  const rest = (body ?? "")
    .split("\n")
    .filter((line) => !line.includes(MACOS_PENDIENTE))
    .join("\n")
    .trimEnd();
  if (macosResult === "success") return rest;
  return rest ? `${rest}\n\n${MACOS_NOTE}` : MACOS_NOTE;
}

const PUBLISHABLE_MACOS = new Set(["success", "cancelled"]);

// Conclusión de build-macos tal como la da la API: `cancelled` también cuando GitHub no le asignó
// runner, que en `needs.build-macos.result` llega como `failure`. Cualquier otra cosa no se publica.
export function macosOutcome(jobs) {
  const conclusion = jobs.find((job) => job.name === "build-macos")?.conclusion;
  if (!PUBLISHABLE_MACOS.has(conclusion)) {
    throw new Error(`build-macos terminó con «${conclusion ?? "sin job"}»: la release se queda en borrador`);
  }
  return conclusion;
}

const gh = (...args) => execFileSync("gh", args, { encoding: "utf8" });
const versionOf = (tag) => tag.replace(/^v/, "");

function rename(tag, repo) {
  const { assets } = JSON.parse(gh("release", "view", tag, "--repo", repo, "--json", "assets"));
  for (const { apiUrl, name } of assets) {
    const target = finalName(name, versionOf(tag));
    if (target) console.log(gh("api", "-X", "PATCH", apiUrl, "-f", `name=${target}`, "--jq", ".name").trim());
  }
}

function latestJson(tag, repo) {
  const { assets, body } = JSON.parse(gh("release", "view", tag, "--repo", repo, "--json", "assets,body"));
  const sigDir = mkdtempSync(join(tmpdir(), "agentboard-sigs-"));
  gh("release", "download", tag, "--repo", repo, "--pattern", "*.sig", "--dir", sigDir);
  const downloaded = new Set(readdirSync(sigDir));
  const manifest = buildLatestJson({
    version: versionOf(tag),
    tag,
    repo,
    pubDate: new Date().toISOString(),
    notes: body,
    assets: assets.map(({ name }) =>
      downloaded.has(name) ? { name, content: readFileSync(join(sigDir, name), "utf8") } : { name },
    ),
  });
  const file = join(mkdtempSync(join(tmpdir(), "agentboard-latest-")), "latest.json");
  writeFileSync(file, `${JSON.stringify(manifest, null, 2)}\n`);
  gh("release", "upload", tag, file, "--repo", repo, "--clobber");
  console.log(`latest.json: ${Object.keys(manifest.platforms).join(", ")}`);
}

function macosNote(tag, repo, macosResult) {
  const { body } = JSON.parse(gh("release", "view", tag, "--repo", repo, "--json", "body"));
  const file = join(mkdtempSync(join(tmpdir(), "agentboard-notes-")), "notes.md");
  writeFileSync(file, withMacosNote(body, macosResult));
  gh("release", "edit", tag, "--repo", repo, "--notes-file", file);
  console.log(`notas: macOS ${macosResult === "success" ? "incluido" : "pendiente"}`);
}

function macosResult(runId, repo, attempt) {
  const lines = gh(
    "api",
    "--paginate",
    `repos/${repo}/actions/runs/${runId}/attempts/${attempt}/jobs?per_page=100`,
    "--jq",
    ".jobs[] | {name, conclusion}",
  );
  const jobs = lines.split("\n").filter(Boolean).map((line) => JSON.parse(line));
  console.log(macosOutcome(jobs));
}

const COMMANDS = { rename, "macos-result": macosResult, "latest-json": latestJson, "macos-note": macosNote };

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [command, tag, ...rest] = process.argv.slice(2);
  if (!COMMANDS[command] || !tag) {
    console.error("Uso: node scripts/release-assets.mjs <rename|latest-json|macos-note|macos-result> <tag|run id> [resultado|intento]");
    process.exit(2);
  }
  COMMANDS[command](tag, process.env.GITHUB_REPOSITORY || "RenzoRamosDEV/AgentBoard", ...rest);
}
