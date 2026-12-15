import { beforeAll, describe, expect, it } from "vitest";
import { build, type Rolldown } from "vite";

describe("build de producción", () => {
  let chunks: Rolldown.OutputChunk[];
  let assets: Rolldown.OutputAsset[];

  beforeAll(async () => {
    const result = await build({ mode: "production", logLevel: "silent", build: { write: false } });
    const output = (Array.isArray(result) ? result : [result]).flatMap((bundle) => "output" in bundle ? bundle.output : []);
    chunks = output.filter((item) => item.type === "chunk");
    assets = output.filter((item) => item.type === "asset");
  }, 30_000);

  it("deja cada diccionario fuera de los imports estáticos del arranque", () => {
    const byName = new Map(chunks.map((chunk) => [chunk.fileName, chunk]));
    const visited = new Set<string>();
    function visit(name: string) {
      if (visited.has(name)) return;
      visited.add(name);
      byName.get(name)?.imports.forEach(visit);
    }
    chunks.filter((chunk) => chunk.isEntry).forEach((chunk) => visit(chunk.fileName));
    expect(visited.size).toBeGreaterThan(0);

    const html = assets.find(({ fileName }) => fileName === "index.html");
    expect(html).toBeDefined();
    const dictionaries = ["Daily spend", "Gasto diário", "Dépense quotidienne"].map((text) => {
      const containing = chunks.filter((chunk) => chunk.code.includes(text));
      expect(containing).toHaveLength(1);
      expect(visited.has(containing[0].fileName)).toBe(false);
      expect(String(html?.source)).not.toContain(containing[0].fileName);
      return containing[0].fileName;
    });
    expect(new Set(dictionaries).size).toBe(3);
  });

  it("publica solo Geist latino en woff2 y fuera del CSS", () => {
    const fonts = assets.filter(({ fileName }) => /\.woff2?$/.test(fileName));
    expect(fonts).toHaveLength(9);
    for (const { fileName } of fonts) {
      expect(fileName).toMatch(/geist-(sans|mono)-latin(-ext)?-(400|500|600)-normal-[\w-]+\.woff2$/);
    }
    const css = assets.filter(({ fileName }) => fileName.endsWith(".css"));
    expect(css.length).toBeGreaterThan(0);
    for (const { source } of css) expect(String(source)).not.toMatch(/data:(font\/|application\/(?:x-)?font-)[^;]+;base64,/);
  });
});
