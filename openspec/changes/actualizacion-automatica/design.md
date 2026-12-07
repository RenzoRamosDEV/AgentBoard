# Design

## Context

Ver proposal.md (Why). La release la construye `.github/workflows/release.yml`: `tauri-action` sube los instaladores a una release borrador; en Linux `scripts/fix-appimage.sh` reempaqueta el AppImage y lo vuelve a subir; el job `publish` renombra los instaladores a `AgentBoard-App_<V>_<os>_<arch>.<ext>` con `scripts/rename-release-assets.sh` y publica. La app tiene dos ventanas, `main` (la app, `App.tsx`) y `panel` (bandeja, `TrayPanel`). Los textos se traducen con `t()` de `src/lib/i18n.ts`, con el español como clave.

## Goals / Non-Goals

**Goals:**
- Actualizar en el sitio con `tauri-plugin-updater`, verificando la firma minisign del proyecto.
- Un `latest.json` cuyas URLs y firmas correspondan a los assets ya renombrados y retocados.
- La lógica que decide nombres y manifiesto, y la del aviso, testeables sin red ni Tauri.

**Non-Goals:**
- Comprobaciones periódicas mientras la app está abierta, canales (beta) o un ajuste para desactivar el aviso.
- Actualizar los paquetes `.deb`/`.rpm` (los gestiona el sistema) ni el MCP suelto.
- Firmar el código para Windows/macOS (Authenticode/notarización).

## Decisions

### 1. `latest.json` se genera en `publish`, después del renombrado
`tauri-action` va con `includeUpdaterJson: false`: su manifiesto apuntaría a los nombres originales y el renombrado lo rompería. El job `publish` lo genera con los nombres finales y lo sube como `latest.json`. El endpoint es `https://github.com/RenzoRamosDEV/AgentBoard/releases/latest/download/latest.json`, que solo resuelve a releases publicadas (no borradores), así que nunca se ofrece una release a medias.

### 2. Un único módulo Node para nombres y manifiesto: `scripts/release-assets.mjs`
Funciones puras `finalName(name, version)` (nombre final de un asset, o `null` si no se renombra) y `buildLatestJson({ version, tag, repo, pubDate, notes, assets })`, más un CLI fino con dos subcomandos (`rename <tag>` y `latest-json <tag>`) que habla con `gh`. `rename-release-assets.sh` queda como envoltorio de una línea para no tocar su llamada en el workflow. Alternativa descartada: mantener el `case` en bash y duplicar los nombres en `latest-json.mjs`; dos fuentes de verdad para los nombres son justo lo que rompió las URLs. Las `.sig` se renombran a `<nombre final del instalador>.sig` con la misma tabla.

`buildLatestJson` recibe los assets ya renombrados (`{ name, content? }`, con `content` solo en las `.sig`) y empareja cada instalador con su `.sig` por nombre exacto. Un instalador sin `.sig` (o con `.sig` vacía) se omite; si no queda ninguna plataforma, lanza un error y el job falla antes de publicar. Sin respaldo cruzado: si falta el NSIS, `windows-x86_64` no apunta al MSI, para no cambiar el tipo de instalación.

### 3. Re-firmar el AppImage en `fix-appimage.sh`
Tras reempaquetar, si hay `TAURI_SIGNING_PRIVATE_KEY`, se firma con `npx tauri signer sign` y, con tag, se sube `<nombre del asset>.sig` con `--clobber`, junto al AppImage. Sin clave (uso local) solo arregla el AppImage, como antes.

### 4. Lógica del aviso con inyección de dependencias: `src/lib/updater.ts`
`createUpdater({ check, relaunch, log })` devuelve un pequeño store (`subscribe`, `getState`, `start`, `install`, `dismiss`) con estados `idle | available | downloading`. `start` es idempotente (StrictMode monta dos veces). Errores de `check`, de la descarga o de `relaunch` van a `log` y el estado vuelve a `idle`. Un hook `useUpdater()` lo conecta con React (`useSyncExternalStore`) y con las funciones reales de `@tauri-apps/plugin-updater`/`plugin-process`; solo arranca si no es `import.meta.env.DEV` y hay `__TAURI_INTERNALS__`. Se monta en `App.tsx`, que solo pinta la ventana `main`. El aviso (`UpdateNotice`) es presentacional y se testea con `renderToStaticMarkup`, como `DataSettings`. Alternativa descartada: `@testing-library/react` para testear un hook; añade una dependencia para algo que el store puro cubre.

### 5. Configuración y permisos
`bundle.createUpdaterArtifacts: true`; `plugins.updater` con la clave pública, el endpoint y `windows.installMode: "passive"`. Rust registra `tauri_plugin_updater::Builder::new().build()` y `tauri_plugin_process::init()`; capabilities suma `updater:default` y `process:allow-restart`. El job de release pasa `TAURI_SIGNING_PRIVATE_KEY` (secret) y `TAURI_SIGNING_PRIVATE_KEY_PASSWORD: ""` a `tauri-action` y al paso del AppImage.

## Risks / Trade-offs

- [Falta el secret `TAURI_SIGNING_PRIVATE_KEY`] → `tauri build` falla con `createUpdaterArtifacts` y la release se queda en borrador; no se publica nada roto.
- [Las instalaciones anteriores a este cambio no tienen el plugin] → deben actualizarse a mano una vez; a partir de esa versión ya se actualizan solas.
- [Se pierde la clave privada] → las instalaciones existentes no aceptarían una clave nueva; habría que reinstalar a mano. Guardar copia de seguridad fuera del repo.
- [`/releases/latest/` apunta a la última release no prerelease] → coherente con `make_latest=true` del job `publish`.

## Migration Plan

1. Crear el secret `TAURI_SIGNING_PRIVATE_KEY` en GitHub con el contenido de la clave privada.
2. Fusionar a main: la primera release con updater la deben instalar los usuarios a mano.
3. Rollback: revertir el commit; las releases ya publicadas siguen siendo válidas.
