// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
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
