// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { act, render } from "@testing-library/react";
import { createDataStatus, useDataStatus, type DataStatusStore } from "../dataStatus";

describe("estado de los datos", () => {
  it("empieza vacío y guarda los campos dados", () => {
    const s = createDataStatus();
    expect(s.get()).toEqual({ lastUpdate: null, watchedFiles: null });
    s.set({ watchedFiles: 3 });
    s.set({ lastUpdate: 10 });
    expect(s.get()).toEqual({ lastUpdate: 10, watchedFiles: 3 });
  });

  it("avisa solo si cambia algún campo", () => {
    const s = createDataStatus();
    let n = 0;
    const off = s.subscribe(() => n++);
    s.set({ watchedFiles: 3 });
    s.set({ watchedFiles: 3 });
    s.set({});
    expect(n).toBe(1);
    off();
    s.set({ watchedFiles: 4 });
    expect(n).toBe(1);
  });

  it("el hook solo repinta al cambiar su campo", () => {
    const s = createDataStatus();
    let renders = 0;
    function Files({ store }: { store: DataStatusStore }) {
      renders++;
      return <span>{useDataStatus(store, "watchedFiles") ?? "-"}</span>;
    }
    const { container } = render(<Files store={s} />);
    expect(container.textContent).toBe("-");
    act(() => s.set({ lastUpdate: 1 }));
    act(() => s.set({ lastUpdate: 2 }));
    expect(renders).toBe(1);
    act(() => s.set({ watchedFiles: 7 }));
    expect(container.textContent).toBe("7");
    expect(renders).toBe(2);
  });
});
