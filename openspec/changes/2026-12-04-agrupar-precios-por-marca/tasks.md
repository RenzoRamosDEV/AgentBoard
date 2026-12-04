# Tasks

## 1. Backend: uso desde OpenCode en el listado de precios

- [x] 1.1 Añadir en `src-tauri/src/pricing.rs` un test de `list_prices` con sesiones de OpenCode y de otro agente: `big-pickle` y un `gemini-2.5-pro` usado desde OpenCode fuera del filtro salen con `opencode` verdadero; un modelo usado solo por otro agente, falso. Verificar que `cargo test --manifest-path src-tauri/Cargo.toml --lib pricing::` falla porque el campo no existe.
- [x] 1.2 Añadir `opencode: bool` a `PriceRow` y calcularlo desde `daily_stats` y `sessions` sin aplicar el filtro. Verificar que `cargo test --manifest-path src-tauri/Cargo.toml --lib` pasa.
- [x] 1.3 Regrabar `src-tauri/tests/golden/consultas_fixtures.txt` con `UPDATE_GOLDEN=1` y verificar que, salvo ruido en el último decimal, las líneas de `list_prices` solo añaden el campo nuevo (además de los precios ya actualizados).
- [ ] 1.4 Regrabar `src-tauri/tests/golden/consultas_2m.txt` en un equipo con `python3` (o instalando Python aquí) y verificar que `cargo test --manifest-path src-tauri/Cargo.toml --test equivalencia_consultas` pasa entero.

## 2. Frontend: marca y orden de los modelos

- [x] 2.1 Escribir `src/lib/__tests__/modelBrand.test.ts` con los escenarios de «Agrupación por marca en Precios» y «Orden dentro de cada marca» (incluidos `claude-3-5-haiku`, la serie `o`, `codex-mini-latest` y un nombre sin versión). Verificar que falla porque el módulo no existe.
- [x] 2.2 Implementar `src/lib/modelBrand.ts` (marca de un modelo y comparador por marca) y verificar que `npx vitest run src/lib/__tests__/modelBrand.test.ts` pasa.
- [x] 2.3 Añadir `opencode: boolean` a `PriceRow` en `src/lib/api.ts` y a los datos de ejemplo de `src/dev/mock.ts` (con modelos en los cuatro grupos). Verificar que `npx tsc -b` no da errores.

## 3. Frontend: tabla de Precios agrupada

- [x] 3.1 Añadir en `src/views/__tests__/pricing.test.ts` tests de la función que reparte las filas: arriba las sin precio y las nuevas sin guardar; grupos en orden Claude, GPT, OpenCode y Otros, sin grupos vacíos, con número de modelos, llamadas y coste; abierto por defecto según llamadas y siempre abierto con borradores. Verificar que fallan.
- [x] 3.2 Implementar el reparto y la vista en `src/views/Pricing.tsx`: tabla superior, y por grupo una cabecera pulsable con `aria-expanded` y su tabla, manteniendo el enlace de modelos sin usar. Verificar que `npx vitest run src/views/__tests__/pricing.test.ts` pasa.
- [x] 3.3 Añadir a `src/lib/i18n.ts` (en, pt, fr) «Otros» y los textos de la cabecera de grupo en singular y plural. Verificar con `npx vitest run src/lib` y revisando que cada clave nueva está en los tres diccionarios.
- [x] 3.4 Dar estilo a la cabecera de grupo en `src/styles.css` con esquinas rectas y añadir su selector a la lista de elementos rectos de `src/components/__tests__/styles-grafito.test.ts`. Verificar que ese test pasa.

## 4. Verificación final

- [ ] 4.1 Ejecutar `npx vitest run`, `npm run build`, `cargo test --manifest-path src-tauri/Cargo.toml`, `cargo clippy --all-targets` y `cargo fmt --check`, y confirmar que pasan.
- [ ] 4.2 Revisar en la app (`npm run tauri dev`) el apartado Precios: orden de los grupos, plegar y desplegar, ver los modelos sin usar y que importar un JSON abre el grupo afectado.

## Workflow follow-up

- Archivar el cambio con `openspec archive 2026-12-04-agrupar-precios-por-marca` una vez revisado.
