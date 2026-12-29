import { readFileSync, readdirSync } from "node:fs";
import { describe, expect, it } from "vitest";

const dir = new URL("../", import.meta.url);
const sheets = readdirSync(dir).filter((f) => f.endsWith(".css"));
const css = (f: string) => readFileSync(new URL(f, dir), "utf8");

/** Bloques `@keyframes nombre { … }` (con sus fotogramas anidados) de una hoja. */
function keyframes(text: string): { name: string; body: string }[] {
  const out: { name: string; body: string }[] = [];
  for (const m of text.matchAll(/@keyframes\s+([\w-]+)\s*\{/g)) {
    let depth = 1;
    let i = m.index! + m[0].length;
    const start = i;
    for (; i < text.length && depth; i++) depth += text[i] === "{" ? 1 : text[i] === "}" ? -1 : 0;
    out.push({ name: m[1], body: text.slice(start, i - 1) });
  }
  return out;
}

describe("animaciones", () => {
  const all = sheets.flatMap((f) => keyframes(css(f)).map((k) => ({ ...k, file: f })));

  it("hay animaciones que revisar (incluidos el esqueleto y la barra indeterminada)", () => {
    const names = all.map((k) => k.name);
    expect(names).toContain("ab-shimmer");
    expect(names).toContain("ab-indeterminate");
  });

  it.each(sheets)("los fotogramas de %s solo animan transform u opacity (no repintan ni recalculan la disposición)", (f) => {
    for (const k of keyframes(css(f))) {
      const props = [...k.body.matchAll(/([\w-]+)\s*:/g)].map((m) => m[1]);
      expect(props.filter((p) => p !== "transform" && p !== "opacity"), `${f} @keyframes ${k.name}`).toEqual([]);
    }
  });

  it("la animación del esqueleto se pausa con la ventana oculta y se quita con movimiento reducido", () => {
    const tokens = css("tokens.css");
    expect(tokens).toMatch(/:root\[data-hidden\] \.skeleton::before[^{]*\{\s*animation-play-state: paused !important;/);
    expect(tokens).toMatch(/prefers-reduced-motion: reduce\)\s*\{\s*\.pulse, \.skeleton::before, \.spin \{ animation: none; \}/);
  });
});
