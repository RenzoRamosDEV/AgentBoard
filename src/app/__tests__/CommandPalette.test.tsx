// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import { useState } from "react";
import { fireEvent, render, renderHook, screen, within } from "@testing-library/react";
import { CommandPalette, paletteItems, usePaletteHotkey, type PaletteAction } from "../CommandPalette";
import { setLang } from "../../lib/i18n";
import type { SessionRow } from "../../lib/api";

setLang("es");

const projects = [{ key: "C:/src/agentboard", name: "agentboard", costUsd: 12.5 }];
const session = (id: string, project: string | null): SessionRow =>
  ({ id, agentId: "claude-code", agentName: "Claude Code", projectId: null, project, branch: null, startedAt: new Date(2026, 11, 10, 9).getTime(), endedAt: 0, model: null, costUsd: 1, calls: 1, cacheHit: 0, inputTokens: 0, outputTokens: 0, hasPrice: true, turns: 1 }) as SessionRow;

describe("paletteItems", () => {
  const items = paletteItems(projects, [session("abcdef123456", "agentboard"), ...Array.from({ length: 12 }, (_, i) => session(`s${i}`, null))]);

  it("pantallas, periodos, proyectos con coste y como mucho 10 sesiones", () => {
    expect(items.filter((i) => i.group === "Pantallas").map((i) => i.label)).toContain("Gasto diario");
    expect(items.filter((i) => i.group === "Periodos").map((i) => i.action)).toContainEqual({ kind: "period", period: { kind: "7d" } });
    expect(items.find((i) => i.group === "Proyectos")).toMatchObject({ label: "agentboard", hint: "$12.50", action: { kind: "project", key: "C:/src/agentboard", name: "agentboard" } });
    const sessions = items.filter((i) => i.group === "Sesiones");
    expect(sessions).toHaveLength(10);
    expect(sessions[0]).toMatchObject({ label: "agentboard · abcdef12", action: { kind: "session", id: "abcdef123456" } });
  });
});

describe("CommandPalette", () => {
  const items = paletteItems(projects, [session("abcdef123456", "agentboard")]);

  it("agrupa, filtra sin acentos y abre con Intro", () => {
    const onPick = vi.fn<(a: PaletteAction) => void>();
    const onClose = vi.fn();
    render(<CommandPalette items={items} onPick={onPick} onClose={onClose} />);
    const input = screen.getByRole("combobox", { name: "Buscar" });
    expect(document.activeElement).toBe(input);
    expect(screen.getByRole("group", { name: "Pantallas" })).toBeTruthy();
    fireEvent.change(input, { target: { value: "GASTO diario" } });
    const options = screen.getAllByRole("option");
    expect(options[0].textContent).toContain("Gasto diario");
    expect(options[0].getAttribute("aria-selected")).toBe("true");
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPick).toHaveBeenCalledWith({ kind: "screen", id: "daily" });
    expect(onClose).toHaveBeenCalled();
  });

  it("flechas mueven la selección", () => {
    const onPick = vi.fn();
    render(<CommandPalette items={items} onPick={onPick} onClose={vi.fn()} />);
    const input = screen.getByRole("combobox");
    fireEvent.change(input, { target: { value: "dias" } });
    fireEvent.keyDown(input, { key: "ArrowDown" });
    const selected = screen.getAllByRole("option").find((o) => o.getAttribute("aria-selected") === "true")!;
    expect(input.getAttribute("aria-activedescendant")).toBe(selected.id);
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onPick).toHaveBeenCalledWith({ kind: "period", period: { kind: "30d" } });
  });

  it("clic en un resultado", () => {
    const onPick = vi.fn();
    render(<CommandPalette items={items} onPick={onPick} onClose={vi.fn()} />);
    fireEvent.click(within(screen.getByRole("group", { name: "Proyectos" })).getByRole("option"));
    expect(onPick).toHaveBeenCalledWith({ kind: "project", key: "C:/src/agentboard", name: "agentboard" });
  });

  it("sin resultados y Escape cierra", () => {
    const onClose = vi.fn();
    render(<CommandPalette items={items} onPick={vi.fn()} onClose={onClose} />);
    const input = screen.getByRole("combobox");
    fireEvent.change(input, { target: { value: "zzz" } });
    expect(screen.getByText("Sin resultados. Prueba con el nombre de un proyecto o «7 días».")).toBeTruthy();
    fireEvent.keyDown(input, { key: "Escape" });
    expect(onClose).toHaveBeenCalled();
  });
});

describe("CommandPalette: foco", () => {
  const items = paletteItems(projects, [session("abcdef123456", "agentboard")]);

  /** La paleta dentro de una app mínima: botón que la abre y contenido cuya cabecera cambia al navegar. */
  function Host() {
    const [open, setOpen] = useState(false);
    const [current, setCurrent] = useState("overview");
    return (
      <>
        <button type="button" onClick={() => setOpen(true)}>
          Abrir paleta
        </button>
        <main>
          <h1 key={current}>{current}</h1>
        </main>
        {open && <CommandPalette items={items} onPick={(a) => a.kind === "screen" && setCurrent(a.id)} onClose={() => setOpen(false)} />}
      </>
    );
  }

  const open = () => {
    render(<Host />);
    const trigger = screen.getByRole("button", { name: "Abrir paleta" });
    trigger.focus();
    fireEvent.click(trigger);
    return { trigger, input: screen.getByRole("combobox") };
  };

  it("el tabulador no sale del diálogo", () => {
    const { input } = open();
    expect(document.activeElement).toBe(input);
    expect(fireEvent.keyDown(input, { key: "Tab" })).toBe(false);
    expect(document.activeElement).toBe(input);
    expect(fireEvent.keyDown(input, { key: "Tab", shiftKey: true })).toBe(false);
    expect(document.activeElement).toBe(input);
  });

  it("al cerrar con Escape el foco vuelve a quien lo tenía", () => {
    const { trigger, input } = open();
    fireEvent.keyDown(input, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(trigger);
  });

  it("al cambiar de periodo el foco vuelve a quien lo tenía", () => {
    const { trigger, input } = open();
    fireEvent.change(input, { target: { value: "7 dias" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(document.activeElement).toBe(trigger);
  });

  it("al ir a otra pantalla el foco pasa a su encabezado", () => {
    const { input } = open();
    fireEvent.change(input, { target: { value: "gasto diario" } });
    fireEvent.keyDown(input, { key: "Enter" });
    const heading = screen.getByRole("heading", { name: "daily" });
    expect(document.activeElement).toBe(heading);
    expect(heading.getAttribute("tabindex")).toBe("-1");
  });
});

describe("usePaletteHotkey", () => {
  it("Ctrl+K y ⌘K alternan; otras teclas no", () => {
    const toggle = vi.fn();
    renderHook(() => usePaletteHotkey(toggle));
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    fireEvent.keyDown(window, { key: "K", metaKey: true });
    fireEvent.keyDown(window, { key: "k" });
    fireEvent.keyDown(window, { key: "j", ctrlKey: true });
    expect(toggle).toHaveBeenCalledTimes(2);
  });
});
