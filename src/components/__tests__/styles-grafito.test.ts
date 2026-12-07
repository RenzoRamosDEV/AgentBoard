import { describe, expect, it } from "vitest";
import { readFileSync, writeFileSync } from "node:fs";

const css = readFileSync(new URL("../../styles.css", import.meta.url), "utf8");

const squash = (s: string) => s.replace(/\s+/g, " ").trim();

/** Bloques de primer nivel (reglas y at-rules) con su preludio normalizado y su cuerpo sin tocar. */
function topLevelBlocks(source: string): { prelude: string; body: string }[] {
  const text = source.replace(/\/\*[\s\S]*?\*\//g, "");
  const out: { prelude: string; body: string }[] = [];
  let depth = 0;
  let start = 0;
  let prelude = "";
  for (let i = 0; i < text.length; i++) {
    if (text[i] === "{") {
      if (depth === 0) {
        prelude = squash(text.slice(start, i));
        start = i + 1;
      }
      depth++;
    } else if (text[i] === "}") {
      depth--;
      if (depth === 0) {
        out.push({ prelude, body: text.slice(start, i) });
        start = i + 1;
      }
    }
  }
  return out;
}

/**
 * Declaraciones de primer nivel (fuera de @media) cuyo selector, o alguno de su lista
 * separada por comas, es exactamente `selector`. Si aparece varias veces, gana la última.
 */
function declarations(source: string, selector: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const { prelude, body } of topLevelBlocks(source)) {
    if (prelude.startsWith("@") || !prelude.split(",").map(squash).includes(squash(selector))) continue;
    for (const decl of body.split(";")) {
      const colon = decl.indexOf(":");
      if (colon < 0) continue;
      out[squash(decl.slice(0, colon))] = squash(decl.slice(colon + 1));
    }
  }
  return out;
}

const DARK = ":root";

describe("helper declarations", () => {
  const sample = `
    /* comentario { con llaves } */
    .a { color: red; }
    .b, .a  .c { margin:  0  1px ; }
    @media (max-width: 10px) { .a { color: green; } }
    .a { color: blue; padding: 2px }
  `;

  it("devuelve un mapa vacío si el selector no existe", () => {
    expect(declarations(sample, ".zzz")).toEqual({});
  });

  it("si el selector se repite gana la última declaración y se ignoran las de @media", () => {
    expect(declarations(sample, ".a")).toEqual({ color: "blue", padding: "2px" });
  });

  it("encuentra el selector dentro de una lista y normaliza espacios", () => {
    expect(declarations(sample, ".a .c")).toEqual({ margin: "0 1px" });
  });
});

describe("colores de series intactos", () => {
  const SERIES_TOKEN = /^--(palette|series|act|agent)-/;
  const seriesTokens = (selector: string) =>
    Object.fromEntries(Object.entries(declarations(css, selector)).filter(([prop]) => SERIES_TOKEN.test(prop)).sort(([a], [b]) => a.localeCompare(b)));

  it("los --palette-*, --series-*, --act-* y --agent-* coinciden con el golden", () => {
    const goldenUrl = new URL("./__golden__/series-tokens.json", import.meta.url);
    const out = JSON.stringify({ dark: seriesTokens(DARK) }, null, 2) + "\n";
    if (process.env.UPDATE_GOLDEN === "1") writeFileSync(goldenUrl, out);
    expect(out).toBe(readFileSync(goldenUrl, "utf8"));
  });

  it.each([DARK])("%s declara 30 tokens de series (8 palette, 6 series, 11 act, 5 agent)", (selector) => {
    const counts = Object.keys(seriesTokens(selector)).reduce<Record<string, number>>((acc, prop) => {
      const family = prop.split("-")[2];
      acc[family] = (acc[family] ?? 0) + 1;
      return acc;
    }, {});
    expect(counts).toEqual({ palette: 8, series: 6, act: 11, agent: 5 });
  });
});

