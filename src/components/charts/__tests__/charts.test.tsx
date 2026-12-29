// @vitest-environment jsdom
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { AreaLine, ContributionCalendar, DualAxis, HBars, Meter, ProgressBar, ShareBar, Sparkline, StackedArea, type StackedBar } from "../index";
import { AXIS_BOTTOM, AXIS_LEFT } from "../frame";
import { setLang } from "../../../lib/i18n";
import { fmt } from "../../../lib/format";

setLang("es");

const bars: StackedBar[] = [
  {
    key: "d1",
    label: "4 dic",
    segments: [
      { key: "claude-code", label: "Claude Code", color: "var(--cat-1)", value: 6 },
      { key: "codex", label: "Codex", color: "var(--cat-2)", value: 2 },
    ],
  },
  { key: "d2", label: "5 dic", segments: [{ key: "claude-code", label: "Claude Code", color: "var(--cat-1)", value: 3 }] },
];

const imgs = () => screen.getAllByRole("img");

describe("AreaLine", () => {
  it("con marcas en los índices pedidos", () => {
    const { container } = render(<AreaLine values={[1, 3, 4, 8]} labels={["a", "b", "c", "d"]} ariaLabel="Coste acumulado" markers={[1, 3]} />);
    expect(screen.getByRole("img", { name: "Coste acumulado" })).toBeTruthy();
    expect(container.querySelectorAll(".marker")).toHaveLength(2);
  });
});

describe("DualAxis", () => {
  it("barras neutras y línea de acento con sus dos ejes", () => {
    const { container } = render(<DualAxis labels={["1", "2"]} bars={[3, 5]} line={[1.5, 4]} ariaLabel="Commits y gasto" barLabel="Commits" lineLabel="Gasto en IA" />);
    expect(screen.getByRole("img", { name: "Commits y gasto" })).toBeTruthy();
    expect(container.querySelectorAll(".bar")).toHaveLength(2);
    expect(container.querySelector("path.line")!.getAttribute("stroke")).toBe("var(--accent)");
    expect(container.querySelector(".axis-left")!.textContent).toContain("Commits");
    expect(container.querySelector(".axis-right")!.textContent).toContain("Gasto en IA");
  });
});

describe("DualAxis comparte la cuadrícula entre sus dos ejes", () => {
  it.each([
    // 5 commits → 5 tramos enteros; el gasto (4) por sí solo pediría 4
    [[3, 5], [1.5, 4]],
    [[2], [0.37]],
    [[0, 0], [0, 0]],
    [[12, 40], [3.2, 87]],
  ])("barras %j y línea %j: mismas marcas y cada etiqueta derecha sobre una línea de la cuadrícula", (barsV, lineV) => {
    const { container } = render(<DualAxis labels={barsV.map(String)} bars={barsV} line={lineV} ariaLabel="g" barLabel="Commits" lineLabel="Gasto" />);
    const left = [...container.querySelectorAll(".axis-left .grid text")];
    const right = [...container.querySelectorAll(".axis-right text:not(.axis-unit)")];
    const gridYs = new Set([...container.querySelectorAll(".axis-left .grid line")].map((l) => l.getAttribute("y1")));
    expect(right).toHaveLength(left.length);
    right.forEach((t) => expect(gridYs).toContain(t.getAttribute("y")));
  });
});

describe("DualAxis con pocos días", () => {
  /** Inicio y ancho de cada barra a partir de su trazado `M{x},…H{x+w-r}…`. */
  const barBoxes = (container: HTMLElement) =>
    [...container.querySelectorAll(".bar")].map((b) => {
      const nums = (b.getAttribute("d") ?? "").match(/-?\d+(\.\d+)?/g)!.map(Number);
      const x = nums[0];
      const right = nums[nums.length - 3];
      return { x, width: right - x };
    });

  it("un solo día: barra estrecha centrada y el gasto como punto visible", () => {
    const { container } = render(<DualAxis labels={["hoy"]} bars={[1]} line={[2.5]} ariaLabel="g" barLabel="Commits" lineLabel="Gasto" />);
    const [box] = barBoxes(container);
    expect(box.width).toBe(28);
    // Ancho de prueba 800: hueco de 712 px desde el eje izquierdo; centro en 44 + 356.
    expect(box.x + box.width / 2).toBe(AXIS_LEFT + 356);
    const point = container.querySelector("circle.line-point")!;
    expect(point.getAttribute("cx")).toBe(String(AXIS_LEFT + 356));
    expect(point.getAttribute("fill")).toBe("var(--accent)");
  });

  it("tres días: barras limitadas y centradas en sus huecos, línea sin puntos sueltos", () => {
    const { container } = render(<DualAxis labels={["a", "b", "c"]} bars={[1, 2, 3]} line={[1, 2, 3]} ariaLabel="g" barLabel="Commits" lineLabel="Gasto" />);
    const slot = 712 / 3;
    barBoxes(container).forEach((box, i) => {
      expect(box.width).toBe(28);
      expect(box.x + box.width / 2).toBeCloseTo(AXIS_LEFT + i * slot + slot / 2);
    });
    expect(container.querySelectorAll("circle.line-point")).toHaveLength(0);
  });

  it("muchos días: las barras siguen ocupando su hueco", () => {
    const n = 30;
    const labels = Array.from({ length: n }, (_, i) => String(i));
    const { container } = render(<DualAxis labels={labels} bars={labels.map(() => 1)} line={labels.map(() => 1)} ariaLabel="g" barLabel="Commits" lineLabel="Gasto" />);
    expect(barBoxes(container)[0].width).toBeCloseTo(712 / n - 3);
  });
});

