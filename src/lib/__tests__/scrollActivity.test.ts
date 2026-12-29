// @vitest-environment jsdom
import { readFileSync } from "node:fs";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { SCROLLING_ATTR, trackScrollActivity } from "../scrollActivity";

const scroll = (target: EventTarget) => target.dispatchEvent(new Event("scroll"));
const scrolling = (el: Element) => el.hasAttribute(SCROLLING_ATTR);

describe("actividad de desplazamiento", () => {
  let dispose: () => void;
  let box: HTMLElement;
  let other: HTMLElement;

  beforeEach(() => {
    vi.useFakeTimers();
    document.body.innerHTML = `<div id="a"></div><div id="b"></div>`;
    box = document.getElementById("a")!;
    other = document.getElementById("b")!;
    dispose = trackScrollActivity(document, 800);
  });

  afterEach(() => {
    dispose();
    vi.useRealTimers();
    document.documentElement.removeAttribute(SCROLLING_ATTR);
  });

  it("marca el elemento que se desplaza (el evento no burbujea: se escucha en captura)", () => {
    expect(scrolling(box)).toBe(false);
    scroll(box);
    expect(box.getAttribute(SCROLLING_ATTR)).toBe("");
    expect(scrolling(document.documentElement)).toBe(false);
  });

  it("el desplazamiento de la ventana marca la raíz del documento", () => {
    scroll(document);
    expect(scrolling(document.documentElement)).toBe(true);
    expect(scrolling(box)).toBe(false);
  });

  it("la marca dura justo el tiempo de inactividad: sigue a 799 ms y se quita a 800 ms", () => {
    scroll(box);
    vi.advanceTimersByTime(799);
    expect(scrolling(box)).toBe(true);
    vi.advanceTimersByTime(1);
    expect(scrolling(box)).toBe(false);
  });

  it("volver a desplazar reinicia la espera desde el último desplazamiento", () => {
    scroll(box);
    vi.advanceTimersByTime(500);
    scroll(box);
    vi.advanceTimersByTime(799);
    expect(scrolling(box)).toBe(true);
    vi.advanceTimersByTime(1);
    expect(scrolling(box)).toBe(false);
  });

  it("cada elemento lleva su propia espera", () => {
    scroll(box);
    vi.advanceTimersByTime(500);
    scroll(other);
    vi.advanceTimersByTime(300);
    expect(scrolling(box)).toBe(false);
    expect(scrolling(other)).toBe(true);
    vi.advanceTimersByTime(500);
    expect(scrolling(other)).toBe(false);
  });

  it("la espera por defecto es de 800 ms", () => {
    dispose();
    dispose = trackScrollActivity(document);
    scroll(box);
    vi.advanceTimersByTime(799);
    expect(scrolling(box)).toBe(true);
    vi.advanceTimersByTime(1);
    expect(scrolling(box)).toBe(false);
  });

  it("una ráfaga de desplazamientos pone la marca una vez y deja un único temporizador", () => {
    const set = vi.spyOn(box, "setAttribute");
    for (let i = 0; i < 50; i++) {
      scroll(box);
      vi.advanceTimersByTime(10);
    }
    expect(set).toHaveBeenCalledTimes(1);
    expect(vi.getTimerCount()).toBe(1);
    // La espera cuenta desde el último desplazamiento (a los 490 ms).
    vi.advanceTimersByTime(800 - 10 - 1);
    expect(scrolling(box)).toBe(true);
    vi.advanceTimersByTime(1);
    expect(scrolling(box)).toBe(false);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("al desmontar deja de escuchar y no deja marcas pendientes", () => {
    scroll(box);
    dispose();
    expect(scrolling(box)).toBe(false);
    scroll(other);
    expect(scrolling(other)).toBe(false);
    expect(vi.getTimerCount()).toBe(0);
  });
});

describe("instalación", () => {
  it.each(["../../main.tsx", "../../tray/main.tsx"])("la entrada %s sigue el desplazamiento de su documento", (rel) => {
    const src = readFileSync(new URL(rel, import.meta.url), "utf8");
    expect(src).toMatch(/trackScrollActivity\(document\);/);
  });
});
