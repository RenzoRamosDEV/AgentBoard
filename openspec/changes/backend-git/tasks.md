# Tasks

Reglas para todo el cambio (no son tareas):
- TDD estricto en cada grupo: **rojo** (test que falla por la razón esperada) → **verde** (mínimo código) → **refactor** (SRP, nombres claros, regla del boy scout). Ningún código de producción sin un test fallando antes.
- Diseño de tests: particiones de equivalencia, valores límite, error guessing; golden solo para salidas textuales estables. Dobles: fakes primero (`FakeGit` por `(repo, args)` con registro de invocaciones, reloj fijo `now`, SQLite en memoria con las migraciones existentes), después stubs/mocks, después spies. Sin repos git reales en los tests del dominio. Tests ligeros; una suite que se cuelga se corta.
- Mutation testing solo sobre el diff de cada grupo (`cargo mutants --in-diff`): > 95 % o justificar supervivientes; abortar si supera 3 minutos.
- Antes de cada commit: `cargo fmt` dentro de `src-tauri/` (el CI de Linux falla con cualquier diff de rustfmt); deben pasar `cargo test --workspace` y `cargo clippy --all-targets --workspace` sin avisos (desde `src-tauri/`), `npx vitest run`, `npx tsc -b` y `npm run build`.
- Commits pequeños en Conventional Commits en español (`feat(git): …`, `test(git): …`, `refactor(git): …`, `docs: …`), asunto < 72 caracteres, sin punto final. Sin push ni PR.
- No se commitean carpetas ignoradas por git ni `.claude/`, `.serena/`, `.mcp.json`, `apm.*` o `.gitignore`. `src-tauri/Cargo.toml`, `generate_handler!`, `src/lib/api.ts`, la UI, i18n y `src/dev/mock.ts` no cambian.

## 1. Puerto `GitCli` y fake

- [ ] 1.1 Rojo: en `git.rs` tests de `FakeGit` — respuesta configurada por `(repo, args)`, invocación no configurada → `Failed("no configurado")`, registro ordenado de invocaciones; verificar que fallan por no compilar con `cargo test git::`
- [ ] 1.2 Verde: `GitError::{NotInstalled, Timeout, Failed(String)}`, `trait GitCli: Send + Sync { fn run(&self, repo: &Path, args: &[&str]) -> Result<String, GitError>; }` y `FakeGit` (`#[cfg(test)]`); verificar `cargo test git::` en verde
- [ ] 1.3 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(git): puerto de la CLI de git con fake de pruebas`

## 2. Adaptador `ProcessGit`

- [ ] 2.1 Rojo: tests de funciones puras — `trim_stderr` recorta a 200 caracteres (199/200/201 y multibyte sin cortar un carácter) y quita espacios; `is_read_only(args)` acepta `rev-parse`, `symbolic-ref`, `for-each-ref`, `log`, `merge-base`, `name-rev`, `config` y rechaza `fetch`, `push`, `checkout`, lista vacía
- [ ] 2.2 Rojo: tests de `ProcessGit` con programa inyectable — binario inexistente → `NotInstalled`; subcomando fuera de la lista blanca → `Failed` sin lanzar proceso
- [ ] 2.3 Verde: `ProcessGit { program, timeout }` (por defecto `"git"`, 10 s) con `-C <repo>` primero, `GIT_TERMINAL_PROMPT=0`, `LC_ALL=C`, `GIT_OPTIONAL_LOCKS=0`, `stdin(null)`, `CREATE_NO_WINDOW` en Windows, hilos lectores de stdout/stderr y espera con `try_wait` hasta el plazo (`kill` + `wait` → `Timeout`); salida ≠ 0 → `Failed(trim_stderr)`; verificar tests 2.1–2.2 en verde
- [ ] 2.4 Rojo→verde: timeout con plazo corto inyectado sobre un proceso de larga duración determinista del sistema (si no hay uno portable en el CI, documentar el mutante superviviente del bucle de espera); verificar `cargo test git::process` en < 2 s
- [ ] 2.5 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(git): adaptador de git de solo lectura con timeout`

## 3. Descubrimiento de repos y estados de error

