# Servidor MCP

Además de la interfaz, AgentBoard incluye `agentboard-mcp`: un servidor que expone los mismos
datos de uso a cualquier agente de IA a través del **Model Context Protocol (MCP)**. Así un
agente puede preguntar, durante una conversación, cosas como «¿cuánto se lleva gastado este mes?»
o «¿qué modelo sale más caro?».

## Cómo funciona

`agentboard-mcp` es un binario aparte que reutiliza la misma lógica que la app (providers,
ingesta y consultas). Responde a `initialize` y `tools/list` por **stdio** (JSON-RPC 2.0) de
inmediato. La primera consulta de datos carga los logs del disco en SQLite **en memoria** y
espera a que termine el escaneo. El servidor funciona con la aplicación cerrada y mantiene su
propia copia del historial en memoria.

Es un servidor MCP estándar, así que **cualquier cliente compatible con MCP** puede usarlo
(Claude Code, Codex, Gemini, Cursor, OpenCode…), registrándolo en cada uno con su propio método.

## Dónde está

Viene incluido en los instaladores de la app: `/usr/bin/agentboard-mcp` (Linux `.deb`/`.rpm`),
`C:\Program Files\AgentBoard\agentboard-mcp.exe` (Windows con `.msi`),
`%LOCALAPPDATA%\AgentBoard\agentboard-mcp.exe` (Windows con `-setup.exe`) y
`/Applications/AgentBoard.app/Contents/MacOS/agentboard-mcp` (macOS). Cada release publica además
el binario suelto como `AgentBoard-MCP_<versión>_<sistema>`.

## Registro

```bash
# Compilar el binario (antes hace falta dist/: npm ci && npm run build)
cd src-tauri && cargo build --release -p agentboard-mcp

# Claude Code
claude mcp add agentboard -- /ruta/a/agentboard-mcp

# Codex CLI (~/.codex/config.toml)
[mcp_servers.agentboard]
command = "/ruta/a/agentboard-mcp"

# Gemini CLI (~/.gemini/settings.json)
{ "mcpServers": { "agentboard": { "command": "/ruta/a/agentboard-mcp" } } }
```

Para probar la conexión, arranca el binario con `--isolated`. En este modo el historial está
vacío y los precios proceden del catálogo integrado.

## Herramientas

Casi todas aceptan un filtro opcional: `period` (`today`, `7d`, `30d`, `60d`, `90d`, `all`),
`agents` (ids), `projects` (ids) y `no_project` (solo sesiones sin proyecto).

| Herramienta | Devuelve |
| --- | --- |
| `get_summary` | Coste, llamadas, sesiones, cache hit, ahorro por caché, burn rate y modelos sin precio. |
| `get_cost_by_agent` / `_model` / `_project` / `_branch` | Desglose de coste y uso. |
| `get_activity` | Reparto por tipo de actividad. |
| `get_tools` / `get_shell_commands` | Uso y errores por herramienta o comando. |
| `get_skills` / `get_mcp_servers` / `get_agent_types` | Skills y subagentes, servidores MCP y tipos de subagente. |
| `get_daily` / `get_hourly` | Serie por día o por hora local (coste, llamadas, sesiones, tokens). |
| `get_prices` | `{catalog, updatedAt, prices}`: el catálogo vigente (`cache` o `snapshot`, nunca descarga) con su fecha en epoch ms y, por cada modelo usado en el periodo (primero los que no tienen precio), sus cinco precios, su origen (`litellm`, `snapshot`, `manual`, `modelsdev`, `local`, `reported` o `missing`), llamadas y coste. |
| `list_agents` / `list_projects` | Detectados en la máquina, con su coste. |
| `get_data_info` | Rango de fechas, totales del historial y `lastScanCompletedAt` (fecha del último escaneo completado en milisegundos desde el epoch). |
| `refresh` | Relee los cambios del historial de forma incremental, sin argumentos. Devuelve `refreshed` y `lastScanCompletedAt`. Si han pasado menos de 30 segundos desde el último intento, devuelve `refreshed: false` cuando ya hay una copia cargada. Si el escaneo falla, devuelve un error y conserva la copia anterior. |
| `get_projects` | Proyectos del periodo (agrupados por repo), del más caro al más barato: agentes, ramas, modelo principal, sesiones, tiempo activo, turnos, compactaciones y coste. |
| `get_project_detail` | Detalle de un proyecto por `key` (de `get_projects`): serie diaria, actividades, modelos, ramas, sesiones y latencia p50/p95 por herramienta. |
| `get_sessions` | Sesiones del periodo (más recientes primero) con agente, proyecto, rama, modelo principal, coste, turnos, compactaciones y errores. Acepta `limit` (1–500, por defecto 50). |
| `get_git_overview` | Coste en IA por rama y por commit de los repos git locales (leídos con `git` en solo lectura): `gitAvailable`, repos leídos, commits y media diaria, ramas por estado, coste por commit y por rama fusionada, serie diaria, tabla de ramas, 50 últimos commits con su coste y repos omitidos. Solo cuenta los commits cuyo email de autor está en los `githubEmails` de `settings.json` (la cuenta de GitHub conectada en AgentBoard); sin cuenta conectada responde «Conecta tu cuenta de GitHub en AgentBoard para ver el resumen de Git» sin lanzar git. El servidor nunca lee el token ni el almacén de credenciales. |
| `get_insights` | Avisos del periodo (compactaciones, modelo caro en tareas sencillas, herramientas que fallan, picos de gasto, caída del cache hit), del más grave al menos, con su texto. |
| `get_session_detail` | Detalle de una sesión por `id`: coste acumulado, compactaciones, turnos con su actividad, modelos y latencia p50/p95 por herramienta. |

Si una herramienta recibe argumentos inválidos, el servidor devuelve un error legible sin cerrar
la conexión.
