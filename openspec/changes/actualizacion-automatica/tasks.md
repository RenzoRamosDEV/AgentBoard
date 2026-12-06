# Tasks

## 1. Nombres de los assets y manifiesto (scripts/release-assets.mjs)

- [x] 1.1 Tests vitest (rojo) de `finalName`: cada tipo de instalador, sus `.sig`, assets ya renombrados, MCP y desconocidos; verificar que fallan
- [x] 1.2 Tests vitest (rojo) de `buildLatestJson` con golden file: release completa, falta una `.sig`, `.sig` vacía, `.sig` huérfana, assets del MCP, sin notas y sin ninguna plataforma (error); verificar que fallan
- [x] 1.3 Implementar `finalName` y `buildLatestJson` y verificar que los tests pasan
- [x] 1.4 CLI `rename <tag>` y `latest-json <tag>` sobre `gh`; `rename-release-assets.sh` delega en `rename`; verificar con `node --check` y `bash -n`

## 2. Pipeline de release

- [x] 2.1 `fix-appimage.sh` re-firma el AppImage con `npx tauri signer sign` y sube su `.sig`; verificar con `bash -n` y firmando un fichero de prueba con una clave desechable
- [x] 2.2 `release.yml`: env de firma en `tauri-action` y en el paso del AppImage, `includeUpdaterJson: false` y paso `latest.json` en `publish` tras el renombrado; verificar que el YAML parsea (actionlint si está disponible)

## 3. Configuración de Tauri

- [x] 3.1 `tauri.conf.json` (`createUpdaterArtifacts`, `plugins.updater`), dependencias Rust y registro de plugins en `lib.rs`, permisos en `capabilities/default.json`; verificar con `cargo build`, `cargo fmt --check` y `cargo clippy -D warnings`

## 4. Aviso de actualización en la app

- [x] 4.1 Instalar `@tauri-apps/plugin-updater` y `@tauri-apps/plugin-process` y verificar que `npm ls` las resuelve
- [x] 4.2 Tests vitest (rojo) de `createUpdater` con fakes: sin actualización, con actualización, error en `check`, error en la descarga, error al reiniciar, progreso, «Más tarde», `start` idempotente e `install` sin actualización; verificar que fallan
- [x] 4.3 Implementar `src/lib/updater.ts` y verificar que los tests pasan
- [x] 4.4 Tests (rojo) y componente `UpdateNotice` con textos en `i18n.ts` (es/en/pt/fr) y estilos con los tokens de `styles.css`; verificar que los tests pasan
- [x] 4.5 Montar el aviso en `App.tsx` con `useUpdater` (solo fuera de dev y dentro de Tauri); verificar con `npx tsc -b`

## 5. Verificación

- [x] 5.1 Mutation testing sobre el código nuevo (>95 % o mutantes justificados)
- [x] 5.2 `npm test`, `npx tsc -b`, `cargo fmt --check`, `cargo clippy -D warnings`, `cargo build --bins` y `openspec validate actualizacion-automatica --strict` en verde
