// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { DETAILS, LOADERS, SCREENS } from "../screens";
import { NAV_GROUPS } from "../../lib/nav";

describe("registro de pantallas", () => {
  it("una entrada por cada pantalla de la navegación y los dos detalles", () => {
    expect(Object.keys(SCREENS).sort()).toEqual(NAV_GROUPS.flatMap((g) => g.items.map((i) => i.id)).sort());
    expect(Object.keys(DETAILS).sort()).toEqual(["project", "pull", "session"]);
  });

  it("el Resumen se carga de entrada y el resto bajo demanda", () => {
    const lazy = (c: unknown) => (c as { $$typeof?: symbol }).$$typeof === Symbol.for("react.lazy");
    expect(lazy(SCREENS.overview)).toBe(false);
    for (const [id, c] of Object.entries(SCREENS)) if (id !== "overview") expect(lazy(c), id).toBe(true);
  });

  it.each(Object.keys(LOADERS))("%s se carga como componente", async (id) => {
    const mod = await LOADERS[id as keyof typeof LOADERS]();
    expect(typeof mod.default).toBe("function");
  });
});
