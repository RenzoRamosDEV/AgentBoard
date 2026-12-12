import { afterEach } from "vitest";

// Testing Library solo limpia sola con `globals: true`; aquí se hace a mano en los tests con DOM.
afterEach(async () => {
  if (typeof document === "undefined") return;
  const { cleanup } = await import("@testing-library/react");
  cleanup();
});
