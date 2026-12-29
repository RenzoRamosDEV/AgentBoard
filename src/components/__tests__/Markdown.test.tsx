// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { Markdown } from "../Markdown";

const md = (text: string) => render(<Markdown text={text} />).container;

describe("Markdown", () => {
  it("al cambiar el texto vuelve a analizarlo; con el mismo, conserva lo pintado", () => {
    const { container, rerender } = render(<Markdown text="uno" />);
    const p = container.querySelector("p")!;
    rerender(<Markdown text="uno" />);
    expect(container.querySelector("p")).toBe(p);
    rerender(<Markdown text="# dos" />);
    expect(container.querySelector("h2")!.textContent).toBe("dos");
  });

  it("encabezados de 1 a 6 niveles bajo el h1 de la pantalla", () => {
    const c = md("# Uno\n## Dos\n###### Seis\n####### siete");
    expect(c.querySelector("h2")!.textContent).toBe("Uno");
    expect(c.querySelector("h3")!.textContent).toBe("Dos");
    expect(c.querySelector("h6")!.textContent).toBe("Seis");
    expect(screen.getByText("####### siete").tagName).toBe("P");
  });

  it("párrafos separados por líneas en blanco y líneas unidas dentro del párrafo", () => {
    const c = md("uno\ndos\n\ntres");
    const ps = [...c.querySelectorAll("p")].map((p) => p.textContent);
    expect(ps).toEqual(["uno dos", "tres"]);
  });

  it("negrita, cursiva, código en línea y tachado", () => {
    md("a **b** _c_ *d* `e*f*` ~~g~~ __h__");
    expect(screen.getByText("b").tagName).toBe("STRONG");
    expect(screen.getByText("c").tagName).toBe("EM");
    expect(screen.getByText("d").tagName).toBe("EM");
    expect(screen.getByText("e*f*").tagName).toBe("CODE");
    expect(screen.getByText("g").tagName).toBe("DEL");
    expect(screen.getByText("h").tagName).toBe("STRONG");
  });

  it("marcas sin cerrar se quedan como texto", () => {
    const c = md("2 * 3 = 6 y **abierta");
    expect(c.textContent).toBe("2 * 3 = 6 y **abierta");
  });

  it("bloques de código con o sin lenguaje y sin interpretar el contenido", () => {
    const c = md("```ts\nconst a = **1**;\n# no es título\n```\ndespués");
    expect(c.querySelector("pre code")!.textContent).toBe("const a = **1**;\n# no es título");
    expect(c.querySelector("h2")).toBeNull();
    expect(screen.getByText("después").tagName).toBe("P");
  });

  it("un bloque de código sin cerrar llega hasta el final", () => {
    const c = md("```\nuno\ndos");
    expect(c.querySelector("pre code")!.textContent).toBe("uno\ndos");
  });

  it("listas con viñetas, numeradas y de tareas", () => {
    const c = md("- a\n* b\n+ c\n\n1. uno\n2) dos\n\n- [x] hecha\n- [ ] pendiente");
    const lists = c.querySelectorAll("ul, ol");
    expect([...lists].map((l) => l.tagName)).toEqual(["UL", "OL", "UL"]);
    expect([...lists[0].querySelectorAll("li")].map((l) => l.textContent)).toEqual(["a", "b", "c"]);
    expect([...lists[1].querySelectorAll("li")].map((l) => l.textContent)).toEqual(["uno", "dos"]);
    expect([...lists[2].querySelectorAll("li")].map((l) => l.textContent)).toEqual(["☑ hecha", "☐ pendiente"]);
  });

  it("citas", () => {
    const c = md("> citado\n> sigue");
    expect(c.querySelector("blockquote")!.textContent).toBe("citado sigue");
  });

  it("los enlaces se ven como texto con la URL en el tooltip y no navegan", () => {
    const c = md("mira [la guía](https://example.com/x) y <https://a.test>");
    const link = screen.getByText("la guía");
    expect(link.tagName).toBe("SPAN");
    expect(link.getAttribute("title")).toBe("https://example.com/x");
    expect(c.querySelector("a")).toBeNull();
    expect(c.textContent).toContain("<https://a.test>");
  });

  it("las imágenes se quedan en su texto alternativo", () => {
    const c = md("![captura](https://x.test/a.png)");
    expect(c.querySelector("img")).toBeNull();
    expect(c.textContent).toBe("captura");
  });

  it("el HTML se muestra literal y nunca se inyecta", () => {
    const c = md('<img src=x onerror="alert(1)">\n\n<details><summary>s</summary></details>\n\n<script>alert(1)</script>');
    expect(c.querySelector("img, details, script")).toBeNull();
    expect(c.textContent).toContain('<img src=x onerror="alert(1)">');
    expect(c.textContent).toContain("<script>alert(1)</script>");
  });

  it("separador horizontal", () => {
    expect(md("a\n\n---\n\nb").querySelector("hr")).toBeTruthy();
  });

  it("texto vacío o solo espacios no pinta nada", () => {
    expect(md("").textContent).toBe("");
    expect(md("  \n\n ").querySelectorAll("p")).toHaveLength(0);
  });

  it("saltos de línea de Windows", () => {
    const c = md("# T\r\n\r\nuno\r\ndos");
    expect(c.querySelector("h2")!.textContent).toBe("T");
    expect(c.querySelector("p")!.textContent).toBe("uno dos");
  });
});
