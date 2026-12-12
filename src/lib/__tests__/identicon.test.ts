import { describe, expect, it } from "vitest";
import { fnv1a, identicon } from "../identicon";

describe("fnv1a", () => {
  it("valores de referencia de FNV-1a de 32 bits", () => {
    expect(fnv1a("")).toBe(0x811c9dc5);
    expect(fnv1a("a")).toBe(0xe40c292c);
    expect(fnv1a("foobar")).toBe(0xbf9cf968);
  });
});

describe("identicon", () => {
  it("5 × 5, simétrico respecto a la columna central", () => {
    const g = identicon("octocat");
    expect(g).toHaveLength(5);
    for (const row of g) {
      expect(row).toHaveLength(5);
      expect([row[0], row[1]]).toEqual([row[4], row[3]]);
    }
  });

  it("determinista y sin distinguir mayúsculas", () => {
    expect(identicon("OctoCat")).toEqual(identicon("octocat"));
  });

  it("logins distintos, dibujos distintos", () => {
    expect(identicon("octocat")).not.toEqual(identicon("torvalds"));
  });

  it("los bits 0–14 del hash pintan las 3 columnas izquierdas, de arriba abajo", () => {
    const h = fnv1a("octocat");
    const g = identicon("octocat");
    for (let c = 0; c < 3; c++) for (let r = 0; r < 5; r++) expect(g[r][c]).toBe(((h >>> (c * 5 + r)) & 1) === 1);
  });
});
