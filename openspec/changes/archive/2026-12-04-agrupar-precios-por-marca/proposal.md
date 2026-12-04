# Proposal

## Why

La tabla «Precios por modelo» mezcla en una sola lista modelos de todas las marcas, ordenados por número de llamadas y después alfabéticamente. Tras añadir los modelos nuevos de Claude y OpenAI hay más de 60 filas y cuesta encontrar uno o comparar versiones de una misma familia.

## What Changes

- La tabla de Precios agrupa los modelos en secciones plegables por marca, en este orden: **Claude**, **GPT** (todos los de OpenAI), **OpenCode** (los que no son Claude ni GPT y se han usado alguna vez desde el agente OpenCode) y **Otros** (el resto, incluido Gemini).
- Dentro de cada grupo, el orden pasa de «por número de llamadas» a **por familia y versión, de la más nueva a la más vieja**.
- La cabecera de cada grupo muestra cuántos modelos tiene, sus llamadas y su coste en el periodo; los grupos sin llamadas arrancan plegados.
- Los modelos sin precio (y los añadidos o importados que aún no existen) siguen arriba, fuera de los grupos.
- El listado de precios que da el backend indica además, para cada modelo, si se ha usado desde OpenCode.

## Capabilities

### New Capabilities

<!-- Ninguna. -->

### Modified Capabilities

- `precios-modelos`: cambia el orden del listado de precios y se añaden requisitos de agrupación por marca, orden dentro de cada marca y plegado de grupos.

## Impact

- Backend: `src-tauri/src/pricing.rs` (cada fila del listado gana un indicador de uso desde OpenCode) y los golden de consultas (`src-tauri/tests/golden/consultas_fixtures.txt` y `consultas_2m.txt`).
- Frontend: `src/lib/api.ts`, un módulo nuevo en `src/lib` para clasificar y ordenar modelos, `src/views/Pricing.tsx`, `src/styles.css`, `src/lib/i18n.ts` y los datos de ejemplo de `src/dev/mock.ts`.
- Sin cambios en precios, cálculo de costes, datos guardados ni servidor MCP; no hace falta reconstruir la caché.
