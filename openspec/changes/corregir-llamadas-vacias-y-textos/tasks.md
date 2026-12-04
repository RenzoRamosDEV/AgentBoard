# Tasks

## 1. Registros vacíos de Codex

- [x] 1.1 Test en `providers/codex.rs` con un `token_count` vacío y otro con consumo; verificar que falla.
- [x] 1.2 Descartar el vacío y añadir la migración 11; verificar que el test pasa.

## 2. Textos

- [x] 2.1 Tests en `src/lib/__tests__/i18n.test.ts` para los apartados traducidos y el texto de datos locales; verificar que fallan.
- [x] 2.2 Cambiar `Sidebar.tsx`, `Pricing.tsx` e `i18n.ts`; verificar que pasan.

## 3. Verificación

- [x] 3.1 `npm test`, `npm run build`, `cargo test --workspace`, `cargo clippy --workspace` y `cargo fmt --check`.

Nota: `cargo test` deja 6 tests de fixtures sintéticos sin ejecutar con éxito porque este equipo no tiene `python3`.
