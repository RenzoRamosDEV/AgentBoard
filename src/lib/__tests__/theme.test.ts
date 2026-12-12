import { describe, expect, it } from "vitest";
import { ACCENT_KEY, applyAccent, initialAccent } from "../theme";

/** Raíz y almacenamiento falsos, en memoria. */
const fakeRoot = () => {
  const props = new Map<string, string>();
  return { props, style: { setProperty: (k: string, v: string) => void props.set(k, v) } };
};
const fakeStorage = (init: Record<string, string> = {}) => {
  const m = new Map(Object.entries(init));
  return { m, getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
};

describe("applyAccent", () => {
  it("escribe el acento ajustado y su tinta, y guarda el elegido", () => {
    const root = fakeRoot();
    const storage = fakeStorage();
    const set = applyAccent("#3b4bd8", root, storage);
    expect(root.props.get("--accent")).toBe(set.accent);
    expect(set.accent).not.toBe("#3b4bd8");
    expect(root.props.get("--accent-ink")).toBe("#0f0f10");
    expect(storage.m.get(ACCENT_KEY)).toBe("#3b4bd8");
  });

  it("sin almacenamiento solo pinta", () => {
    const root = fakeRoot();
    applyAccent("#57c785", root, null);
    expect(root.props.get("--accent")).toBe("#57c785");
  });

  it("un almacenamiento que falla no impide pintar", () => {
    const root = fakeRoot();
    const broken = { getItem: () => null, setItem: () => { throw new Error("lleno"); } };
    applyAccent("#57c785", root, broken);
    expect(root.props.get("--accent")).toBe("#57c785");
  });
});

describe("initialAccent", () => {
  it("el último acento guardado en el equipo", () => expect(initialAccent(fakeStorage({ [ACCENT_KEY]: "#57c785" }))).toBe("#57c785"));
  it("sin valor o con uno inválido, el de por defecto", () => {
    expect(initialAccent(fakeStorage())).toBe("#f2a33a");
    expect(initialAccent(fakeStorage({ [ACCENT_KEY]: "verde" }))).toBe("#f2a33a");
    expect(initialAccent(null)).toBe("#f2a33a");
  });
});
