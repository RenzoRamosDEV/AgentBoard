import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

/** Bloque `:root` de D1 en design.md, tal cual (golden de texto). */
const D1 = `
  --bg:#0f0f10; --surface-1:#161618; --surface-2:#1c1c1f; --surface-3:#232326;
  --border:#262629; --border-strong:#2e2e32;
  --text-primary:#ededee; --text-secondary:#b4b4b8; --text-label:#9a9a9f; --text-muted:#848489; --text-faint:#5d5d63;
  --neutral-strong:#3a3a3f; --chart-neutral:#4a4a50; --scrim:rgb(8 8 9 / 0.62);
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
  --agent-claude-code:#d97757; --agent-codex:#4c8df6; --agent-copilot:#d96bc0; --agent-gemini:#8e7cff; --agent-opencode:#c9c9cf; --agent-cursor:#9fb1c7; --agent-unknown:var(--cat-7);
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

describe("tokens.css", () => {
  it("define en :root exactamente las variables y valores de D1", () => {
    expect(vars(root)).toEqual(vars(D1));
  });

  it("anula las animaciones con movimiento reducido", () => {
    expect(tokens).toMatch(/@media \(prefers-reduced-motion: reduce\)[^{]*\{[^}]*animation: none/s);
  });
});