describe("ShareBar", () => {
  const items = [
    { key: "a", label: "alfa", value: 3, color: "var(--cat-1)" },
    { key: "b", label: "beta", value: 1, color: "var(--cat-2)" },
  ];
  const share = (extra: Partial<Parameters<typeof ShareBar>[0]> = {}) =>
    render(<ShareBar ariaLabel="Reparto por modelo" items={items} format={(v) => `$${v}`} {...extra} />);

  it("una barra apilada con un segmento por elemento, en su orden y del ancho de su parte", () => {
    const { container } = share();
    const bar = screen.getByRole("img", { name: "Reparto por modelo" });
    const segs = [...bar.querySelectorAll<HTMLElement>(".share-seg")];
    expect(segs.map((s) => [s.style.width, s.style.background])).toEqual([
      ["75%", "var(--cat-1)"],
      ["25%", "var(--cat-2)"],
    ]);
    expect(segs.map((s) => s.getAttribute("title"))).toEqual(["alfa · $3 · 75%", "beta · $1 · 25%"]);
    expect(container.querySelector("svg")).toBeNull();
  });

  it("lista legible con color, nombre, importe y porcentaje en el mismo orden", () => {
    const { container } = share();
    const rows = [...container.querySelectorAll(".share-row")];
    expect(rows.map((r) => [...r.children].map((c) => c.textContent))).toEqual([
      ["", "alfa", "$3", "75%"],
      ["", "beta", "$1", "25%"],
    ]);
    expect(rows.map((r) => (r.querySelector(".legend-swatch") as HTMLElement).style.background)).toEqual(["var(--cat-1)", "var(--cat-2)"]);
  });

  it("pie opcional bajo la lista", () => {
    const { container, rerender } = share({ footer: "$4 con precio" });
    expect(container.querySelector(".share-foot")!.textContent).toBe("$4 con precio");
    rerender(<ShareBar ariaLabel="x" items={items} format={String} />);
    expect(container.querySelector(".share-foot")).toBeNull();
  });

  it("sin total no pinta segmentos y los porcentajes son 0 %", () => {
    const { container } = render(<ShareBar ariaLabel="x" items={[{ key: "a", label: "a", value: 0, color: "red" }]} format={String} />);
    expect(container.querySelectorAll(".share-seg")).toHaveLength(0);
    expect(container.querySelector(".share-row")!.lastElementChild!.textContent).toBe("0%");
  });
});

describe("HBars y ProgressBar", () => {
  it("barras proporcionales al máximo", () => {
    const { container } = render(
      <HBars
        ariaLabel="Reparto por agente"
        items={[
          { key: "a", label: "Claude Code", value: 10, text: "$10" },
          { key: "b", label: "Codex", value: 5, text: "$5" },
        ]}
      />,
    );
    const fills = [...container.querySelectorAll<HTMLElement>(".hbar-fill")].map((x) => x.style.width);
    expect(fills).toEqual(["100%", "50%"]);
  });

  it("progreso acotado al 100 %", () => {
    render(<ProgressBar value={262.4} max={250} label="Presupuesto" tone="error" />);
    const bar = screen.getByRole("progressbar", { name: "Presupuesto" });
    expect(bar.getAttribute("aria-valuenow")).toBe("100");
    expect(bar.className).toContain("progress-error");
  });
});

