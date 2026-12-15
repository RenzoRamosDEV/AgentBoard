// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { ErrorBoundary, RootBoundary } from "../ErrorBoundary";
import { loadLanguage, setLang } from "../../lib/i18n";

let failing = true;
function Fragile() {
  if (failing) throw new Error("boom");
  return <p>contenido</p>;
}

let consoleError: ReturnType<typeof vi.spyOn>;
beforeEach(() => {
  setLang("es");
  failing = true;
  consoleError = vi.spyOn(console, "error").mockImplementation(() => undefined);
});
afterEach(() => vi.restoreAllMocks());

describe("ErrorBoundary", () => {
  it("sin error muestra el contenido", () => {
    failing = false;
    render(
      <ErrorBoundary fallback={() => <p>fallo</p>}>
        <Fragile />
      </ErrorBoundary>,
    );
    expect(screen.getByText("contenido")).toBeTruthy();
    expect(screen.queryByText("fallo")).toBeNull();
  });

  it("un error al pintar muestra la alternativa con el error y lo registra", () => {
    render(
      <ErrorBoundary fallback={(error) => <p>fallo: {error.message}</p>}>
        <Fragile />
      </ErrorBoundary>,
    );
    expect(screen.getByText("fallo: boom")).toBeTruthy();
    expect(consoleError.mock.calls.some((args: unknown[]) => args.some((a) => a instanceof Error && a.message === "boom"))).toBe(true);
  });

  it("reiniciar vuelve a pintar el contenido", () => {
    render(
      <ErrorBoundary
        fallback={(_, reset) => (
          <button type="button" onClick={reset}>
            otra vez
          </button>
        )}
      >
        <Fragile />
      </ErrorBoundary>,
    );
    failing = false;
    fireEvent.click(screen.getByRole("button", { name: "otra vez" }));
    expect(screen.getByText("contenido")).toBeTruthy();
  });

  it("si al reiniciar vuelve a fallar, sigue la alternativa", () => {
    render(
      <ErrorBoundary
        fallback={(_, reset) => (
          <button type="button" onClick={reset}>
            otra vez
          </button>
        )}
      >
        <Fragile />
      </ErrorBoundary>,
    );
    fireEvent.click(screen.getByRole("button", { name: "otra vez" }));
    expect(screen.getByRole("button", { name: "otra vez" })).toBeTruthy();
    expect(screen.queryByText("contenido")).toBeNull();
  });
});

describe("RootBoundary", () => {
  it("una ventana que falla muestra un aviso mínimo con «Recargar» en lugar de quedar vacía", () => {
    const reload = vi.fn();
    render(
      <RootBoundary onReload={reload}>
        <Fragile />
      </RootBoundary>,
    );
    expect(screen.getByRole("alert").textContent).toContain("Algo salió mal");
    fireEvent.click(screen.getByRole("button", { name: "Recargar" }));
    expect(reload).toHaveBeenCalledOnce();
  });

  it("en inglés", async () => {
    await loadLanguage("en");
    setLang("en");
    render(
      <RootBoundary onReload={() => undefined}>
        <Fragile />
      </RootBoundary>,
    );
    expect(screen.getByRole("alert").textContent).toContain("Something went wrong");
    expect(screen.getByRole("button", { name: "Reload" })).toBeTruthy();
  });
});
