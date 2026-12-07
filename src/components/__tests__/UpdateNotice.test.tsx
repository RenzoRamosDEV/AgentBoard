import { describe, expect, it, vi } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { createElement, isValidElement, type ReactElement, type ReactNode } from "react";
import { UpdateNotice } from "../UpdateNotice";
import { setLang } from "../../lib/i18n";
import type { UpdaterState } from "../../lib/updater";

const html = (state: UpdaterState) =>
  renderToStaticMarkup(createElement(UpdateNotice, { state, onUpdate: vi.fn(), onLater: vi.fn() }));

type Node = ReactNode | ReactElement<{ children?: ReactNode; onClick?: () => void }>;

/** Botones del árbol que devuelve el aviso, por su texto (se renderiza dentro de una sonda para poder usar hooks). */
function buttons(state: UpdaterState, onUpdate: () => void, onLater: () => void) {
  let tree: Node = null;
  const Probe = () => {
    tree = UpdateNotice({ state, onUpdate, onLater });
    return null;
  };
  renderToStaticMarkup(createElement(Probe));
  const found: Record<string, () => void> = {};
  const walk = (n: Node) => {
    if (Array.isArray(n)) n.forEach(walk);
    else if (isValidElement<{ children?: ReactNode; onClick?: () => void }>(n)) {
      if (n.type === "button" && n.props.onClick) found[String(n.props.children)] = n.props.onClick;
      walk(n.props.children);
    }
  };
  walk(tree);
  return found;
}

describe("aviso de actualización", () => {
  it("Actualizar llama a onUpdate y Más tarde a onLater", () => {
    setLang("es");
    const onUpdate = vi.fn();
    const onLater = vi.fn();
    const b = buttons({ status: "available", version: "2.1.0" }, onUpdate, onLater);
    b["Actualizar"]();
    expect(onUpdate).toHaveBeenCalledTimes(1);
    expect(onLater).not.toHaveBeenCalled();
    b["Más tarde"]();
    expect(onLater).toHaveBeenCalledTimes(1);
  });

  it("sin actualización no pinta nada", () => {
    expect(html({ status: "idle" })).toBe("");
  });

  it("anuncia la versión con Actualizar y Más tarde", () => {
    setLang("es");
    const out = html({ status: "available", version: "2.1.0" });
    expect(out).toContain('role="status"');
    expect(out).toContain("Versión 2.1.0 disponible");
    expect(out).toMatch(/<button[^>]*class="button primary"[^>]*>Actualizar<\/button>/);
    expect(out).toMatch(/<button[^>]*>Más tarde<\/button>/);
  });

  it("al descargar muestra el progreso y quita los botones", () => {
    setLang("es");
    const out = html({ status: "downloading", version: "2.1.0", progress: 40 });
    expect(out).toContain("Descargando… 40 %");
    expect(out).not.toContain("<button");
  });

  it("con progreso desconocido no muestra porcentaje", () => {
    setLang("es");
    const out = html({ status: "downloading", version: "2.1.0", progress: null });
    expect(out).toContain("Descargando…");
    expect(out).not.toContain("%");
  });

  it.each([
    ["en", "Version 2.1.0 available", "Update", "Later", "Downloading… 40 %"],
    ["pt", "Versão 2.1.0 disponível", "Atualizar", "Mais tarde", "Baixando… 40 %"],
    ["fr", "Version 2.1.0 disponible", "Mettre à jour", "Plus tard", "Téléchargement… 40 %"],
  ] as const)("traducido (%s)", (lang, title, update, later, downloading) => {
    setLang(lang);
    const out = html({ status: "available", version: "2.1.0" });
    expect(out).toContain(title);
    expect(out).toContain(`>${update}</button>`);
    expect(out).toContain(`>${later}</button>`);
    expect(html({ status: "downloading", version: "2.1.0", progress: 40 })).toContain(downloading);
    setLang("es");
  });
});
