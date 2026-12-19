// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { Chip, Dialog, Kpi, Monogram, Segmented, Switch } from "../controls";
import { setLang } from "../../lib/i18n";

setLang("es");

describe("Kpi", () => {
  it("etiqueta, valor, subtítulo y variación desfavorable", () => {
    const { container } = render(<Kpi label="Gasto total" value="$118.00" sub="vs $100.00" delta={{ text: "▲ 18%", tone: "bad" }} highlight large />);
    expect(screen.getByText("Gasto total")).toBeTruthy();
    const value = screen.getByText("$118.00");
    expect(value.className).toContain("kpi-value-accent");
    expect(value.className).toContain("kpi-value-lg");
    expect(screen.getByText("▲ 18%").className).toContain("delta-bad");
    expect(container.querySelector(".kpi-sub")?.textContent).toContain("vs $100.00");
  });

  it("valor normal, variación favorable y sin variación", () => {
    render(<Kpi label="Acierto de caché" value="97.6%" delta={{ text: "▲ 1.2 pp", tone: "good" }} />);
    expect(screen.getByText("97.6%").className).not.toContain("kpi-value-accent");
    expect(screen.getByText("▲ 1.2 pp").className).toContain("delta-good");
    render(<Kpi label="Sesiones" value="12" delta={null} />);
    expect(screen.queryByText(/▲|▼/, { selector: ".delta-neutral" })).toBeNull();
  });

  it("cifra parcial: etiqueta «parcial» visible, explicación en el tooltip y para el lector de pantalla", () => {
    const { container } = render(<Kpi label="Gasto total" value="$5.00" partial="No incluye modelos sin precio" />);
    const badge = container.querySelector(".kpi-partial")!;
    expect(badge.getAttribute("title")).toBe("No incluye modelos sin precio");
    // Lo que anuncia el lector de pantalla: todo el texto de la etiqueta.
    expect(badge.textContent).toBe("parcial: No incluye modelos sin precio");
    // Lo que se ve: el texto fuera de lo oculto visualmente.
    const hidden = badge.querySelector(".sr-only")!;
    expect(hidden.textContent).toBe(": No incluye modelos sin precio");
    expect(badge.textContent!.replace(hidden.textContent!, "")).toBe("parcial");
  });

  it.each([
    ["sin la prop", undefined],
    ["con cadena vacía", ""],
  ])("cifra completa (%s): sin etiqueta «parcial»", (_caso, partial) => {
    const { container } = render(<Kpi label="Gasto total" value="$5.00" partial={partial} />);
    expect(container.querySelector(".kpi-partial")).toBeNull();
    expect(container.textContent).not.toContain("parcial");
  });
});

describe("Monogram", () => {
  it("letras y color del agente, nombre en su tooltip", () => {
    render(<Monogram agentId="codex" name="Codex CLI" />);
    const m = screen.getByText("CX");
    expect(m.getAttribute("title")).toBe("Codex CLI");
    expect(m.getAttribute("style")).toContain("var(--agent-codex)");
  });
});

describe("Chip", () => {
  it("tono como clase", () => expect(render(<Chip tone="success">Fusionada</Chip>).container.querySelector(".chip-success")?.textContent).toBe("Fusionada"));
});

describe("Segmented", () => {
  it("marca el seleccionado y avisa del cambio", () => {
    const onChange = vi.fn();
    render(
      <Segmented
        label="Apilar por"
        value="agent"
        onChange={onChange}
        options={[
          { value: "agent", label: "Agente" },
          { value: "model", label: "Modelo", title: "Por modelo" },
        ]}
      />,
    );
    expect(screen.getByRole("radiogroup", { name: "Apilar por" })).toBeTruthy();
    expect(screen.getByRole("radio", { name: "Agente" }).getAttribute("aria-checked")).toBe("true");
    const model = screen.getByRole("radio", { name: "Por modelo" });
    expect(model.getAttribute("title")).toBe("Por modelo");
    fireEvent.click(model);
    expect(onChange).toHaveBeenCalledWith("model");
  });
});

describe("Switch", () => {
  it("refleja el estado y lo invierte al pulsarlo", () => {
    const onChange = vi.fn();
    render(<Switch label="Solo memoria" checked={false} onChange={onChange} />);
    const s = screen.getByRole("switch", { name: "Solo memoria" });
    expect(s.getAttribute("aria-checked")).toBe("false");
    fireEvent.click(s);
    expect(onChange).toHaveBeenCalledWith(true);
  });
});

describe("Dialog", () => {
  const setup = (onClose = vi.fn()) => {
    render(
      <Dialog open title="Reconstruir la caché" onClose={onClose}>
        <p>Se volverán a leer 212 archivos.</p>
        <button type="button">Cancelar</button>
        <button type="button">Reconstruir</button>
      </Dialog>,
    );
    return onClose;
  };

  it("modal con título y el foco dentro", () => {
    setup();
    const d = screen.getByRole("dialog", { name: "Reconstruir la caché" });
    expect(d.getAttribute("aria-modal")).toBe("true");
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Cancelar" }));
  });

  it("Escape cierra", () => {
    const onClose = setup();
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    expect(onClose).toHaveBeenCalled();
  });

  it("el tabulador da la vuelta dentro del diálogo", () => {
    setup();
    const [cancel, rebuild] = [screen.getByRole("button", { name: "Cancelar" }), screen.getByRole("button", { name: "Reconstruir" })];
    rebuild.focus();
    fireEvent.keyDown(rebuild, { key: "Tab" });
    expect(document.activeElement).toBe(cancel);
    fireEvent.keyDown(cancel, { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(rebuild);
  });

  it("se pinta fuera de su contenedor, colgado de body, para quedar por encima de todo", () => {
    const onClose = vi.fn();
    const { container } = render(
      <div className="gh-panel" style={{ position: "sticky" }}>
        <Dialog open title="Año" onClose={onClose}>
          <button type="button">Cerrar</button>
        </Dialog>
      </div>,
    );
    const d = screen.getByRole("dialog", { name: "Año" });
    expect(container.contains(d)).toBe(false);
    expect(d.parentElement?.parentElement).toBe(document.body);
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Cerrar" }));
    fireEvent.keyDown(d, { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("pulsar en el fondo cierra; pulsar dentro no", () => {
    const onClose = setup();
    const d = screen.getByRole("dialog");
    fireEvent.mouseDown(d);
    expect(onClose).not.toHaveBeenCalled();
    fireEvent.mouseDown(d.parentElement!);
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("cerrado no pinta nada", () => {
    render(<Dialog open={false} title="x" onClose={() => {}}>hola</Dialog>);
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
