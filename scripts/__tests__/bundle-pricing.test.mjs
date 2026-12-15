import { describe, expect, it, vi } from "vitest";
import {
  buildMeta,
  filterLitellm,
  isMitLicense,
  MAX_EMBEDDED_BYTES,
  mergeSources,
  modelsDevIfMit,
  serializeEmbedded,
  toLitellmEntry,
} from "../bundle-pricing.mjs";

const PRICE = { input_cost_per_token: 1e-6, output_cost_per_token: 2e-6 };
const MIT = `MIT License

Copyright (c) 2025 SST

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction...`;
const APACHE = `Apache License
Version 2.0, January 2004
http://www.apache.org/licenses/`;

describe("filterLitellm", () => {
  it("conserva solo los modos chat, responses y completion", () => {
    const out = filterLitellm({
      a: { ...PRICE, mode: "chat" },
      b: { ...PRICE, mode: "responses" },
      c: { ...PRICE, mode: "completion" },
      d: { ...PRICE, mode: "embedding" },
      e: { ...PRICE },
      sample_spec: { ...PRICE, mode: "chat" },
    });
    expect(Object.keys(out).sort()).toEqual(["a", "b", "c"]);
  });

  it("conserva solo los campos de precio y sus tramos", () => {
    const out = filterLitellm({
      m: {
        ...PRICE,
        cache_read_input_token_cost: 1e-7,
        cache_creation_input_token_cost: 3e-6,
        input_cost_per_token_above_200k_tokens: 2e-6,
        input_cost_per_token_priority: 9e-6,
        max_tokens: 8192,
        mode: "chat",
        litellm_provider: "openai",
      },
    });
    expect(out.m).toEqual({
      ...PRICE,
      cache_read_input_token_cost: 1e-7,
      cache_creation_input_token_cost: 3e-6,
      input_cost_per_token_above_200k_tokens: 2e-6,
    });
  });

  it("descarta las entradas sin precio de entrada ni de salida", () => {
    expect(filterLitellm({ m: { mode: "chat", cache_read_input_token_cost: 1e-7 } })).toEqual({});
  });
});

describe("toLitellmEntry", () => {
  it("convierte USD por millón de models.dev a USD por token", () => {
    expect(toLitellmEntry({ input: 3, output: 15, cache_read: 0.3, cache_write: 3.75 })).toEqual({
      input_cost_per_token: 3e-6,
      output_cost_per_token: 15e-6,
      cache_read_input_token_cost: 0.3e-6,
      cache_creation_input_token_cost: 3.75e-6,
    });
  });

  it("omite la caché ausente", () => {
    expect(toLitellmEntry({ input: 1, output: 2 })).toEqual({
      input_cost_per_token: 1e-6,
      output_cost_per_token: 2e-6,
    });
  });

  it("sin entrada ni salida válidas no hay entrada", () => {
    expect(toLitellmEntry({ input: -1, output: "x" })).toBeNull();
    expect(toLitellmEntry(undefined)).toBeNull();
  });
});

