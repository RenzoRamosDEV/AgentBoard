// Genera el catálogo de precios embebido (src-tauri/data/): snapshot de LiteLLM, relleno con las
// entradas manuales y models.dev, y metadatos. Se ejecuta a mano antes de una release
// (`npm run bundle-pricing`), nunca en CI ni en el build. Adaptado del bundler de codeburn
// (MIT, (c) 2026 AgentSeal).
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const LITELLM_URL =
  "https://raw.githubusercontent.com/BerriAI/litellm/main/model_prices_and_context_window.json";
const MODELS_DEV_URL = "https://models.dev/api.json";
const MODELS_DEV_LICENSE_URLS = [
  "https://raw.githubusercontent.com/sst/models.dev/dev/LICENSE",
  "https://raw.githubusercontent.com/sst/models.dev/main/LICENSE",
];

export const MAX_EMBEDDED_BYTES = 2 * 1024 * 1024;

const CHAT_MODES = new Set(["chat", "responses", "completion"]);
const PRICE_FIELDS = [
  "input_cost_per_token",
  "output_cost_per_token",
  "cache_read_input_token_cost",
  "cache_creation_input_token_cost",
];
const TIER_FIELD = new RegExp(`^(${PRICE_FIELDS.join("|")})_above_\\d+k_tokens$`);

// Proveedores de models.dev que son los fabricantes del índice sin prefijo de la app.
const MODELS_DEV_MAKERS = new Set([
  "anthropic",
  "openai",
  "google",
  "xai",
  "deepseek",
  "mistral",
  "moonshotai",
  "zai",
  "alibaba",
]);

const isPrice = (v) => typeof v === "number" && Number.isFinite(v) && v >= 0;
const hasBasePrice = (entry) =>
  isPrice(entry.input_cost_per_token) || isPrice(entry.output_cost_per_token);
const bareName = (key) => key.slice(key.lastIndexOf("/") + 1).toLowerCase();

export function filterLitellm(raw) {
  const out = {};
  for (const [key, entry] of Object.entries(raw)) {
    if (key === "sample_spec" || !CHAT_MODES.has(entry?.mode)) continue;
    const kept = Object.fromEntries(
      Object.entries(entry).filter(([f]) => PRICE_FIELDS.includes(f) || TIER_FIELD.test(f)),
    );
    if (hasBasePrice(kept)) out[key] = kept;
  }
  return out;
}

export function toLitellmEntry(cost) {
  if (!cost || !(isPrice(cost.input) || isPrice(cost.output))) return null;
  const perToken = (v) => v / 1e6;
  const entry = {
    input_cost_per_token: isPrice(cost.input) ? perToken(cost.input) : 0,
    output_cost_per_token: isPrice(cost.output) ? perToken(cost.output) : 0,
  };
  if (isPrice(cost.cache_read)) entry.cache_read_input_token_cost = perToken(cost.cache_read);
  if (isPrice(cost.cache_write)) entry.cache_creation_input_token_cost = perToken(cost.cache_write);
  return entry;
}

// Copia de `MAKERS` en src-tauri/src/pricing/catalog.rs: prefijos de LiteLLM de los fabricantes.
const LITELLM_MAKERS = new Set([
  "anthropic",
  "openai",
  "gemini",
  "google",
  "xai",
  "deepseek",
  "mistral",
  "moonshot",
  "zai",
  "qwen",
]);

const isMakerKey = (key) =>
  !key.includes("/") || LITELLM_MAKERS.has(key.slice(0, key.indexOf("/")).toLowerCase());

