# Tasks

## 1. Esqueleto del binario y protocolo MCP

- [x] 1.1 Añadir el binario `agentboard-mcp` (`src/bin/agentboard-mcp.rs`, autodescubierto por Cargo); verificar con `cargo build --bin agentboard-mcp`
- [x] 1.2 Bucle stdio JSON-RPC 2.0 (`initialize`, `tools/list`, `tools/call`, método desconocido → error); test unitario del enrutado

## 2. Datos

- [x] 2.1 Escanear los logs a SQLite en memoria al arrancar reutilizando `providers::all` + `ingest::scan_all`
- [x] 2.2 Parsear el filtro común (periodo/agentes/proyectos) a `queries::Filter`; test del parseo del periodo

## 3. Herramientas

- [x] 3.1 `get_summary`, `get_cost_by_agent`, `get_cost_by_model`, `get_cost_by_project`, `get_cost_by_branch` con `inputSchema` y filtro
- [x] 3.2 `get_daily`, `get_activity`, `get_tools`, `get_shell_commands`, `get_skills`, `get_mcp_servers`, `get_agent_types`
- [x] 3.3 `list_agents`, `list_projects`, `get_data_info`
- [x] 3.4 Errores de herramienta controlados (argumentos/consulta) con `isError`; test de periodo inválido y herramienta desconocida
- [x] 3.5 Filtro `no_project` (solo sesiones sin proyecto) en el filtro común, con tipado estricto; test con base en memoria
- [x] 3.6 `get_hourly`: la misma serie temporal que `get_daily` con cubo por hora local; test de agrupación
- [x] 3.7 `get_prices`: precios por modelo con su origen y su uso del periodo (los del catálogo vigente, como la vista Precios); test de origen y orden

## 4. Cierre

- [x] 4.1 `cargo fmt`, `clippy -D warnings` y `cargo test --bin agentboard-mcp` en verde
- [x] 4.2 Documentar el registro del servidor en Claude Code / Codex / Gemini (README)