describe("Sparkline", () => {
  it("decorativo sin etiqueta: área translúcida del mismo color", () => {
    const { container } = render(<Sparkline className="s" values={[0, 1]} color="red" width={100} height={20} />);
    const svg = container.querySelector("svg")!;
    expect(svg.getAttribute("aria-hidden")).toBe("true");
    expect(svg.getAttribute("role")).toBeNull();
    expect(svg.getAttribute("viewBox")).toBe("0 0 100 20");
    const [area, line] = [...svg.querySelectorAll("path")];
    expect(area.getAttribute("fill")).toBe("red");
    expect(area.getAttribute("fill-opacity")).toBe("0.15");
    expect(line.getAttribute("d")).toBe("M0.0,18.0L100.0,4.0");
  });

  it("con etiqueta es una imagen y el área puede tener su propio relleno", () => {
    render(<Sparkline className="s" values={[1]} color="red" areaFill="blue" width={100} height={20} label="Gasto" />);
    const svg = screen.getByRole("img", { name: "Gasto" });
    expect(svg.getAttribute("aria-hidden")).toBeNull();
    const area = svg.querySelector("path")!;
    expect(area.getAttribute("fill")).toBe("blue");
    expect(area.getAttribute("fill-opacity")).toBeNull();
  });
});

describe("Meter", () => {
  it("relleno proporcional, decorativo y del acento por defecto", () => {
    const { container } = render(<Meter value={1} max={4} />);
    const meter = container.firstElementChild as HTMLElement;
    expect(meter.getAttribute("aria-hidden")).toBe("true");
    expect(meter.className).toBe("meter meter-accent");
    expect((meter.firstElementChild as HTMLElement).style.width).toBe("25%");
  });

  it("tono neutro y alto a medida", () => {
    const { container } = render(<Meter value={2} max={2} tone="neutral" height={3} />);
    const meter = container.firstElementChild as HTMLElement;
    expect(meter.className).toBe("meter meter-neutral");
    expect(meter.style.height).toBe("3px");
  });
});