- [ ] 3.1 Rojo: tests de `overview` con `FakeGit` + base en memoria + `now` fijo — git no instalado (primera invocación `NotInstalled` → `gitAvailable = false`, listas vacías, una sola invocación); sin proyectos → resumen vacío con `gitAvailable = true`; proyecto cuyo `repo_root` no existe como directorio → ignorado sin invocar git; dos proyectos con sesiones y solo uno repo git → `repos = 1`, `skipped` vacío; dos proyectos con el mismo `repo_root` → un solo repo; filtro de agentes/proyectos/periodo sin sesiones del proyecto → repo no considerado
- [ ] 3.2 Rojo: `Timeout` en `log` del repo `ml-pipeline` → `skipped = [{ project: "ml-pipeline", reason: "timeout" }]` y el otro repo completo; `Failed("fatal: …")` en cualquier paso → `reason` = stderr recortado
- [ ] 3.3 Verde: `overview(conn, git, filter, tz, now) -> anyhow::Result<GitOverview>` con la consulta de repos candidatos (`Filter::sql("c.ts")`), validación `Path::is_dir`, `rev-parse --is-inside-work-tree` y la acumulación de `skipped`; verificar tests 3.1–3.2 en verde
- [ ] 3.4 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(git): descubrimiento de repos y repos omitidos`

## 4. Rama por defecto, ramas locales y commits del periodo

- [ ] 4.1 Rojo: tests de parseo — `for-each-ref` con separador `\x1f` (nombre, hash, fecha unix) y líneas vacías; `log` con `%H\x1f%h\x1f%ct\x1f%P\x1f%ae\x1f%s` (sin padres, varios padres, asunto con `\x1f` no esperado → se descarta la línea)
- [ ] 4.2 Rojo: rama por defecto — `origin/HEAD` → `origin/main` existente como local → `main`; `origin/HEAD` apuntando a rama no local → cae a `main`/`master`; sin `origin` ni `main` pero `master` → `master`; solo rama actual `dev` → `dev`; HEAD separado y sin candidatos → sin rama por defecto (ninguna `merged`)
- [ ] 4.3 Rojo: commits — args de `log` con `--since=@{from_s}`/`--until=@{to_s}` en segundos y sin ellos si el filtro no tiene `from`/`to`; filtro por `user.email` sin distinguir mayúsculas (`Yo@X.com` cuenta, `otro@x.com` no); `config user.email` sin definir (`Failed("")`) → todos los autores; deduplicación por hash; `shortHash` = 7 caracteres; `ts` = `%ct` × 1000
- [ ] 4.4 Verde: implementar parseo, rama por defecto (sin invocaciones extra para `main`/`master`) y lectura de commits; verificar tests 4.1–4.3 en verde
- [ ] 4.5 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(git): rama por defecto y commits del periodo`

## 5. Atribución a ramas y estado de ramas

- [ ] 5.1 Rojo: `name-rev --name-only --refs=refs/heads/*` — `feat/a~1` y `feat/a^2` → `feat/a`, `feat/a` → `feat/a`, `undefined` → `null`; lotes de 199/200/201 hashes → 1/1/2 invocaciones
- [ ] 5.2 Rojo: estados con `now = 12 dic 2026 12:00` — `fix/auth` en la salida de `for-each-ref --merged main` → `merged`; `spike/streaming` con punta 11 nov 12:00 → `active` (30 días exactos); `spike/old` con punta 11 nov 11:59 → `abandoned`; sin rama por defecto no se invoca `--merged` y ninguna es `merged`
- [ ] 5.3 Verde: atribución por lotes y estado con `for-each-ref --merged <D> --format=%(refname:short) refs/heads` (una invocación por repo); verificar tests 5.1–5.2 en verde
- [ ] 5.4 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(git): atribución de commits y estado de ramas`

## 6. Coste, tabla de ramas, KPIs y serie diaria

- [ ] 6.1 Rojo: tabla de ramas — `costUsd` del periodo; filtro `agents = ["codex"]` con sesiones Claude Code ($2) y Codex ($3) → `costUsd = 3` y `commits` iguales; `sessions` cuenta solo `is_subagent = 0` con llamadas en el periodo (coste incluye subagentes); `firstTs`/`lastTs` entre llamadas y commits; rama de sesión inexistente como local excluida; rama por defecto excluida; orden `costUsd` desc, `lastTs` desc, `branch` asc (empates construidos a propósito)
- [ ] 6.2 Rojo: KPIs — `commits` total multi-repo; `commitsPerDay` con 15 commits en 7 días → 2.1, periodo sin `from` desde el día más antiguo, mínimo 1 día; recuentos por estado; `costPerCommitUsd` incluye llamadas sin rama y es `null` con 0 commits; `costPerMergedBranchUsd` media de llamadas sin límite de periodo con `ts` ≤ punta, `null` sin filas `merged`
- [ ] 6.3 Rojo: `daily` — 7 días con actividad en 2 → 7 puntos ascendentes con ceros; días locales con `tz` distinta de UTC (commit a las 23:30 locales cae en su día local); día con cambio de hora; «Todo» empieza en el primer día con commit o llamada; 0 commits → todos los días con `commits = 0`
- [ ] 6.4 Verde: consulta de llamadas `(repo_root, git_branch, session_id, is_subagent, ts, cost_usd)` con `Filter::sql("c.ts")` sobre `call_costs` y una segunda sin periodo para ramas fusionadas; agregados en memoria con `tz::parse`/`tz::day_start`; verificar tests 6.1–6.3 en verde
- [ ] 6.5 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(git): coste por rama, KPIs y serie diaria`

## 7. Últimos commits con coste

