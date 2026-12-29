import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

/** Bloque `:root` de D1 en design.md, tal cual (golden de texto). */
const D1 = `
  --bg:#0f0f10; --surface-1:#161618; --surface-2:#1c1c1f; --surface-3:#232326;
  --border:#262629; --border-strong:#2e2e32;
  --text-primary:#ededee; --text-secondary:#b4b4b8; --text-label:#9a9a9f; --text-muted:#848489; --text-faint:#5d5d63;
  --neutral-strong:#3a3a3f; --chart-neutral:#4a4a50; --scrim:rgb(8 8 9 / 0.62);
  --skeleton:#1a1a1d; --skeleton-shine:#222225; --placeholder:#6f6f74;
  --accent:#f2a33a; --accent-ink:#0f0f10;
  --card-edge:var(--accent);
  --accent-soft:color-mix(in srgb, var(--accent) 16%, var(--bg));
  --accent-muted:color-mix(in srgb, var(--accent) 34%, var(--bg));
  --accent-line:color-mix(in srgb, var(--accent) 55%, var(--bg));
  --accent-area:color-mix(in srgb, var(--accent) 22%, transparent);
  --heat-0:var(--surface-2);
  --heat-1:color-mix(in srgb, var(--accent) 42%, var(--surface-2));
  --heat-2:color-mix(in srgb, var(--accent) 62%, var(--surface-2));
  --heat-3:color-mix(in srgb, var(--accent) 82%, var(--surface-2));
  --heat-4:var(--accent);
  --cat-1:#c9a3e6; --cat-2:#7cc4b4; --cat-3:#8fb0e8; --cat-4:#e6c27a; --cat-5:#e89a9a; --cat-6:#a8c97f; --cat-7:#9aa3ad; --cat-8:#d4a5c4;
  --agent-claude-code:#d97757; --agent-codex:#4c8df6; --agent-copilot:#d96bc0; --agent-gemini:#8e7cff; --agent-opencode:#c9c9cf; --agent-cursor:#9fb1c7; --agent-muse-code:#23b5d3; --agent-unknown:var(--cat-7);
  --success:#4cc38a; --warning:#e5b546; --error:#f07272; --info:#8fb0e8;
  --font-sans:"Geist Sans", "Geist", system-ui, sans-serif; --font-mono:"Geist Mono", ui-monospace, monospace;
  --fs-axis:11px; --fs-label:12px; --fs-small:12.5px; --fs-body:13px; --fs-nav:13.5px; --fs-card-title:14px;
  --fs-title:22px; --fs-kpi:24px; --fs-kpi-lg:28px; --fs-live:34px; --fs-tray:44px;
  --space-1:4px; --space-2:8px; --space-3:12px; --space-4:16px; --space-5:20px; --space-6:24px; --space-8:32px; --space-12:48px;
  --radius-xs:2px; --radius-badge:5px; --radius-chip:6px; --radius-nav:7px; --radius-control:8px; --radius-group:9px;
  --radius-card:0; --radius-popover:10px; --radius-window:12px; --radius-dialog:14px; --radius-pill:999px;
  --shadow-tooltip:0 8px 24px rgb(0 0 0 / 0.45); --shadow-popover:0 12px 32px rgb(0 0 0 / 0.5); --shadow-dialog:0 24px 64px rgb(0 0 0 / 0.6);
  --focus-ring:0 0 0 2px var(--bg), 0 0 0 4px var(--accent);
`;

/** Variables `--x: valor` de un texto CSS, con los espacios normalizados. */
function vars(css: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const m of css.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)) out[m[1]] = m[2].trim().replace(/\s+/g, " ");
  return out;
}

const tokens = readFileSync(new URL("../tokens.css", import.meta.url), "utf8");
const root = tokens.slice(tokens.indexOf(":root"), tokens.indexOf("}", tokens.indexOf(":root")));

/** «Gris piedra»: solo los neutros cambian; acento, categorías y agentes se heredan de `:root`. */
const PIEDRA = `
  --bg:#2f3136; --surface-1:#373a40; --surface-2:#3f4249; --surface-3:#474a52;
  --border:#4b4e56; --border-strong:#565962;
  --text-primary:#f5f5f6; --text-secondary:#d6d7db; --text-label:#bdbec3; --text-muted:#b0b1b6; --text-faint:#7c7d84;
  --neutral-strong:#5a5d65; --chart-neutral:#6a6d75;
  --skeleton:#3b3e44; --skeleton-shine:#454850; --placeholder:#8b8c92;
`;

const block = (selector: string) => {
  const start = tokens.indexOf(`${selector} {`);
  return start < 0 ? "" : tokens.slice(start, tokens.indexOf("}", start));
};

describe("tokens.css", () => {
  it("define en :root exactamente las variables y valores de D1", () => {
    expect(vars(root)).toEqual(vars(D1));
  });

  it("gris piedra cambia exactamente los neutros aprobados", () => {
    expect(vars(block(':root[data-theme="piedra"]'))).toEqual(vars(PIEDRA));
  });

  it("el esqueleto de carga y el placeholder salen de los tokens", () => {
    const app = readFileSync(new URL("../app.css", import.meta.url), "utf8");
    expect(block(".skeleton::before")).toContain("linear-gradient(90deg, var(--skeleton) 0%, var(--skeleton-shine) 50%, var(--skeleton) 100%)");
    expect(block(".skeleton")).toContain("background: var(--skeleton);");
    expect(app).toContain(".input::placeholder { color: var(--placeholder); }");
  });

  it("todas las cajas de contenido llevan el borde de acento; solo la de peligro, el rojo", () => {
    const app = readFileSync(new URL("../app.css", import.meta.url), "utf8");
    const rule = (sel: string) => app.match(new RegExp(`(?:^|\\})\\s*${sel.replace(".", "\\.")}\\s*\\{([^}]*)\\}`))?.[1] ?? "";
    expect(vars(root)["--card-edge"]).toBe("var(--accent)");
    expect(vars(rule(".card"))["--card-edge"]).toBeUndefined();
    expect(vars(rule(".kpi"))["--card-edge"]).toBeUndefined();
    expect(vars(rule(".gh-stat"))["--card-edge"]).toBeUndefined();
    expect(vars(rule(".card-danger"))["--card-edge"]).toBe("var(--error)");
    expect(app).not.toMatch(/\.kpi-money\s*\{/);
  });

  it("el trazo en degradado se dibuja en tarjetas, KPI y mosaicos de GitHub", () => {
    const app = readFileSync(new URL("../app.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    const edge = app.match(/(?:^|\})\s*([^{}]*)\{[^}]*linear-gradient\(135deg, var\(--card-edge\)/)?.[1] ?? "";
    const selectors = edge.split(",").map((s) => s.trim()).sort();
    expect(selectors).toEqual([".card::before", ".gh-stat::before", ".kpi::before"]);
    const ghStat = app.match(/(?:^|\})\s*\.gh-stat\s*\{([^}]*)\}/)?.[1] ?? "";
    expect(ghStat).toMatch(/position:\s*relative/);
    expect(ghStat).toMatch(/border:\s*1px solid transparent/);
  });

  it("anula las animaciones con movimiento reducido", () => {
    expect(tokens).toMatch(/@media \(prefers-reduced-motion: reduce\)[^{]*\{[^}]*animation: none/s);
  });
});
