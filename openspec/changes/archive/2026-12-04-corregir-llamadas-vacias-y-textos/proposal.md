# Proposal

## Why

Tres fallos visibles en la app:

- En By Model y Precios aparece un modelo sin nombre, con llamadas a $0. Son líneas `token_count` de Codex con todo el desglose de consumo a cero, en sesiones internas que no indican modelo.
- El pie del panel lateral dice «Local · en memoria» y Precios que «el resto sigue en memoria», pero por defecto los datos se guardan en la caché en disco.
- El apartado «Precios» del panel lateral no se traduce al inglés, portugués ni francés.

## What Changes

- Un `token_count` sin ningún token de entrada, salida, caché ni razonamiento deja de contar como llamada.
- La versión de la caché sube, para que las cachés existentes se reconstruyan sin esas llamadas.
- El pie del panel lateral y la cabecera de Precios dejan de afirmar que los datos viven solo en memoria.
- «Precios» se traduce en los tres diccionarios.

## Capabilities

### New Capabilities

### Modified Capabilities

- `ingesta-codex`: se añade el requisito sobre los `token_count` sin consumo.
- `interfaz`: se añaden requisitos sobre el aviso de datos locales y la traducción de los apartados.

## Impact

- `src-tauri/src/providers/codex.rs`, `src-tauri/src/db.rs` y una migración nueva.
- `src/components/Sidebar.tsx`, `src/views/Pricing.tsx`, `src/lib/i18n.ts`.
- Al actualizar, la caché se reconstruye leyendo los logs.
