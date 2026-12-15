// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { fireEvent, screen } from "@testing-library/react";
import { Shell } from "../Shell";
import { backend, renderScreen, resetAll } from "../../__tests__/harness";
import { br, snapshotWith } from "../../__tests__/snapshot";

beforeEach(() => resetAll());

describe("Comandos de shell", () => {
  it("comandos con $, coste asociado, búsqueda sin coincidencias y nota", async () => {
    backend({ get_dashboard_snapshot: snapshotWith({ commands: [br("git", 400, 4, 2.5), br("cargo", 100, 30, 1)] }) });
    renderScreen(Shell);
    const git = (await screen.findByRole("rowheader", { name: "$ git" })).closest("tr")!;
    expect(git.textContent).toContain("$2.50");
    expect(git.textContent).toContain("1.0%");
    const cargo = (await screen.findByRole("rowheader", { name: "$ cargo" })).closest("tr")!;
    const fill = (tr: Element) => tr.querySelector<HTMLElement>(".meter > span")!.style.width;
    expect([fill(git), fill(cargo)]).toEqual(["100%", "25%"]);
    fireEvent.change(screen.getByRole("searchbox", { name: "Buscar comando" }), { target: { value: "carg" } });
    expect(fill(screen.getByRole("rowheader", { name: "$ cargo" }).closest("tr")!)).toBe("100%");
    expect(screen.getByText(/repartido entre los comandos de ese turno/)).toBeTruthy();
    fireEvent.change(screen.getByRole("searchbox", { name: "Buscar comando" }), { target: { value: "kubectl" } });
    expect(screen.getByText("Ningún comando coincide con «kubectl».")).toBeTruthy();
  });
});
