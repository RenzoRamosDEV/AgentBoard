import { describe, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import { afterFirstPaint } from "../ready";

describe("aviso de primera pintura", () => {
  it("avisa tras dos fotogramas: el primero se pinta y el segundo ya está en pantalla", () => {
    const frames: (() => void)[] = [];
    const raf = (cb: () => void) => void frames.push(cb);
    const done = vi.fn();
    afterFirstPaint(raf, done);
    expect(done).not.toHaveBeenCalled();
    frames.shift()!();
    expect(done).not.toHaveBeenCalled();
    frames.shift()!();
    expect(done).toHaveBeenCalledTimes(1);
    expect(frames).toHaveLength(0);
  });

  it("la ventana principal avisa al backend con main_ready dentro de Tauri", () => {
    const main = readFileSync(new URL("../../main.tsx", import.meta.url), "utf8");
    expect(main).toMatch(/afterFirstPaint\(requestAnimationFrame, \(\) => void invoke\("main_ready"\)/);
    expect(main).toMatch(/"__TAURI_INTERNALS__" in window/);
  });
});