describe("ContributionCalendar", () => {
  const today = new Date(2026, 11, 12);
  const days = [
    { date: "2025-12-29", count: 6 },
    { date: "2026-01-01", count: 2 },
    { date: "2026-12-03", count: 12 },
    { date: "2026-12-04", count: 7 },
  ];
  const cal = () => render(<ContributionCalendar days={days} today={today} lang="es" />);

  it("año natural: 53 semanas, nivel por día y anuncio del día con foco", () => {
    cal();
    const grid = screen.getByRole("grid", { name: /Contribuciones/ });
    expect(grid.querySelectorAll("[role='gridcell']")).toHaveLength(53 * 7);
    const cell = screen.getByRole("gridcell", { name: "12 contribuciones el 3 dic 2026" });
    expect(cell.getAttribute("data-level")).toBe("4");
    fireEvent.focus(cell);
    expect(screen.getByText("12 contribuciones el 3 dic 2026", { selector: "[aria-live]" })).toBeTruthy();
  });

  it("los días del año anterior y los futuros son celdas vacías e inertes, sin «0 contribuciones»", () => {
    const { container } = cal();
    expect(screen.queryByRole("gridcell", { name: /29 dic 2025/ })).toBeNull();
    expect(screen.queryByRole("gridcell", { name: /13 dic 2026/ })).toBeNull();
    const blank = [...container.querySelectorAll<HTMLElement>(".cal-future")];
    // 3 días de 2025 (29-31 dic) + 13 dic 2026 a 3 ene 2027 (22 días).
    expect(blank).toHaveLength(3 + 22);
    expect(blank.every((c) => c.getAttribute("aria-label") === "" && !c.title && c.tabIndex === -1 && !c.hasAttribute("tabindex"))).toBe(true);
  });

  it("los meses van de «ene» a «dic» sin el diciembre anterior", () => {
    const { container } = cal();
    const months = [...container.querySelectorAll(".cal-months span")].map((m) => m.textContent);
    expect(months).toEqual(["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"]);
  });

  it("con las flechas se mueve al día siguiente", () => {
    cal();
    const cell = screen.getByRole("gridcell", { name: "12 contribuciones el 3 dic 2026" });
    cell.focus();
    fireEvent.keyDown(cell, { key: "ArrowDown" });
    expect(document.activeElement?.getAttribute("aria-label")).toBe("7 contribuciones el 4 dic 2026");
    fireEvent.keyDown(document.activeElement!, { key: "ArrowLeft" });
    expect(document.activeElement?.getAttribute("aria-label")).toBe("0 contribuciones el 27 nov 2026");
  });

  it("desde el 1 ene las flechas no salen hacia los huecos del año anterior", () => {
    cal();
    const first = screen.getByRole("gridcell", { name: "2 contribuciones el 1 ene 2026" });
    first.focus();
    fireEvent.focus(first);
    fireEvent.keyDown(first, { key: "ArrowUp" });
    fireEvent.keyDown(document.activeElement!, { key: "ArrowLeft" });
    expect(document.activeElement).toBe(first);
    expect(first.tabIndex).toBe(0);
    const week2 = screen.getByRole("gridcell", { name: "0 contribuciones el 8 ene 2026" });
    week2.focus();
    fireEvent.keyDown(week2, { key: "ArrowLeft" });
    expect(document.activeElement).toBe(first);
  });

  it("un único manejador en la rejilla: las celdas llevan su índice y no manejadores propios", () => {
    const { container } = cal();
    const cells = [...container.querySelectorAll<HTMLElement>("[role='gridcell']")];
    expect(cells.every((c, n) => c.dataset.i !== undefined && Number(c.dataset.i) >= 0 && (n === 0 || c.dataset.i !== cells[n - 1].dataset.i))).toBe(true);
    // Índice por columnas: la fila r de la semana w es la celda w·7 + r.
    const dec3 = screen.getByRole("gridcell", { name: "12 contribuciones el 3 dic 2026" });
    const dec4 = screen.getByRole("gridcell", { name: "7 contribuciones el 4 dic 2026" });
    expect(Number(dec4.dataset.i)).toBe(Number(dec3.dataset.i) + 1);
  });

  it("al enfocar una celda pasa a ser la única con tabindex 0 y se anuncia", () => {
    cal();
    const cell = screen.getByRole("gridcell", { name: "2 contribuciones el 1 ene 2026" });
    fireEvent.focus(cell);
    expect(cell.tabIndex).toBe(0);
    const focusable = screen.getAllByRole("gridcell").filter((c) => c.getAttribute("tabindex") === "0");
    expect(focusable).toEqual([cell]);
    expect(screen.getByText("2 contribuciones el 1 ene 2026", { selector: "[aria-live]" })).toBeTruthy();
  });

  it("enfocar una celda vacía no cambia la activa ni anuncia nada", () => {
    const { container } = cal();
    const blank = container.querySelector<HTMLElement>(".cal-future")!;
    fireEvent.focus(blank);
    expect(container.querySelector("[aria-live]")!.textContent).toBe("");
    expect(screen.getByRole("gridcell", { name: "0 contribuciones el 12 dic 2026" }).tabIndex).toBe(0);
  });

  it("con los mismos datos no vuelve a pintarse", () => {
    const spy = vi.spyOn(fmt, "date");
    const { rerender } = cal();
    const n = spy.mock.calls.length;
    expect(n).toBeGreaterThan(0);
    rerender(<ContributionCalendar days={days} today={today} lang="es" />);
    expect(spy.mock.calls.length).toBe(n);
    spy.mockRestore();
  });

  it("formatea cada fecha una sola vez por pintado", () => {
    const spy = vi.spyOn(fmt, "date");
    cal();
    // 365 días de 2026 con dato (pasados o de hoy) como mucho; antes eran dos por celda.
    expect(spy.mock.calls.length).toBeLessThanOrEqual(365);
    spy.mockRestore();
  });

  it("celdas y leyenda usan la escala del acento (--heat-N), que sigue al arcoíris", () => {
    const { container } = cal();
    const cell = screen.getByRole("gridcell", { name: "12 contribuciones el 3 dic 2026" });
    expect(cell.style.background).toBe("var(--heat-4)");
    const legend = Array.from(container.querySelectorAll<HTMLElement>(".cal-legend .cal-cell")).map((c) => c.style.background);
    expect(legend).toEqual([0, 1, 2, 3, 4].map((l) => `var(--heat-${l})`));
    expect(container.innerHTML).not.toContain("--contrib");
  });

  it.each([
    [new Date(2026, 11, 12), 53],
    [new Date(2040, 5, 1), 54],
  ])("columnas fluidas en meses y filas, una por semana del año (%s)", (when, weeks) => {
    const { container } = render(<ContributionCalendar days={[]} today={when} lang="es" />);
    // jsdom normaliza `minmax(0, 1fr)` a `0px`.
    const template = `repeat(${weeks}, minmax(0px, 1fr))`;
    expect((container.querySelector(".cal-months") as HTMLElement).style.gridTemplateColumns).toBe(template);
    const rows = Array.from(container.querySelectorAll<HTMLElement>("[role='row']"));
    expect(rows).toHaveLength(7);
    for (const r of rows) expect(r.style.gridTemplateColumns).toBe(template);
    expect((container.querySelector(".calendar") as HTMLElement).style.getPropertyValue("--weeks")).toBe(String(weeks));
  });

  it("el año va en un contenedor con scroll horizontal que empieza en la semana más reciente", () => {
    const width = vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(700);
    const { container } = cal();
    const scroller = container.querySelector(".cal-scroll") as HTMLElement;
    expect(scroller.contains(screen.getByRole("grid"))).toBe(true);
    expect(scroller.contains(container.querySelector(".cal-months"))).toBe(true);
    expect(scroller.contains(container.querySelector(".cal-legend"))).toBe(false);
    expect(scroller.scrollLeft).toBe(700);
    width.mockRestore();
  });

  it("el CSS deja el calendario dentro de su tarjeta: scroll propio, celdas cuadradas de 6 a 11 px y pie que se parte", () => {
    const css = readFileSync(resolve(__dirname, "../../../styles/app.css"), "utf8");
    expect(css).not.toMatch(/\.calendar \{[^}]*max-content/);
    expect(css).toMatch(/\.cal-scroll \{[^}]*overflow-x: auto/);
    expect(css).toMatch(/\.calendar \{[^}]*max-width: calc\(14px \+ var\(--weeks\) \* 13px\)/);
    expect(css).toContain(".cal-inner { min-width: calc(14px + var(--weeks) * 8px); }");
    // Las etiquetas de los días (11 px) no deben estirar filas de celdas más bajas.
    expect(css).toMatch(/\.cal-days \{[^}]*contain: size/);
    expect(css).toContain(".cal-row .cal-cell { width: auto; height: auto; aspect-ratio: 1; }");
    expect(css).toMatch(/\.cal-foot \{[^}]*flex-wrap: wrap/);
  });
});