function relativeLuminance(hex: string): number {
  const channels = hex.replace("#", "").match(/../g)!.map((h) => parseInt(h, 16) / 255);
  const [r, g, b] = channels.map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [hi, lo] = [relativeLuminance(a), relativeLuminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

describe("paleta Grafito", () => {
  const palette = {
    [DARK]: {
      "--bg": "#0f0f10",
      "--sidebar": "#0f0f10",
      "--surface-1": "#161618",
      "--surface-2": "#1c1c1f",
      "--surface-3": "#232326",
      "--border": "#262629",
      "--row-border": "#1e1e21",
      "--text-primary": "#ededee",
      "--text-secondary": "#b4b4b8",
      "--track": "#232326",
    },
  };

  it.each(Object.entries(palette))("%s usa los tokens neutros de Grafito", (selector, expected) => {
    const decls = declarations(css, selector);
    const actual = Object.fromEntries(Object.keys(expected).map((prop) => [prop, decls[prop]]));
    expect(actual).toEqual(expected);
  });

  it.each([DARK])("%s: --text-muted contrasta al menos 4.5:1 con --bg", (selector) => {
    const decls = declarations(css, selector);
    expect(contrast(decls["--text-muted"], decls["--bg"])).toBeGreaterThanOrEqual(4.5);
  });

  it.each([[DARK, "#848489"]])("%s: --text-muted es el tono AA más cercano al de la maqueta (%s)", (selector, expected) => {
    expect(declarations(css, selector)["--text-muted"]).toBe(expected);
  });

  it("el atenuado original de la maqueta no llega a AA sobre el fondo oscuro", () => {
    expect(contrast("#77777d", "#0f0f10")).toBeLessThan(4.5);
    expect(contrast("#77777d", "#0f0f10")).toBeCloseTo(4.31, 2);
    expect(contrast("#ffffff", "#000000")).toBeCloseTo(21, 5);
  });
});

describe("tarjetas rectas con borde degradado", () => {
  it.each([[DARK, "#f2a33a"]])("%s: --card-edge vale %s", (selector, expected) => {
    expect(declarations(css, selector)["--card-edge"]).toBe(expected);
  });

  it.each([".panel", ".kpi"])("%s es recta, transparente, sin borde ni sombra y ancla el borde", (selector) => {
    expect(declarations(css, selector)).toMatchObject({
      "border-radius": "0",
      background: "transparent",
      "box-shadow": "none",
      border: "0",
      position: "relative",
    });
  });

  it.each([".panel::before", ".kpi::before"])("%s pinta un borde de 1 px degradado que no captura el ratón", (selector) => {
    expect(declarations(css, selector)).toMatchObject({
      content: '""',
      position: "absolute",
      inset: "0",
      padding: "1px",
      "pointer-events": "none",
      background: "linear-gradient(135deg, var(--card-edge), transparent 40%, transparent 65%, var(--border))",
      "-webkit-mask": "linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0)",
      mask: "linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0)",
      "-webkit-mask-composite": "xor",
      "mask-composite": "exclude",
    });
  });

  it.each([
    [".panel", "19px 21px"],
    [".kpi", "15px 17px"],
    [".kpis-compact .kpi", "13px 15px"],
  ])("%s compensa con 1 px más de padding el borde retirado (%s)", (selector, expected) => {
    expect(declarations(css, selector).padding).toBe(expected);
  });
});

describe("tarjetas en ventanas estrechas", () => {
  it("el padding compacto de .panel (max-width: 860px) también compensa 1 px", () => {
    const media = css.match(/@media \(max-width: 860px\) \{([\s\S]*?)\n\}/)?.[1] ?? "";
    expect(declarations(media, ".panel").padding).toBe("15px");
  });
});

describe("contenedores tipo tarjeta sin borde degradado", () => {
  it.each([".notice", ".today-session"])("%s tiene esquinas rectas", (selector) => {
    expect(declarations(css, selector)["border-radius"]).toBe("0");
  });
});

describe("aviso de actualización", () => {
  it("es recto, con el acento naranja a la izquierda y los tokens de superficie", () => {
    const decls = declarations(css, ".update-notice");
    expect(decls["border-radius"]).toBe("0");
    expect(decls["border-left"]).toBe("2px solid var(--accent)");
    expect(decls.background).toBe("var(--surface-2)");
    expect(decls.position).toBe("fixed");
  });
});

describe("líneas internas finas", () => {
  it.each([
    [".table-head", "border-bottom", "0.5px solid var(--border)"],
    [".table-row", "border-bottom", "0.5px solid var(--row-border)"],
    [".panel-note", "border-top", "0.5px solid var(--row-border)"],
  ])("%s usa %s de 0,5 px", (selector, prop, expected) => {
    expect(declarations(css, selector)[prop]).toBe(expected);
  });
});

describe("elementos rectos dentro de las tarjetas", () => {
  it.each([
    ".chip",
    ".segmented",
    ".segment",
    ".settings-tabs",
    ".settings-tab",
    ".bar-track",
    ".bar-fill",
    ".inline-bar",
    ".inline-bar-fill",
    ".share-seg",
    ".rank-bar",
    ".rank-bar div",
    ".card-alert",
  ])("%s tiene esquinas rectas", (selector) => {
    expect(declarations(css, selector)["border-radius"]).toBe("0");
  });

  it.each([
    ".segment.active",
    ".settings-tab.active",
    ".share-bar > .share-seg:first-child",
    ".share-bar > .share-seg:last-child",
    ".share-bar > .share-seg:only-child",
  ])("%s no vuelve a redondear las esquinas", (selector) => {
    expect(declarations(css, selector)["border-radius"] ?? "0").toBe("0");
  });

  it.each([".segment.active", ".settings-tab.active"])("%s no lleva sombra", (selector) => {
    expect(declarations(css, selector)["box-shadow"] ?? "none").toBe("none");
  });
});

describe("columnas y leyendas de gráficos rectas", () => {
  it.each([".column-seg", ".column-single"])("%s tiene esquinas rectas", (selector) => {
    expect(declarations(css, selector)["border-radius"]).toBe("0");
  });

  it.each([
    ".column-stack > .column-seg:first-child",
    ".column-stack > .column-seg:last-child",
    ".column-stack > .column-seg:only-child",
  ])("%s no vuelve a redondear las esquinas", (selector) => {
    expect(declarations(css, selector)["border-radius"] ?? "0").toBe("0");
  });

  it.each([".with-dot i", ".legend i", ".share-list i", ".agent-dots i", ".palette-dot"])(
    "la muestra de color %s es un cuadrado de 8 px recto",
    (selector) => {
      expect(declarations(css, selector)).toMatchObject({ width: "8px", height: "8px", "border-radius": "0" });
    },
  );

  it.each([".status-dot", ".live-dot", ".brand-logo"])("%s sigue siendo circular", (selector) => {
    expect(declarations(css, selector)["border-radius"]).toBe("50%");
  });
});

describe("controles rectos", () => {
  it("--control-radius vale 0", () => {
    expect(declarations(css, DARK)["--control-radius"]).toBe("0");
  });

  it.each([".button", ".select", ".chip-button", ".search", ".field input", ".budget-field", ".scoped-add input"])(
    "%s usa el radio común var(--control-radius)",
    (selector) => {
      expect(declarations(css, selector)["border-radius"]).toBe("var(--control-radius)");
    },
  );
});

describe("elementos de interfaz rectos", () => {
  it.each([
    "kbd",
    ".nav-new",
    ".badge",
    ".tag",
    ".src-tag",
    ".compare-pill",
    ".live",
    ".nav-item",
    ".sidebar-toggle",
    ".menu-item",
    ".select-option",
    ".palette-item",
    ".price-input",
    ".price-group-head",
    ".range input",
    ".checklist li",
    ".today-session-row",
    ":focus-visible",
    ".switch",
    ".switch::after",
  ])("%s tiene esquinas rectas", (selector) => {
    expect(declarations(css, selector)["border-radius"]).toBe("0");
  });

  it("el pulgar del interruptor sigue siendo un cuadrado de 12 px", () => {
    expect(declarations(css, ".switch::after")).toMatchObject({ width: "12px", height: "12px" });
  });
});

describe("ventanas flotantes rectas", () => {
  it.each([".popover", ".dialog", ".palette", ".select-list", ".tooltip"])("%s tiene esquinas rectas", (selector) => {
    expect(declarations(css, selector)["border-radius"]).toBe("0");
  });

  it.each([".popover", ".palette", ".select-list", ".tooltip"])("%s conserva su sombra", (selector) => {
    expect(declarations(css, selector)["box-shadow"]).toMatch(/^0 \d+px \d+px rgb\(0 0 0 \/ 0\.\d+\)$/);
  });
});

describe("menú lateral con el acento de las tarjetas", () => {
  const SIDEBAR_EDGE = "linear-gradient(180deg, var(--card-edge), transparent 40%, transparent 65%, var(--border)) 1";
  const BORDER_PROPS = ["border", "border-right", "border-image", "border-width", "border-right-width"];
  const narrowSidebarMedia = () => css.match(/@media \(max-width: 940px\) \{([\s\S]*?)\n\}/)?.[1] ?? "";

  it(".sidebar pinta su borde derecho de 1 px con el degradado vertical de las tarjetas", () => {
    expect(declarations(css, ".sidebar")).toMatchObject({
      "border-right": "1px solid var(--border)",
      "border-image": SIDEBAR_EDGE,
    });
  });

  it.each([
    ["el panel plegado", () => declarations(css, ".sidebar.collapsed")],
    ["la media query de 940 px", () => declarations(narrowSidebarMedia(), ".sidebar")],
    ["la media query de 940 px (plegado)", () => declarations(narrowSidebarMedia(), ".sidebar.collapsed")],
  ])("%s no redefine el borde del panel", (_, decls) => {
    const found = decls();
    expect(BORDER_PROPS.filter((prop) => prop in found)).toEqual([]);
  });

  it("la media query de 940 px existe y pliega el panel", () => {
    expect(declarations(narrowSidebarMedia(), ".sidebar").width).toBe("60px");
  });

  it(".nav-item.active lleva una barra recta de 2 px en --card-edge a la izquierda y conserva fondo y texto", () => {
    expect(declarations(css, ".nav-item.active")).toMatchObject({
      "box-shadow": "inset 2px 0 0 var(--card-edge)",
      background: "var(--surface-3)",
      color: "var(--text-primary)",
    });
  });

  it.each([
    ["en el panel desplegado", () => declarations(css, ".nav-item.active")],
    ["en el panel plegado", () => declarations(css, ".sidebar.collapsed .nav-item.active")],
    ["en la media query de 940 px", () => declarations(narrowSidebarMedia(), ".sidebar .nav-item.active")],
  ])("el elemento activo no cambia padding, margen ni borde %s", (_, decls) => {
    const found = decls();
    expect(["padding", "padding-left", "margin", "margin-left", "border", "border-left"].filter((prop) => prop in found)).toEqual([]);
  });
});

describe("helper topLevelBlocks", () => {
  it("devuelve reglas y at-rules de primer nivel con el cuerpo anidado completo", () => {
    const sample = "/* x { } */ .a { color: red; } @supports  not (x) { * { b: 1; } }";
    expect(topLevelBlocks(sample)).toEqual([
      { prelude: ".a", body: " color: red; " },
      { prelude: "@supports not (x)", body: " * { b: 1; } " },
    ]);
  });
});

describe("barras de scroll finas en color de acento", () => {
  const FALLBACK = "@supports not selector(::-webkit-scrollbar)";
  const scrollbarBlocks = () => topLevelBlocks(css).filter(({ prelude }) => prelude.includes("scrollbar"));
  const fallbackBody = () => topLevelBlocks(css).find(({ prelude }) => prelude === FALLBACK)?.body ?? "";

  it.each([
    ["::-webkit-scrollbar", { width: "6px", height: "6px" }],
    ["::-webkit-scrollbar-track", { background: "transparent" }],
    ["::-webkit-scrollbar-corner", { background: "transparent" }],
    ["::-webkit-scrollbar-button", { display: "none", width: "0", height: "0" }],
    ["::-webkit-scrollbar-thumb", { background: "color-mix(in srgb, var(--accent) 70%, transparent)", "border-radius": "3px" }],
  ])("%s declara exactamente los valores esperados", (selector, expected) => {
    expect(declarations(css, selector)).toEqual(expected);
  });

  it("::-webkit-scrollbar-thumb:hover pasa al acento opaco sin cambiar el grosor", () => {
    const hover = declarations(css, "::-webkit-scrollbar-thumb:hover");
    expect(hover.background).toBe("var(--accent)");
    expect([hover.width, hover.height].filter((v) => v !== undefined && v !== "6px")).toEqual([]);
  });

  it(`el fallback estándar vive en ${FALLBACK} con barra fina en acento sobre carril transparente`, () => {
    expect(declarations(fallbackBody(), "*")).toEqual({
      "scrollbar-width": "thin",
      "scrollbar-color": "var(--accent) transparent",
    });
  });

  it("scrollbar-width y scrollbar-color no aparecen fuera del fallback", () => {
    const outside = topLevelBlocks(css)
      .filter(({ prelude }) => prelude !== FALLBACK)
      .map(({ prelude, body }) => `${prelude}{${body}}`)
      .join("\n");
    expect(outside).not.toMatch(/scrollbar-(width|color)\s*:/);
  });

  it("el bloque de scrollbar no usa literales de color, solo el token de acento y transparent", () => {
    const blocks = scrollbarBlocks();
    expect(blocks.length).toBeGreaterThan(0);
    const values = blocks.map(({ body }) => body.replace(/[\w-]+\s*:/g, " ").replace(/var\(--[\w-]+\)/g, " ")).join(" ");
    const words = values.match(/[a-z][a-z-]*/gi) ?? [];
    expect(words.filter((w) => !["transparent", "color-mix", "in", "srgb", "none", "thin", "px"].includes(w))).toEqual([]);
    expect(values).not.toMatch(/#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(/i);
  });
});
