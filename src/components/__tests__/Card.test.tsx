// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { Card } from "../Card";
import { setLang } from "../../lib/i18n";

setLang("es");

const empty = { title: "Sin datos", text: "No hay llamadas en este periodo." };

describe("Card", () => {
  it("título, subtítulo y contenido sin consulta", () => {
    render(
      <Card title="Gasto en el tiempo" subtitle="Por día">
        <p>contenido</p>
      </Card>,
    );
    expect(screen.getByRole("heading", { name: "Gasto en el tiempo" })).toBeTruthy();
    expect(screen.getByText("Por día")).toBeTruthy();
    expect(screen.getByText("contenido")).toBeTruthy();
  });

  it("cargando: esqueleto y nada del contenido", () => {
    const { container } = render(
      <Card title="T" snap={{ data: undefined, error: null }} retry={() => {}}>
        {(d: number[]) => <p>{d.length} filas</p>}
      </Card>,
    );
    expect(container.querySelector(".skeleton")).toBeTruthy();
    expect(container.querySelector("[aria-busy='true']")).toBeTruthy();
    expect(screen.queryByText(/filas/)).toBeNull();
  });

  it("error: mensaje, detalle y «Reintentar» que repite solo su consulta", () => {
    const retry = vi.fn();
    render(
      <Card title="T" snap={{ data: undefined, error: "sin columna cost_usd" }} retry={retry}>
        {() => <p>datos</p>}
      </Card>,
    );
    expect(screen.getByText("No se pudieron cargar estos datos")).toBeTruthy();
    expect(screen.getByText("sin columna cost_usd")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Reintentar" }));
    expect(retry).toHaveBeenCalledTimes(1);
    expect(screen.queryByText("datos")).toBeNull();
  });

  it("vacío: título, texto y acción opcional", () => {
    const go = vi.fn();
    render(
      <Card title="T" snap={{ data: [], error: null }} retry={() => {}} isEmpty={(d: number[]) => !d.length} empty={{ ...empty, action: { label: "Ver los últimos 7 días", onClick: go } }}>
        {() => <p>datos</p>}
      </Card>,
    );
    expect(screen.getByText("Sin datos")).toBeTruthy();
    expect(screen.getByText("No hay llamadas en este periodo.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Ver los últimos 7 días" }));
    expect(go).toHaveBeenCalled();
  });

  it("con datos pinta el contenido", () => {
    render(
      <Card title="T" snap={{ data: [1, 2], error: null }} retry={() => {}} isEmpty={(d: number[]) => !d.length} empty={empty}>
        {(d: number[]) => <p>{d.length} filas</p>}
      </Card>,
    );
    expect(screen.getByText("2 filas")).toBeTruthy();
    expect(screen.queryByText("Sin datos")).toBeNull();
  });
});
