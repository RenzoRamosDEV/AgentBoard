import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { declarations } from "./css";

const css = readFileSync(new URL("../../styles.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** Cuerpo de cada bloque `@<regla> <prelude> { … }` de primer nivel. */
function atBlocks(source: string, rule: string): { prelude: string; body: string }[] {
  const out: { prelude: string; body: string }[] = [];
  for (const m of source.matchAll(new RegExp(`@${rule}\\s*([^{]*)\\{`, "g"))) {
    let depth = 1;
    let i = m.index! + m[0].length;
    const start = i;
    for (; depth > 0; i++) depth += source[i] === "{" ? 1 : source[i] === "}" ? -1 : 0;
    out.push({ prelude: m[1].trim(), body: source.slice(start, i - 1) });
  }
  return out;
}

const keyframeProps = (body: string) => [...body.matchAll(/([\w-]+)\s*:/g)].map((m) => m[1]);

describe("helper atBlocks", () => {
  it("devuelve el cuerpo con llaves anidadas de cada bloque", () => {
    const sample = "@keyframes a { 50% { opacity: 1; } } .x { color: red; } @keyframes b { to { transform: none; } }";
    expect(atBlocks(sample, "keyframes").map((b) => [b.prelude, keyframeProps(b.body)])).toEqual([
      ["a", ["opacity"]],
      ["b", ["transform"]],
    ]);
  });
});

describe("animaciones solo de composición", () => {
  it("hay al menos una animación y todo @keyframes anima solo transform u opacity", () => {
    const frames = atBlocks(css, "keyframes");
    expect(frames.length).toBeGreaterThan(0);
    const offenders = frames.flatMap((f) => keyframeProps(f.body).filter((p) => p !== "transform" && p !== "opacity").map((p) => `${f.prelude}: ${p}`));
    expect(offenders).toEqual([]);
  });

  it("el punto de estado activo ya no anima ni pinta su anillo con box-shadow", () => {
    const on = declarations(css, ".status-dot.on");
    expect(on.background).toBe("var(--good)");
    expect(on).not.toHaveProperty("animation");
    expect(on).not.toHaveProperty("box-shadow");
    expect(declarations(css, ".status-dot").position).toBe("relative");
  });

  it("el anillo es un círculo de 20 px (8 + 2·6) del color activo, en reposo a 14 px (3 px de anillo) y 20 %", () => {
    expect(declarations(css, ".status-dot.on::after")).toEqual({
      content: '""',
      position: "absolute",
      inset: "-6px",
      "border-radius": "50%",
      background: "var(--good)",
      transform: "scale(0.7)",
      opacity: "0.2",
      "pointer-events": "none",
      animation: "pulse 1.8s ease-in-out infinite",
    });
  });

  it("en el pico el anillo llega a 6 px al 5 %", () => {
    const pulse = atBlocks(css, "keyframes").find((f) => f.prelude === "pulse");
    expect(declarations(pulse?.body ?? "", "50%")).toEqual({ transform: "scale(1)", opacity: "0.05" });
  });
});

describe("movimiento reducido", () => {
  it("con prefers-reduced-motion el pulso no se anima (queda el anillo de 3 px)", () => {
    const media = atBlocks(css, "media").filter((b) => b.prelude === "(prefers-reduced-motion: reduce)");
    expect(media).toHaveLength(1);
    expect(declarations(media[0].body, ".status-dot.on::after").animation).toBe("none");
  });
});

describe("pausa con el documento oculto", () => {
  it.each([":root[data-hidden] *", ":root[data-hidden] *::before", ":root[data-hidden] *::after"])("%s pausa las animaciones", (selector) => {
    expect(declarations(css, selector)["animation-play-state"]).toBe("paused !important");
  });
});
