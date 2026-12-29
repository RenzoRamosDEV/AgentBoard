import { afterEach, describe, expect, it, vi } from "vitest";
import { memoLast } from "../memoLast";
import { loadLanguage, setLang } from "../i18n";

afterEach(() => setLang("es"));

describe("memoLast", () => {
  it("con los mismos argumentos devuelve el mismo resultado sin volver a calcular", () => {
    const fn = vi.fn((n: number, o: object) => [n, o]);
    const m = memoLast(fn);
    const o = {};
    const a = m(1, o);
    expect(m(1, o)).toBe(a);
    expect(fn).toHaveBeenCalledTimes(1);
  });

  it("vuelve a calcular si cambia algún argumento (por referencia)", () => {
    const fn = vi.fn((o: object) => [o]);
    const m = memoLast(fn);
    const a = m({});
    expect(m({})).not.toBe(a);
    expect(fn).toHaveBeenCalledTimes(2);
  });

  it("vuelve a calcular al cambiar el idioma", async () => {
    setLang("es");
    const m = memoLast(() => ({}));
    const a = m();
    await loadLanguage("en");
    setLang("en");
    expect(m()).not.toBe(a);
  });
});
