import { describe, expect, it, vi } from "vitest";
import type { GitOverview } from "../api";
import { lastGitKey, loadLastGit, saveLastGit } from "../lastGit";

function memoryStorage(): Storage {
  const data = new Map<string, string>();
  return {
    get length() {
      return data.size;
    },
    clear: () => data.clear(),
    getItem: (k) => data.get(k) ?? null,
    key: (i) => [...data.keys()][i] ?? null,
    removeItem: (k) => void data.delete(k),
    setItem: (k, v) => void data.set(k, v),
  };
}

const overview = (commits: number): GitOverview => ({
  gitAvailable: true,
  repos: 1,
  commits,
  commitsPerDay: 1,
  activeBranches: 0,
  mergedBranches: 0,
  abandonedBranches: 0,
  costPerCommitUsd: null,
  daily: [],
  skipped: [],
});

describe("lastGit", () => {
  it("la clave no depende de las fechas del periodo, sí del periodo, agentes y proyectos", () => {
    const a = lastGitKey({ kind: "30d" }, { from: 1 });
    expect(lastGitKey({ kind: "30d" }, { from: 2 })).toBe(a);
    expect(lastGitKey({ kind: "7d" }, { from: 1 })).not.toBe(a);
    expect(lastGitKey({ kind: "30d" }, { from: 1, agents: ["x"] })).not.toBe(a);
    expect(lastGitKey({ kind: "30d" }, { from: 1, projects: [3] })).not.toBe(a);
    expect(lastGitKey({ kind: "custom", from: 1, to: 2 }, {})).not.toBe(lastGitKey({ kind: "custom", from: 1, to: 3 }, {}));
  });

  it("guarda y recupera por clave", () => {
    const storage = memoryStorage();
    saveLastGit("a", overview(3), storage);
    expect(loadLastGit("a", storage)?.commits).toBe(3);
    expect(loadLastGit("b", storage)).toBeNull();
  });

  it("recuerda solo las últimas peticiones", () => {
    const storage = memoryStorage();
    for (let i = 0; i < 8; i++) saveLastGit(`k${i}`, overview(i), storage);
    expect(loadLastGit("k0", storage)).toBeNull();
    expect(loadLastGit("k1", storage)).toBeNull();
    expect(loadLastGit("k2", storage)?.commits).toBe(2);
    expect(loadLastGit("k7", storage)?.commits).toBe(7);
  });

  it("volver a guardar una clave la deja como la más reciente", () => {
    const storage = memoryStorage();
    for (let i = 0; i < 6; i++) saveLastGit(`k${i}`, overview(i), storage);
    saveLastGit("k0", overview(100), storage);
    saveLastGit("nuevo", overview(1), storage);
    expect(loadLastGit("k0", storage)?.commits).toBe(100);
    expect(loadLastGit("k1", storage)).toBeNull();
  });

  it("volver a guardar el mismo objeto con la misma clave no toca el almacenamiento", () => {
    const storage = memoryStorage();
    const writes = vi.spyOn(storage, "setItem");
    const reads = vi.spyOn(storage, "getItem");
    const data = overview(3);
    saveLastGit("a", data, storage);
    saveLastGit("a", data, storage);
    expect(writes).toHaveBeenCalledTimes(1);
    expect(reads).toHaveBeenCalledTimes(1);
    // Otra clave u otro objeto (aunque igual) sí se guardan.
    saveLastGit("b", data, storage);
    saveLastGit("b", overview(3), storage);
    expect(writes).toHaveBeenCalledTimes(3);
  });

  it("ignora un contenido dañado, de otra forma o sin almacenamiento", () => {
    const storage = memoryStorage();
    storage.setItem("agentboard.git.last", "{ no es json");
    expect(loadLastGit("a", storage)).toBeNull();
    storage.setItem("agentboard.git.last", "[1,2]");
    expect(loadLastGit("a", storage)).toBeNull();
    storage.setItem("agentboard.git.last", JSON.stringify({ a: { commits: 1 } }));
    expect(loadLastGit("a", storage)).toBeNull();
    storage.setItem("agentboard.git.last", JSON.stringify({ a: { commits: 1, daily: [], branches: [], commitsLatest: [] } }));
    expect(loadLastGit("a", storage)).toBeNull();
    expect(loadLastGit("a", null)).toBeNull();
    expect(() => saveLastGit("a", overview(1), null)).not.toThrow();
  });

  it("un resumen sin ramas ni últimos commits es válido", () => {
    const storage = memoryStorage();
    saveLastGit("a", overview(3), storage);
    expect(loadLastGit("a", storage)).toEqual(overview(3));
    expect(JSON.parse(storage.getItem("agentboard.git.last")!).a).not.toHaveProperty("branches");
  });

  it("si el almacenamiento falla al escribir no lanza", () => {
    const storage = memoryStorage();
    storage.setItem = () => {
      throw new Error("lleno");
    };
    expect(() => saveLastGit("a", overview(1), storage)).not.toThrow();
  });
});