// Prioridad fabricante en LiteLLM > manuales > revendedor en LiteLLM > models.dev; un modelo cuenta
// como presente si coincide su nombre sin prefijo.
export function mergeSources({ litellm, manual, modelsDev }) {
  const snapshot = filterLitellm(litellm);
  const fallback = {};
  const keys = Object.keys(snapshot);
  const fromMakers = new Set(keys.filter(isMakerKey).map(bareName));
  const known = new Set(keys.map(bareName));
  const add = (key, entry, source, present) => {
    if (present.has(bareName(key))) return;
    present.add(bareName(key));
    known.add(bareName(key));
    fallback[key] = { ...entry, agentboard_source: source };
  };
  for (const [key, entry] of Object.entries(manual)) add(key, entry, "manual", fromMakers);
  for (const [provider, { models = {} } = {}] of Object.entries(modelsDev ?? {}).sort()) {
    if (!MODELS_DEV_MAKERS.has(provider)) continue;
    for (const [id, model] of Object.entries(models).sort()) {
      const entry = toLitellmEntry(model?.cost);
      if (entry) add(bareName(id), entry, "modelsdev", known);
    }
  }
  return { snapshot, fallback };
}

export function isMitLicense(text) {
  return /^\s*MIT License/i.test(text) && text.includes("Permission is hereby granted, free of charge");
}

export function modelsDevIfMit(api, licenseText, warn = console.warn) {
  if (isMitLicense(licenseText)) return api;
  warn("models.dev: la licencia no es MIT; el relleno no incluye sus modelos");
  return null;
}

export function buildMeta({ generatedAt, litellmText, snapshot, fallback }) {
  return {
    generatedAt: generatedAt.toISOString(),
    litellmSha256: createHash("sha256").update(litellmText).digest("hex"),
    models: Object.keys(snapshot).length + Object.keys(fallback).length,
  };
}

export function serializeEmbedded(snapshot, fallback) {
  const snapshotJson = JSON.stringify(snapshot);
  const fallbackJson = JSON.stringify(fallback);
  const bytes = Buffer.byteLength(snapshotJson) + Buffer.byteLength(fallbackJson);
  if (bytes > MAX_EMBEDDED_BYTES) {
    throw new Error(`snapshot y relleno ocupan ${bytes} bytes: superan 2 MiB`);
  }
  return { snapshotJson, fallbackJson };
}

async function fetchText(url) {
  const res = await fetch(url, { signal: AbortSignal.timeout(30_000) });
  if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
  return res.text();
}

async function modelsDevLicense() {
  for (const url of MODELS_DEV_LICENSE_URLS) {
    try {
      return await fetchText(url);
    } catch {
      // La rama `dev` puede no existir: se prueba la siguiente.
    }
  }
  return "";
}

async function main() {
  const root = join(dirname(fileURLToPath(import.meta.url)), "..");
  const dataDir = join(root, "src-tauri", "data");
  const litellmText = await fetchText(LITELLM_URL);
  const manual = JSON.parse(readFileSync(join(root, "scripts", "pricing-manual.json"), "utf8"));
  let modelsDev = null;
  try {
    modelsDev = modelsDevIfMit(JSON.parse(await fetchText(MODELS_DEV_URL)), await modelsDevLicense());
  } catch (e) {
    console.warn(`models.dev: no disponible (${e.message}); el relleno no incluye sus modelos`);
  }
  const { snapshot, fallback } = mergeSources({ litellm: JSON.parse(litellmText), manual, modelsDev });
  const { snapshotJson, fallbackJson } = serializeEmbedded(snapshot, fallback);
  const meta = buildMeta({ generatedAt: new Date(), litellmText, snapshot, fallback });
  writeFileSync(join(dataDir, "litellm-snapshot.json"), snapshotJson);
  writeFileSync(join(dataDir, "pricing-fallback.json"), fallbackJson);
  writeFileSync(join(dataDir, "pricing-snapshot.meta.json"), JSON.stringify(meta));
  const sources = Object.values(fallback).reduce((n, e) => ({ ...n, [e.agentboard_source]: (n[e.agentboard_source] ?? 0) + 1 }), {});
  console.log(`snapshot: ${Object.keys(snapshot).length} modelos; relleno: ${JSON.stringify(sources)}`);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  await main();
}
