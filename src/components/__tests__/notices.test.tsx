// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { FirstRun, PartialNotice, partialInfo } from "../notices";
import { setLang } from "../../lib/i18n";
import type { PriceRow } from "../../lib/api";

setLang("es");

const price = (model: string, source: PriceRow["source"], calls: number): PriceRow => ({ model, prices: null, source, calls, costUsd: 0, opencode: false });

describe("partialInfo", () => {
  it("suma las llamadas de los modelos sin precio del resumen", () => {
    expect(partialInfo(["gpt-6-luna"], [price("gpt-6-luna", "missing", 412), price("claude-sonnet-5", "litellm", 900)])).toEqual({ calls: 412, models: ["gpt-6-luna"] });
  });
  it("sin modelos sin precio no hay aviso", () => expect(partialInfo([], [price("a", "missing", 3)])).toBeNull());
  it("sin la lista de precios todavía, 0 llamadas", () => expect(partialInfo(["x"], undefined)).toEqual({ calls: 0, models: ["x"] }));
});

describe("PartialNotice", () => {
  it("texto con llamadas y modelos y enlace a Precios", () => {
    const go = vi.fn();
    render(<PartialNotice calls={412} models={["gpt-6-luna"]} onReview={go} />);
    expect(screen.getByRole("status").textContent).toContain("Cifras parciales: el total no incluye 412 llamadas de gpt-6-luna, que no tiene precio conocido.");
    fireEvent.click(screen.getByRole("button", { name: "Revisar precios" }));
    expect(go).toHaveBeenCalled();
  });
});

describe("FirstRun", () => {
  it("pantalla completa con progreso indeterminado", () => {
    render(<FirstRun />);
    expect(screen.getByText("Leyendo tus logs…")).toBeTruthy();
    expect(screen.getByText("Es la primera vez: tarda un poco. Los datos se quedan en este equipo.")).toBeTruthy();
    expect(screen.getByRole("progressbar").getAttribute("aria-valuenow")).toBeNull();
  });
});