it("todos los gráficos tienen role img o grid con nombre", () => {
  render(<StackedArea bars={bars} ariaLabel="uno" />);
  expect(imgs().every((x) => x.getAttribute("aria-label"))).toBe(true);
});

describe("StackedArea", () => {
  it("un área translúcida y una línea por agente, sin barras", () => {
    const { container } = render(<StackedArea bars={bars} ariaLabel="Gasto por día" />);
    expect(screen.getByRole("img", { name: "Gasto por día" })).toBeTruthy();
    const areas = [...container.querySelectorAll("path.area")];
    const lines = [...container.querySelectorAll("path.line")];
    expect(areas.map((a) => a.getAttribute("fill"))).toEqual(["var(--cat-1)", "var(--cat-2)"]);
    expect(areas.every((a) => Number(a.getAttribute("fill-opacity")) >= 0.18 && Number(a.getAttribute("fill-opacity")) <= 0.25)).toBe(true);
    expect(lines.map((l) => l.getAttribute("stroke"))).toEqual(["var(--cat-1)", "var(--cat-2)"]);
    expect(lines.every((l) => l.getAttribute("stroke-width") === "1.5" && l.getAttribute("vector-effect") === "non-scaling-stroke" && l.getAttribute("fill") === "none")).toBe(true);
    expect(lines.every((l) => !/[CQS]/.test(l.getAttribute("d")!))).toBe(true);
    expect(container.querySelector(".seg, .seg-top, .bar")).toBeNull();
  });

  it("eje Y con importes y eje X con las fechas", () => {
    const { container } = render(<StackedArea bars={bars} ariaLabel="x" format={(v) => `${v} USD`} axisFormat={(v) => `$${v}`} />);
    const texts = [...container.querySelectorAll(".axis-text")].map((t) => t.textContent);
    expect(texts).toEqual(expect.arrayContaining(["$0", "$8", "4 dic", "5 dic"]));
    expect(container.querySelectorAll(".grid line").length).toBe(5);
  });

  it("al pasar el ratón: guía vertical, puntos en cada banda y tooltip con cada agente y el total", () => {
    const { container } = render(<StackedArea bars={bars} ariaLabel="x" format={(v) => `${v} USD`} />);
    expect(screen.queryByRole("tooltip")).toBeNull();
    fireEvent.mouseEnter(container.querySelectorAll("rect.hit")[0]);
    expect(container.querySelector("line.guide")).toBeTruthy();
    expect([...container.querySelectorAll("circle.dot")].map((c) => c.getAttribute("fill"))).toEqual(["var(--cat-1)", "var(--cat-2)"]);
    const tip = screen.getByRole("tooltip");
    expect(tip.querySelector(".tip-title")!.textContent).toBe("4 dic");
    expect([...tip.querySelectorAll(".tip-row")].map((r) => r.textContent)).toEqual(["Codex2 USD", "Claude Code6 USD", "Total8 USD"]);
    expect(container.querySelectorAll("circle.dot")[1].getAttribute("cy")).toBe("0");
    fireEvent.mouseEnter(container.querySelectorAll("rect.hit")[1]);
    expect(screen.getByRole("tooltip").querySelector(".tip-title")!.textContent).toBe("5 dic");
    expect([...screen.getByRole("tooltip").querySelectorAll(".tip-row")].map((r) => r.textContent)).toEqual(["Codex0 USD", "Claude Code3 USD", "Total3 USD"]);
    fireEvent.mouseLeave(container.querySelector("svg")!);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("los segmentos en otro orden se leen por su clave", () => {
    const swapped = { key: "d2", label: "5 dic", segments: [{ key: "codex", label: "Codex", color: "var(--cat-2)", value: 1 }, { key: "claude-code", label: "Claude Code", color: "var(--cat-1)", value: 3 }] };
    const { container } = render(<StackedArea bars={[bars[0], swapped]} ariaLabel="x" format={(v) => `${v} USD`} />);
    fireEvent.mouseEnter(container.querySelectorAll("rect.hit")[1]);
    expect([...screen.getByRole("tooltip").querySelectorAll(".tip-row")].map((r) => r.textContent)).toEqual(["Codex1 USD", "Claude Code3 USD", "Total4 USD"]);
  });

  it("al mover el ratón la capa fija del gráfico no se vuelve a crear", () => {
    const { container } = render(<StackedArea bars={bars} ariaLabel="x" />);
    const area = container.querySelector("path.area")!;
    const hit = container.querySelectorAll("rect.hit")[1];
    const onEnter = Object.entries(hit).find(([k]) => k.startsWith("__reactProps"))![1].onMouseEnter;
    fireEvent.mouseEnter(container.querySelectorAll("rect.hit")[0]);
    fireEvent.mouseEnter(hit);
    expect(container.querySelector("path.area")).toBe(area);
    // Mismo manejador: React no ha tenido que rehacer las zonas de ratón.
    expect(Object.entries(hit).find(([k]) => k.startsWith("__reactProps"))![1].onMouseEnter).toBe(onEnter);
  });

  it("un agente sin gasto ese día sigue en el tooltip a 0 y sin punto", () => {
    const zero = { ...bars[1], segments: [...bars[1].segments, { key: "codex", label: "Codex", color: "var(--cat-2)", value: 0 }] };
    const { container } = render(<StackedArea bars={[bars[0], zero]} ariaLabel="x" format={(v) => `${v} USD`} />);
    fireEvent.mouseEnter(container.querySelectorAll("rect.hit")[1]);
    expect(container.querySelectorAll("circle.dot").length).toBe(1);
    expect([...screen.getByRole("tooltip").querySelectorAll(".tip-row")].map((r) => r.textContent)).toEqual(["Codex0 USD", "Claude Code3 USD", "Total3 USD"]);
  });

  it("línea superpuesta con un punto por día, alineada con las bandas", () => {
    const { container } = render(<StackedArea bars={bars} ariaLabel="x" lines={[{ key: "avg", label: "Media móvil 7 días", values: [8, 4] }]} />);
    const d = container.querySelector("path.overlay-line[data-line='avg']")!.getAttribute("d")!;
    const plotH = 260 - AXIS_BOTTOM;
    expect(d).toBe(`M${AXIS_LEFT},0L800,${plotH / 2}`);
    expect(container.querySelector("path.overlay-line")!.getAttribute("fill")).toBe("none");
  });

  it("las líneas y el umbral amplían el eje Y para que se vean", () => {
    const top = (el: HTMLElement) => Math.max(...[...el.querySelectorAll(".grid .axis-text")].map((t) => Number(t.textContent)));
    const withLine = render(<StackedArea bars={bars} ariaLabel="x" axisFormat={String} lines={[{ key: "avg", label: "m", values: [20, 1] }]} />);
    expect(top(withLine.container)).toBeGreaterThanOrEqual(20);
    withLine.unmount();
    const withThreshold = render(<StackedArea bars={bars} ariaLabel="x" axisFormat={String} threshold={{ value: 30, label: "Presupuesto diario" }} />);
    expect(top(withThreshold.container)).toBeGreaterThanOrEqual(30);
  });

  it("umbral: línea horizontal a su valor con su etiqueta; sin umbral o a 0 no se pinta", () => {
    const { container, rerender } = render(<StackedArea bars={bars} ariaLabel="x" threshold={{ value: 5, label: "Presupuesto diario" }} />);
    const plotH = 260 - AXIS_BOTTOM;
    const line = container.querySelector(".threshold line")!;
    expect(Number(line.getAttribute("y1"))).toBeCloseTo(plotH * (3 / 8));
    expect(line.getAttribute("y2")).toBe(line.getAttribute("y1"));
    expect(Number(line.getAttribute("x1"))).toBe(AXIS_LEFT);
    expect(container.querySelector(".threshold")!.textContent).toContain("Presupuesto diario");
    rerender(<StackedArea bars={bars} ariaLabel="x" threshold={{ value: 0, label: "Presupuesto diario" }} />);
    expect(container.querySelector(".threshold")).toBeNull();
    rerender(<StackedArea bars={bars} ariaLabel="x" />);
    expect(container.querySelector(".threshold")).toBeNull();
  });

  it("clic en la columna de un día y cursor de enlace solo si hay manejador", () => {
    const onBar = vi.fn();
    const { container, rerender } = render(<StackedArea bars={bars} ariaLabel="x" onBarClick={onBar} />);
    const hit = container.querySelector("[data-bar='d2'] .hit")!;
    expect(hit.getAttribute("style")).toContain("cursor: pointer");
    fireEvent.click(hit);
    expect(onBar).toHaveBeenCalledWith(1);
    rerender(<StackedArea bars={bars} ariaLabel="x" />);
    expect(container.querySelector("[data-bar='d2'] .hit")!.getAttribute("style") ?? "").not.toContain("pointer");
  });

  it("línea extra en el tooltip solo cuando la hay", () => {
    const extra = (i: number) => (i === 0 ? "Media 7 días: 8 USD" : null);
    const { container } = render(<StackedArea bars={bars} ariaLabel="x" tooltipExtra={extra} />);
    fireEvent.mouseEnter(container.querySelector("[data-bar='d1'] .hit")!);
    expect(screen.getByRole("tooltip").querySelector(".tip-extra")!.textContent).toBe("Media 7 días: 8 USD");
    fireEvent.mouseEnter(container.querySelector("[data-bar='d2'] .hit")!);
    expect(screen.getByRole("tooltip").querySelector(".tip-extra")).toBeNull();
  });

  it("sin transiciones de geometría", () => {
    const { container } = render(<StackedArea bars={bars} ariaLabel="x" lines={[{ key: "avg", label: "m", values: [1, 2] }]} threshold={{ value: 5, label: "p" }} />);
    expect(container.innerHTML).not.toContain("transition");
  });

  it("sin datos no pinta bandas", () => {
    const { container } = render(<StackedArea bars={[]} ariaLabel="x" />);
    expect(container.querySelectorAll("path.area, path.line").length).toBe(0);
  });
});

describe("el hover sobrevive a datos nuevos", () => {
  const tipTitle = () => screen.queryByRole("tooltip")?.querySelector(".tip-title")?.textContent ?? null;

  it("StackedArea: si desaparece el día señalado se quita el tooltip sin romper", () => {
    const { container, rerender } = render(<StackedArea bars={bars} ariaLabel="x" tooltipExtra={() => "extra"} />);
    fireEvent.mouseEnter(container.querySelector("[data-bar='d2'] .hit")!);
    expect(tipTitle()).toBe("5 dic");
    rerender(<StackedArea bars={[bars[0]]} ariaLabel="x" tooltipExtra={() => "extra"} />);
    expect(screen.queryByRole("tooltip")).toBeNull();
    expect(container.querySelector("line.guide")).toBeNull();
  });

  it("StackedArea: el tooltip sigue al mismo día aunque cambie su posición", () => {
    const d0 = { ...bars[1], key: "d0", label: "3 dic" };
    const { container, rerender } = render(<StackedArea bars={bars} ariaLabel="x" />);
    fireEvent.mouseEnter(container.querySelector("[data-bar='d2'] .hit")!);
    rerender(<StackedArea bars={[d0, ...bars]} ariaLabel="x" />);
    expect(tipTitle()).toBe("5 dic");
  });

  it("AreaLine: serie más corta con el ratón sobre el último punto", () => {
    const { container, rerender } = render(<AreaLine values={[1, 2, 3]} labels={["a", "b", "c"]} ariaLabel="x" />);
    fireEvent.mouseEnter(container.querySelectorAll("rect")[2]);
    expect(tipTitle()).toBe("c");
    rerender(<AreaLine values={[1, 2]} labels={["a", "b"]} ariaLabel="x" />);
    expect(screen.queryByRole("tooltip")).toBeNull();
    expect(container.querySelector("circle")).toBeNull();
  });

  it("DualAxis: serie más corta con el ratón sobre el último día", () => {
    const { container, rerender } = render(<DualAxis labels={["a", "b", "c"]} bars={[1, 2, 3]} line={[1, 2, 3]} ariaLabel="g" barLabel="Commits" lineLabel="Gasto" />);
    fireEvent.mouseEnter(container.querySelectorAll("rect")[2]);
    expect(tipTitle()).toBe("c");
    rerender(<DualAxis labels={["a", "b"]} bars={[1, 2]} line={[1, 2]} ariaLabel="g" barLabel="Commits" lineLabel="Gasto" />);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
});

describe("StackedArea con el teclado", () => {
  const three: StackedBar[] = [...bars, { key: "d3", label: "6 dic", segments: [{ key: "claude-code", label: "Claude Code", color: "var(--cat-1)", value: 1 }] }];
  const chart = () => screen.getByRole("group", { name: "Gasto" });
  const tipTitle = () => screen.queryByRole("tooltip")?.querySelector(".tip-title")?.textContent ?? null;
  const live = () => document.querySelector(".chart [aria-live='polite']")!.textContent;

  it("un único punto de tabulación; los días no son tabulables", () => {
    const { container } = render(<StackedArea bars={three} ariaLabel="Gasto" onBarClick={vi.fn()} />);
    expect(chart().getAttribute("tabindex")).toBe("0");
    expect(container.querySelectorAll("[tabindex]")).toHaveLength(1);
  });

  it("sin datos no es tabulable", () => {
    const { container } = render(<StackedArea bars={[]} ariaLabel="Gasto" />);
    expect(container.querySelector("[tabindex]")).toBeNull();
  });

  it("al enfocar muestra y anuncia el último día; al salir lo quita", () => {
    render(<StackedArea bars={three} ariaLabel="Gasto" format={(v) => `${v} USD`} />);
    fireEvent.focus(chart());
    expect(tipTitle()).toBe("6 dic");
    expect(live()).toBe("6 dic: 1 USD");
    fireEvent.blur(chart());
    expect(screen.queryByRole("tooltip")).toBeNull();
    expect(live()).toBe("");
  });

  it("flechas, Inicio y Fin recorren los días sin salirse", () => {
    render(<StackedArea bars={three} ariaLabel="Gasto" format={(v) => `${v} USD`} />);
    const c = chart();
    fireEvent.focus(c);
    expect(fireEvent.keyDown(c, { key: "ArrowRight" })).toBe(false);
    expect(tipTitle()).toBe("6 dic");
    fireEvent.keyDown(c, { key: "ArrowLeft" });
    expect(tipTitle()).toBe("5 dic");
    expect(live()).toBe("5 dic: 3 USD");
    fireEvent.keyDown(c, { key: "Home" });
    expect(tipTitle()).toBe("4 dic");
    expect(fireEvent.keyDown(c, { key: "ArrowLeft" })).toBe(false);
    expect(tipTitle()).toBe("4 dic");
    fireEvent.keyDown(c, { key: "ArrowRight" });
    expect(tipTitle()).toBe("5 dic");
    fireEvent.keyDown(c, { key: "End" });
    expect(tipTitle()).toBe("6 dic");
    expect(fireEvent.keyDown(c, { key: "a" })).toBe(true);
    expect(fireEvent.keyDown(c, { key: "Tab" })).toBe(true);
  });

  it("Intro y Espacio eligen el día enfocado", () => {
    const onBar = vi.fn();
    render(<StackedArea bars={three} ariaLabel="Gasto" onBarClick={onBar} />);
    const c = chart();
    fireEvent.focus(c);
    fireEvent.keyDown(c, { key: "ArrowLeft" });
    expect(fireEvent.keyDown(c, { key: "Enter" })).toBe(false);
    expect(onBar).toHaveBeenLastCalledWith(1);
    fireEvent.keyDown(c, { key: "Home" });
    expect(fireEvent.keyDown(c, { key: " " })).toBe(false);
    expect(onBar).toHaveBeenLastCalledWith(0);
    expect(onBar).toHaveBeenCalledTimes(2);
  });

  it("sin manejador Intro no hace nada", () => {
    render(<StackedArea bars={three} ariaLabel="Gasto" />);
    fireEvent.focus(chart());
    expect(fireEvent.keyDown(chart(), { key: "Enter" })).toBe(true);
  });

  it("con un día elegido empieza en él y lo anuncia como seleccionado", () => {
    render(<StackedArea bars={three} ariaLabel="Gasto" format={(v) => `${v} USD`} onBarClick={vi.fn()} selected={0} />);
    fireEvent.focus(chart());
    expect(tipTitle()).toBe("4 dic");
    expect(live()).toBe("4 dic: 8 USD, seleccionado");
    fireEvent.keyDown(chart(), { key: "ArrowRight" });
    expect(live()).toBe("5 dic: 3 USD");
  });

  it("describe el uso del teclado: por defecto o el texto dado", () => {
    const { rerender } = render(<StackedArea bars={three} ariaLabel="Gasto" />);
    const hint = () => document.getElementById(chart().getAttribute("aria-describedby")!)!.textContent;
    expect(hint()).toBe("Usa las flechas para recorrer el gráfico");
    rerender(<StackedArea bars={three} ariaLabel="Gasto" keyHint="Flechas para cambiar de día" />);
    expect(hint()).toBe("Flechas para cambiar de día");
  });
});