describe("mergeSources", () => {
  const modelsDev = {
    anthropic: { models: { "claude-nuevo": { cost: { input: 3, output: 15 } } } },
    openrouter: { models: { "otro-modelo": { cost: { input: 1, output: 1 } } } },
    openai: { models: { "gpt-5.4": { cost: { input: 9, output: 9 } } } },
  };

  it("modelo en LiteLLM y en las manuales: el relleno no lo contiene", () => {
    const { snapshot, fallback } = mergeSources({
      litellm: { "openai/gpt-5.4": { ...PRICE, mode: "chat" } },
      manual: { "gpt-5.4": { input_cost_per_token: 5e-6, output_cost_per_token: 5e-6 } },
      modelsDev: null,
    });
    expect(snapshot["openai/gpt-5.4"]).toEqual(PRICE);
    expect(fallback).toEqual({});
  });

  it("una manual con la clave sin prefijo en LiteLLM no va al relleno", () => {
    const { fallback } = mergeSources({
      litellm: { "gpt-5.4": { ...PRICE, mode: "chat" } },
      manual: { "gpt-5.4": PRICE },
      modelsDev: null,
    });
    expect(fallback).toEqual({});
  });

  it("una manual que LiteLLM solo trae de revendedores va al relleno", () => {
    const { fallback } = mergeSources({
      litellm: {
        "vertex_ai/claude-3-5-haiku": { ...PRICE, mode: "chat" },
        "kyma/gemini-3-flash": { ...PRICE, mode: "chat" },
      },
      manual: { "claude-3-5-haiku": PRICE, "gemini-3-flash": PRICE },
      modelsDev: null,
    });
    expect(Object.keys(fallback).sort()).toEqual(["claude-3-5-haiku", "gemini-3-flash"]);
    expect(fallback["claude-3-5-haiku"].agentboard_source).toBe("manual");
  });

  it("models.dev no entra si LiteLLM trae el modelo de un revendedor", () => {
    const { fallback } = mergeSources({
      litellm: { "vertex_ai/claude-nuevo": { ...PRICE, mode: "chat" } },
      manual: {},
      modelsDev,
    });
    expect(fallback["claude-nuevo"]).toBeUndefined();
    expect(fallback["gpt-5.4"].agentboard_source).toBe("modelsdev");
  });

  it("las manuales que LiteLLM no trae van al relleno marcadas como manual", () => {
    const { fallback } = mergeSources({
      litellm: {},
      manual: { "claude-mythos-5": PRICE },
      modelsDev: null,
    });
    expect(fallback["claude-mythos-5"]).toEqual({ ...PRICE, agentboard_source: "manual" });
  });

  it("models.dev aporta solo modelos de fabricantes que no están en otras fuentes", () => {
    const { fallback } = mergeSources({
      litellm: { "openai/gpt-5.4": { ...PRICE, mode: "chat" } },
      manual: {},
      modelsDev,
    });
    expect(fallback).toEqual({
      "claude-nuevo": {
        input_cost_per_token: 3e-6,
        output_cost_per_token: 15e-6,
        agentboard_source: "modelsdev",
      },
    });
  });

  it("la entrada manual gana a models.dev", () => {
    const { fallback } = mergeSources({ litellm: {}, manual: { "claude-nuevo": PRICE }, modelsDev });
    expect(fallback["claude-nuevo"].agentboard_source).toBe("manual");
  });
});

describe("licencia de models.dev", () => {
  it("reconoce MIT y rechaza Apache", () => {
    expect(isMitLicense(MIT)).toBe(true);
    expect(isMitLicense(APACHE)).toBe(false);
    expect(isMitLicense("")).toBe(false);
  });

  it("sin MIT omite models.dev y avisa por consola", () => {
    const warn = vi.fn();
    expect(modelsDevIfMit({ anthropic: {} }, APACHE, warn)).toBeNull();
    expect(warn).toHaveBeenCalledOnce();
    expect(modelsDevIfMit({ anthropic: {} }, MIT, warn)).toEqual({ anthropic: {} });
    expect(warn).toHaveBeenCalledOnce();
  });
});

describe("buildMeta", () => {
  it("incluye fecha, SHA-256 del JSON de LiteLLM y número de modelos", () => {
    const meta = buildMeta({
      generatedAt: new Date(Date.UTC(2026, 11, 12, 10, 0, 0)),
      litellmText: "abc",
      snapshot: { a: PRICE, b: PRICE },
      fallback: { c: PRICE },
    });
    expect(meta).toEqual({
      generatedAt: "2026-12-12T10:00:00.000Z",
      litellmSha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
      models: 3,
    });
  });
});

describe("serializeEmbedded", () => {
  it("serializa sin indentación", () => {
    const { snapshotJson, fallbackJson } = serializeEmbedded({ a: PRICE }, {});
    expect(snapshotJson).toBe(JSON.stringify({ a: PRICE }));
    expect(fallbackJson).toBe("{}");
  });

  it("falla si snapshot y relleno superan 2 MiB", () => {
    expect(MAX_EMBEDDED_BYTES).toBe(2 * 1024 * 1024);
    const big = { k: { note: "x".repeat(MAX_EMBEDDED_BYTES) } };
    expect(() => serializeEmbedded(big, {})).toThrow(/2 MiB/);
  });
});
