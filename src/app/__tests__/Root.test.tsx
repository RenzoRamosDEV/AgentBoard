// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import App from "../Root";
import { backend, resetAll } from "../../screens/__tests__/harness";

beforeEach(() => {
  resetAll();
  localStorage.setItem("language", "es");
});

describe("App", () => {
  it("monta la estructura con el Resumen como primera pantalla", async () => {
    backend();
    render(<App />);
    expect(await screen.findByRole("heading", { level: 1, name: "Resumen" })).toBeTruthy();
    expect(document.querySelector(".nav-on")).toBe(document.querySelector(".nav-item"));
  });
});
