# Proposal

## Why

La pantalla «Git» ya consume el comando `get_git_overview`, pero hoy responde siempre con un resumen vacío. Falta el backend real que lea los repos git locales de los proyectos conocidos y relacione commits y ramas con el coste en IA de las sesiones, para responder «¿cuánto me cuesta cada rama y cada commit?».

## What Changes

- Sustituir el cuerpo del stub `get_git_overview` por la implementación real, sin cambiar el nombre del comando, sus argumentos (`filter`, `tz`) ni la forma de `GitOverview` (Rust y TS).
- Nuevo puerto `GitCli` (ejecución de `git`) con un adaptador real sobre `std::process::Command` (solo subcomandos de lectura, sin shell, timeout de 10 s, sin consola en Windows) y un fake para tests. Sin crates de git ni dependencias nuevas.
- Función de dominio `overview(conn, git, filter, tz, now)` pura respecto a reloj y CLI, que calcula: repos leídos, rama por defecto, commits del usuario en el periodo, atribución commit → rama, estado de ramas (activa/fusionada/abandonada), KPIs, serie diaria, tabla de ramas, 50 últimos commits con su coste y repos omitidos.
- Estados explícitos: git no instalado (`gitAvailable = false`), sin repos, repos que vencen el timeout o fallan (a `skipped`).
- El servidor MCP expone el mismo resumen como herramienta `get_git_overview` (una entrada en la lista de herramientas y una rama en el despacho, reutilizando el filtro existente).
- Documentación: README y wiki indican que la sección Git ejecuta `git` en modo solo lectura sobre las carpetas de los proyectos, y la herramienta MCP nueva.

Fuera de alcance: cambios de UI, i18n o del contrato; ramas remotas o borradas, worktrees adicionales, submódulos; escritura en repos, `git fetch` o red; caché en disco de resultados de git; crates `git2`/`gix`.

## Capabilities

### New Capabilities
- Ninguna. La capacidad `coste-git` la introduce el cambio del nuevo frontend (implementado, pendiente de archivar); este cambio la amplía.

### Modified Capabilities
- `coste-git`: se retira el requisito del resumen vacío provisional y se añaden los requisitos del cálculo real (descubrimiento de repos, rama por defecto, commits, atribución, estado de ramas, costes, KPIs, serie diaria, últimos commits, estados de error, seguridad, rendimiento y exposición por MCP).

## Impact

- Código: `src-tauri/src/git.rs` (dominio, puerto y adaptador), `src-tauri/src/commands.rs` (el comando pasa a usar un lector de la base y `ProcessGit`), `src-tauri/mcp/src/main.rs` (herramienta nueva).
- Sin cambios en `generate_handler!`, en `src/lib/api.ts`, en la UI, en i18n ni en `src-tauri/Cargo.toml`.
- Sistema: la app lanza el binario `git` del `PATH` en modo lectura sobre las carpetas `repo_root` de los proyectos.
- Dependencia de orden: debe archivarse después del cambio del nuevo frontend, que crea la capacidad `coste-git`.