- [ ] 7.1 Rojo: ejemplo `atlas-api` (`main`, `user.email = yo@x.com`, llamadas en `feat/a` 10:05 $0.40, 10:30 $0.60, 11:10 $1.00) → `c1` (padre 09:00, ts 10:20) = 0.40, `c2` (padre `c1`, ts 11:30) = 1.60, `c3` (padre 08:00, ts 09:30, `undefined`) = `null`; commit sin padre → ventana `(−∞, ts]`; ventana sin llamadas → `null`; llamadas que suman 0 → `0`; límite del intervalo (llamada en `ts` del padre excluida, en `ts` del commit incluida)
- [ ] 7.2 Rojo: padres fuera del listado se leen con `log --no-walk=unsorted --format=%H%x1f%ct` en lotes ≤ 200; máximo 50 filas, orden `ts` desc y hash asc en empate
- [ ] 7.3 Verde: ventana por búsqueda binaria sobre llamadas ordenadas por rama; verificar tests 7.1–7.2 en verde
- [ ] 7.4 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(git): últimos commits con su coste en IA`

## 8. Rendimiento y seguridad

- [ ] 8.1 Rojo→verde: test normal de `cargo test` con 10 repos × 500 commits (5 000) contra `FakeGit` y base en memoria: `overview` < 500 ms y invocaciones por repo ≤ 8 + ⌈commits/200⌉ × 2 (contadas con el registro del fake)
- [ ] 8.2 Rojo→verde: todas las invocaciones registradas por el fake en los tests anteriores pasan `is_read_only`; los `tracing` del módulo con datos de git (hashes, asuntos, emails, rutas) están en nivel `debug` o inferior (revisión + test de que no hay `info!`/`warn!` con esos datos si es verificable; si no, checklist en la revisión)
- [ ] 8.3 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `test(git): rendimiento y límite de invocaciones`

## 9. Comando Tauri

- [ ] 9.1 Rojo: test de la función envoltorio del comando con base en memoria y `FakeGit`, comparando con `overview` directo (mismo resultado para el mismo `now`); test del contrato serializado sigue en verde
- [ ] 9.2 Verde: `get_git_overview(state, filter, tz)` usa `with_reader` con `git::overview(c, &ProcessGit::default(), &filter, &tz, now_ms())`, sin `cached` (el estado de git no depende de la generación de datos); eliminar `GitOverview::empty` solo si queda sin uso y actualizar su comentario de módulo; verificar `cargo test --workspace`, que `generate_handler!` y `src/lib/api.ts` no cambian (`git diff --stat`), `npx vitest run`, `npx tsc -b` y `npm run build`
- [ ] 9.3 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(git): resumen de Git real en el comando`

## 10. Servidor MCP

- [ ] 10.1 Rojo: en `src-tauri/mcp/src/main.rs`, `lista_todas_las_herramientas` exige `get_git_overview` con `inputSchema` objeto; test de `run_tool("get_git_overview", {})` sobre base en memoria devuelve un JSON con `gitAvailable`
- [ ] 10.2 Verde: rama `"get_git_overview"` en `run_tool` (`git::overview` con `ProcessGit`, `filter_from`, `tz_name()`, `ingest::now_ms()`) y entrada en `tools_list()` con `filter_schema()`; verificar `cargo test --workspace`
- [ ] 10.3 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(mcp): herramienta del resumen de Git`

## 11. Documentación

- [ ] 11.1 README: en «Qué muestra» la sección Git (coste por rama y commit) y en «De dónde salen los datos» que la app ejecuta `git` en modo solo lectura (sin red ni escritura, timeout de 10 s) sobre las carpetas de los proyectos; en «Servidor MCP» la herramienta `get_git_overview`; verificar que los nombres coinciden con `tools_list()`
- [ ] 11.2 Wiki: `docs/wiki/Funcionalidad.md` (sección Git y su lectura de solo consulta), `docs/wiki/Arquitectura.md` (puerto `GitCli` y adaptador `ProcessGit`) y `docs/wiki/Servidor-MCP.md` (herramienta nueva); verificar enlaces y nombres
- [ ] 11.3 Commit `docs: sección Git y lectura de repos en solo lectura`

## 12. Verificación final

- [ ] 12.1 Desde `src-tauri/`: `cargo fmt --check` sin diff, `cargo test --workspace` y `cargo clippy --all-targets --workspace` sin avisos; desde la raíz: `npx vitest run`, `npx tsc -b`, `npm run build`
- [ ] 12.2 `git diff main --stat` no incluye `src-tauri/Cargo.toml`, `src/lib/api.ts`, `src/dev/mock.ts`, UI ni i18n; `openspec validate backend-git --strict` pasa
- [ ] 12.3 Prueba manual con la app (`npm run tauri dev`): la pantalla Git muestra repos reales; con `git` fuera del `PATH` muestra «No se encontró git en este equipo»

## Workflow follow-up

- Archivar este cambio después del cambio del nuevo frontend, que crea la capacidad `coste-git`.
