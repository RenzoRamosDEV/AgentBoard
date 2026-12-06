# Proposal

## Why

Hoy cada versión nueva de AgentBoard obliga al usuario a ir a GitHub, descargar el instalador y reinstalar a mano, así que muchas instalaciones se quedan atrás. Cada push a main ya publica una release con instaladores para los tres sistemas; falta que la app instalada la detecte y se actualice sola, de forma segura (firmada) y sin romper nada si no hay red.

## What Changes

- La app comprueba al arrancar (solo en la ventana principal y no en desarrollo) si hay una versión más nueva publicada.
- Si la hay, muestra un aviso discreto «Versión X disponible» con «Actualizar» y «Más tarde». «Actualizar» descarga e instala la actualización mostrando el progreso y reinicia la app; «Más tarde» oculta el aviso.
- Los errores de red o de verificación de la firma se registran en consola y no se muestran: la app sigue funcionando.
- Las actualizaciones se verifican con una clave pública embebida en la configuración; solo se instalan paquetes firmados con la clave privada del proyecto.
- La release publica un `latest.json` con la versión, la fecha, las notas y, por plataforma e instalador, la URL final del paquete y su firma; cada instalación se actualiza con su mismo tipo de paquete (NSIS, MSI, AppImage, `.app` universal).
- El pipeline de release firma los artefactos de actualización, vuelve a firmar el AppImage tras arreglarlo, renombra también las firmas `.sig` y genera `latest.json` después del renombrado.

## Capabilities

### New Capabilities
- `actualizaciones`: detección, aviso, descarga verificada e instalación de versiones nuevas de la app, y el manifiesto `latest.json` que la release publica para ello.

### Modified Capabilities

## Impact

- Frontend: nuevo módulo del actualizador y su aviso; textos nuevos en `src/lib/i18n.ts`; dependencias `@tauri-apps/plugin-updater` y `@tauri-apps/plugin-process`.
- Rust: `tauri-plugin-updater` y `tauri-plugin-process` registrados en `src-tauri/src/lib.rs`; permisos nuevos en `src-tauri/capabilities/default.json`; `tauri.conf.json` con `createUpdaterArtifacts` y `plugins.updater`.
- CI: `.github/workflows/release.yml` (firma, re-firmado del AppImage, `latest.json`), `scripts/fix-appimage.sh`, `scripts/rename-release-assets.sh` y un script nuevo `scripts/latest-json.mjs`.
- Requiere el secret de GitHub `TAURI_SIGNING_PRIVATE_KEY` con la clave privada del updater.
