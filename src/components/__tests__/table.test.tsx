// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { DataTable, type Column } from "../table";
import { setLang } from "../../lib/i18n";

setLang("es");

interface Row {
  name: string;
  cost: number;
}
const rows = (n: number): Row[] => Array.from({ length: n }, (_, i) => ({ name: `p${String(i).padStart(3, "0")}`, cost: (i * 37) % 101 }));
const columns: Column<Row>[] = [
  { key: "name", label: "Proyecto", render: (r) => r.name, sortValue: (r) => r.name },
  { key: "cost", label: "Coste", align: "right", render: (r) => `USD ${r.cost}`, sortValue: (r) => r.cost },
];
const bodyNames = () => [...document.querySelectorAll("tbody tr")].map((tr) => tr.querySelector("th,td")?.textContent);

describe("DataTable", () => {
  it("ordena por la columna por defecto y al pulsar la cabecera alterna el sentido", () => {
    render(
      <DataTable
        rows={[
          { name: "a", cost: 2 },
          { name: "b", cost: 9 },
          { name: "c", cost: 5 },
        ]}
        columns={columns}
        rowKey={(r) => r.name}
        defaultSort={{ key: "cost", desc: true }}
      />,
    );
    expect(bodyNames()).toEqual(["b", "c", "a"]);
    const header = screen.getByRole("columnheader", { name: /Coste/ });
    expect(header.getAttribute("aria-sort")).toBe("descending");
    fireEvent.click(within(header).getByRole("button"));
    expect(bodyNames()).toEqual(["a", "c", "b"]);
    expect(header.getAttribute("aria-sort")).toBe("ascending");
    fireEvent.click(within(screen.getByRole("columnheader", { name: /Proyecto/ })).getByRole("button"));
    expect(bodyNames()).toEqual(["c", "b", "a"]);
  });

  it("pagina de 25 en 25 con «{a}–{b} de {n}»", () => {
    render(<DataTable rows={rows(60)} columns={columns} rowKey={(r) => r.name} />);
    expect(bodyNames()).toHaveLength(25);
    expect(screen.getByText("1–25 de 60")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Página anterior" }).hasAttribute("disabled")).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Página siguiente" }));
    fireEvent.click(screen.getByRole("button", { name: "Página siguiente" }));
    expect(screen.getByText("51–60 de 60")).toBeTruthy();
    expect(bodyNames()).toHaveLength(10);
    expect(screen.getByRole("button", { name: "Página siguiente" }).hasAttribute("disabled")).toBe(true);
  });

  it("con 25 filas o menos no hay paginación", () => {
    render(<DataTable rows={rows(25)} columns={columns} rowKey={(r) => r.name} />);
    expect(screen.queryByText(/de 25/)).toBeNull();
  });

  it("sin paginar, más de 200 filas se virtualizan", () => {
    render(<DataTable rows={rows(500)} columns={columns} rowKey={(r) => r.name} paginate={false} />);
    expect(bodyNames().filter((x) => x?.startsWith("p")).length).toBeLessThan(500);
    expect(document.querySelector("[data-virtual='true']")).toBeTruthy();
  });

  it("al desplazarse pinta las filas del nuevo tramo", () => {
    const { container } = render(<DataTable rows={rows(500)} columns={columns} rowKey={(r) => r.name} paginate={false} defaultSort={{ key: "name", desc: false }} />);
    const scroller = container.querySelector(".table-scroll") as HTMLElement;
    expect(bodyNames()).toContain("p000");
    scroller.scrollTop = 300 * 37;
    fireEvent.scroll(scroller);
    expect(bodyNames()).toContain("p300");
    expect(bodyNames()).not.toContain("p000");
  });

  it("un desplazamiento dentro del mismo tramo de filas no vuelve a pintar la tabla", () => {
    let renders = 0;
    const counted: Column<Row>[] = [{ ...columns[0], render: (r) => (renders++, r.name) }, columns[1]];
    const { container } = render(<DataTable rows={rows(500)} columns={counted} rowKey={(r) => r.name} paginate={false} />);
    const scroller = container.querySelector(".table-scroll") as HTMLElement;
    const before = renders;
    // Menos de una fila (37 px): el rango visible no cambia.
    scroller.scrollTop = 10;
    fireEvent.scroll(scroller);
    scroller.scrollTop = 20;
    fireEvent.scroll(scroller);
    expect(renders).toBe(before);
  });

  it("no vuelve a ordenar si las columnas y las filas son las mismas", () => {
    const sortValue = vi.fn((r: Row) => r.cost);
    const cols: Column<Row>[] = [columns[0], { ...columns[1], sortValue }];
    const data = rows(30);
    const { rerender } = render(<DataTable rows={data} columns={cols} rowKey={(r) => r.name} defaultSort={{ key: "cost", desc: true }} />);
    const calls = sortValue.mock.calls.length;
    rerender(<DataTable rows={data} columns={cols} rowKey={(r) => r.name} defaultSort={{ key: "cost", desc: true }} />);
    expect(sortValue.mock.calls.length).toBe(calls);
  });

  it("contenedor con scroll horizontal y ancho mínimo", () => {
    const { container } = render(<DataTable rows={rows(2)} columns={columns} rowKey={(r) => r.name} minWidth={1100} />);
    expect(container.querySelector(".table-scroll")).toBeTruthy();
    expect((container.querySelector("table") as HTMLElement).style.minWidth).toBe("1100px");
  });

  it("fila de totales", () => {
    render(<DataTable rows={rows(2)} columns={columns} rowKey={(r) => r.name} totals={{ name: "Total", cost: "USD 37" }} />);
    const foot = document.querySelector("tfoot") as HTMLElement;
    expect(within(foot).getByText("Total")).toBeTruthy();
    expect(within(foot).getByText("USD 37")).toBeTruthy();
  });

  it("filas desplegables", () => {
    render(<DataTable rows={rows(2)} columns={columns} rowKey={(r) => r.name} expand={(r) => <span>detalle de {r.name}</span>} />);
    expect(screen.queryByText("detalle de p000")).toBeNull();
    const toggle = screen.getAllByRole("button", { name: "Desplegar" })[0];
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    fireEvent.click(toggle);
    expect(screen.getByText("detalle de p000")).toBeTruthy();
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
  });

  it("clic en una fila", () => {
    const onRow = vi.fn();
    render(<DataTable rows={rows(2)} columns={columns} rowKey={(r) => r.name} onRowClick={onRow} />);
    fireEvent.click(screen.getByText("p001"));
    expect(onRow).toHaveBeenCalledWith({ name: "p001", cost: 37 });
  });

  it("paginación y orden en servidor", () => {
    const onPage = vi.fn();
    const onSort = vi.fn();
    render(<DataTable rows={rows(25)} columns={columns} rowKey={(r) => r.name} server={{ offset: 25, total: 80, onPage, sort: { key: "cost", desc: true }, onSort }} />);
    expect(screen.getByText("26–50 de 80")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Página siguiente" }));
    expect(onPage).toHaveBeenCalledWith(50);
    fireEvent.click(within(screen.getByRole("columnheader", { name: /Proyecto/ })).getByRole("button"));
    expect(onSort).toHaveBeenCalledWith({ key: "name", desc: true });
    expect(bodyNames()[0]).toBe("p000");
  });
  it("sin anchos ni diseño fijo no añade colgroup ni la clase table-fixed", () => {
    render(<DataTable rows={rows(1)} columns={columns} rowKey={(r) => r.name} />);
    const table = document.querySelector("table")!;
    expect(table.querySelector("colgroup")).toBeNull();
    expect(table.classList.contains("table-fixed")).toBe(false);
  });

  it("con anchos por columna y fixedLayout pinta un col por columna y fija el diseño", () => {
    const sized: Column<Row>[] = [
      { ...columns[0], width: "70%" },
      { ...columns[1], width: "30%" },
    ];
    render(<DataTable rows={rows(1)} columns={sized} rowKey={(r) => r.name} fixedLayout expand={() => null} />);
    const table = document.querySelector("table")!;
    expect(table.classList.contains("table-fixed")).toBe(true);
    const cols = [...table.querySelectorAll("colgroup > col")] as HTMLElement[];
    expect(cols.map((c) => c.style.width)).toEqual(["", "70%", "30%"]);
    expect(cols[0].className).toBe("col-expand");
  });
});
