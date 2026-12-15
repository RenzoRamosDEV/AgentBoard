# Design

## Context

- `src-tauri/src/git.rs` ya define el contrato serializable (`GitOverview`, `GitBranchRow`, `GitCommitRow`, `GitDay`, `SkippedRepo`, `BranchStatus`) y `GitOverview::empty()`. `commands::get_git_overview(filter, tz)` devuelve `empty()` sin tocar la base.
- Datos disponibles: `projects(id, name, cwd, repo_root)`, `sessions(id, agent_id, project_id, git_branch, is_subagent, …)` y la vista `call_costs` (coste precalculado por llamada, columna `ts`).
- Reutilizables: `queries::Filter::sql(col)` (periodo + agentes + proyectos sobre `c`/`s`), `tz::parse`, `tz::day_start`, el patrón de reloj inyectado de `findings::compute(conn, f, now, tz)` y los helpers `with_reader`/`run_blocking` de `commands.rs`.
- Restricciones: sin dependencias nuevas en `Cargo.toml`; sin cambios en `generate_handler!`, `src/lib/api.ts`, UI ni i18n. Requisitos de comportamiento: ver `specs/coste-git/spec.md`.

## Goals / Non-Goals

**Goals:**
- Dominio puro y testeable sin procesos reales: CLI y reloj inyectados.
- Número acotado de invocaciones de git por repo (lotes de 200).
- Fallo aislado por repo: un repo roto no tumba el resumen.

**Non-Goals:**
- Paralelizar repos entre hilos (10 repos secuenciales caben en el presupuesto; se revisa solo si se mide lo contrario).
- Caché propia de resultados de git (la interfaz ya cachea con `queryStore`).
- Tests de integración con repos temporales reales: el adaptador es delgado y el `Command` se prueba con un caso mínimo (ver Decisión 6).

## Decisions

### 1. Puerto `GitCli` + adaptador `ProcessGit` + `FakeGit` (Ports and Adapters)

```rust
pub enum GitError { NotInstalled, Timeout, Failed(String) }
pub trait GitCli: Send + Sync {
    fn run(&self, repo: &Path, args: &[&str]) -> Result<String, GitError>;
}
```

- `ProcessGit`: `Command::new("git")` con `-C <repo>` primero, `GIT_TERMINAL_PROMPT=0`, `LC_ALL=C`, `GIT_OPTIONAL_LOCKS=0`, `stdin(null)`, stdout/stderr por tubería; en Windows `creation_flags(CREATE_NO_WINDOW)` vía `std::os::windows::process::CommandExt` (stdlib). `ErrorKind::NotFound` → `NotInstalled`; salida ≠ 0 → `Failed(stderr recortado a 200 caracteres)`.
- Timeout de 10 s sin crates: hilos lectores de stdout/stderr (evitan bloqueo por tubería llena) + bucle `try_wait` con espera corta hasta el plazo; al vencer, `kill()` + `wait()` → `Timeout`.
- Lista blanca: `run` rechaza (`Failed`) cualquier subcomando fuera de `rev-parse`, `symbolic-ref`, `for-each-ref`, `log`, `merge-base`, `name-rev`, `config`. Defensa en profundidad barata y testeable con el fake.
- `FakeGit` (solo `#[cfg(test)]`): mapa `(repo, args) → Result<String, GitError>` y registro de invocaciones (para el escenario «no hace más invocaciones» y el límite de invocaciones).
- Alternativas descartadas: `git2`/`gix` (prohibidos, binario mayor); un trait por operación (`default_branch()`, `log()`…) en vez de `run` genérico: más superficie en el fake y en el puerto sin beneficio, porque el parseo es dominio y debe testearse igual.
- `merge-base` sigue en la lista blanca, pero el dominio no lo usa: la relación de ancestro se obtiene en una sola invocación (Decisión 2), lo que evita además tratar el código de salida 1 de `--is-ancestor` como resultado normal y no como error.

### 2. Dominio `overview(conn, git, filter, tz, now) -> anyhow::Result<GitOverview>`

Firma pura respecto a reloj y CLI (patrón de `findings::compute`). Flujo por repo, en orden, cada paso con `?` hacia un `Result<RepoData, GitError>` local que, si falla, va a `skipped`:

```
repos de la BD (SQL con Filter::sql) ─▶ validar directorio ─▶ rev-parse --is-inside-work-tree
  ─▶ config user.email ─▶ symbolic-ref origin/HEAD │ for-each-ref refs/heads │ rev-parse --abbrev-ref HEAD
  ─▶ log --branches --no-merges (since/until) ─▶ name-rev (lotes ≤200)
  ─▶ for-each-ref --merged <D> refs/heads ─▶ log --no-walk=unsorted padres (lotes ≤200)
```

- `NotInstalled` en la primera invocación corta todo y devuelve `empty()` con `git_available = false`.
- `rev-parse --is-inside-work-tree` distinto de `true` o `Failed` en ese paso → proyecto ignorado en silencio (no es repo); `Timeout` → `skipped`.
- `config user.email` sale con código 1 y stderr vacío cuando no está definido: `Failed("")` en ese paso significa «sin email» (se conservan todos los autores), no error. `symbolic-ref --quiet` sin `origin/HEAD` se trata igual (siguiente candidato). Cualquier otro `Failed` con mensaje omite el repo.
- Ruta de `repo_root` que no es un directorio existente: se ignora en silencio antes de lanzar git (comprobación con `Path::is_dir`).
- `main`/`master` se comprueban contra la salida de `for-each-ref` (ya leída), no con invocaciones extra.
- Cálculo en memoria tras obtener los datos de git: atribución, estados, agregados. El SQL se limita a dos lecturas: (a) repos candidatos; (b) llamadas `(repo_root, git_branch, session_id, is_subagent, ts, cost_usd)` de las sesiones de los repos leídos con `Filter::sql("c.ts")`, y (c) para `costPerMergedBranchUsd`, las llamadas sin límite de periodo de las ramas fusionadas (mismo filtro con `from`/`to` a `None`).
- Ventana de coste por commit: llamadas de la rama ordenadas por `ts`; suma por búsqueda binaria del intervalo `(ts_padre, ts]`. `None` si el intervalo está vacío.
- Días locales: `tz::parse(tz)` + `tz::day_start`; la serie se genera recorriendo días con `day_start(prev + 36 h)` para tolerar cambios de hora.
- Invocaciones por repo: 7 fijas como máximo (`rev-parse --is-inside-work-tree`, `config user.email`, `symbolic-ref`, `for-each-ref refs/heads`, `rev-parse --abbrev-ref HEAD` solo si hace falta, `log`, `for-each-ref --merged <D>` solo si hay rama por defecto) + ⌈commits/200⌉ × 2 (`name-rev` y padres) ≤ 8 + ⌈commits/200⌉ × 2. Invocar `merge-base --is-ancestor` por rama superaría ese límite con muchas ramas, así que la relación de ancestro de todas las ramas sale de una sola `for-each-ref --merged <D> --format=%(refname:short) refs/heads` (misma semántica: B es ancestro de D), también de lectura.

### 3. Comando Tauri

`get_git_overview` pasa a recibir `state: tauri::State<'_, AppState>` (lo inyecta Tauri; el contrato `{ filter, tz }` de la interfaz no cambia) y usa `with_reader(&state, move |c| git::overview(c, &ProcessGit, &filter, &tz, now_ms()))`. No se usa `cached`: la caché de resultados se invalida por generación de datos de la base, y el estado de git cambia sin que la base cambie, por lo que serviría datos rancios. `generate_handler!` no cambia.

### 4. Servidor MCP

Encaja de forma mínima: una rama `"get_git_overview"` en `run_tool` que llama a `git::overview(conn, &ProcessGit, &f()?, &tz_name(), ingest::now_ms())` y una entrada en `tools_list()` con `filter_schema()`. Sin nuevas dependencias ni cambios de protocolo. Requiere que `ProcessGit` y `overview` sean públicos en `agentboard_lib::git`.

### 5. Contrato TS

Sin cambios: ningún campo nuevo ni renombrado. `src/dev/mock.ts` conserva su forma.

### 6. Estrategia de pruebas

- Unitarias del dominio con `FakeGit` + SQLite en memoria con las migraciones existentes (helper `db` de tests ya usado por `queries`), reloj fijo. Cubren todos los escenarios de la spec, incluidas las tablas de ejemplo (coste de `c1`/`c2`/`c3`, estados con `now = 12 dic 2026 12:00` y límite exacto de 30 días).
- Parseo (formato `%x1f`, sufijos `~N`/`^N`, `undefined`, `origin/` prefijo) con tablas de casos (particiones de equivalencia y valores límite: 199/200/201 hashes por lote, 0 commits, email vacío).
- Rendimiento: test normal con 10 repos × 500 commits (5 000) contra `FakeGit`, límite 500 ms y aserción del número de invocaciones por repo.
- Adaptador `ProcessGit`: tests mínimos sin repos temporales: binario inexistente (constructor con nombre de programa inyectable, por defecto `"git"`) → `NotInstalled`; subcomando fuera de la lista blanca → `Failed`; recorte de stderr a 200 caracteres como función pura. El timeout se prueba sobre la función de espera con plazo inyectable y un proceso de larga duración del propio sistema solo si es determinista; si no, se justifica como mutante superviviente.

### 7. Decisiones tomadas al implementar

- **Módulos.** `git.rs` (contrato, `overview` y las consultas SQL), `git/cli.rs` (puerto `GitCli`, `GitError` y `FakeGit`), `git/process.rs` (`ProcessGit`), `git/repo.rs` (lectura y parseo de un repo) y `git/report.rs` (tabla de ramas, serie diaria y últimos commits en memoria). Las pruebas de `overview` van en `git/overview_tests.rs`.
- **Formatos de git.** `for-each-ref --format=%(refname:short)%1f%(committerdate:unix)` (en `for-each-ref` el escape es `%1f`, no `%x1f`; el hash de la punta no hace falta). `log --format=%H%x1f%ct%x1f%P%x1f%ae%x1f%s`, sin `%h`: `shortHash` son los 7 primeros caracteres de `%H`, como pide la spec. `symbolic-ref --quiet --short refs/remotes/origin/HEAD` (devuelve `origin/<rama>`).
- **`name-rev` sin `--name-only`.** Con hashes completos, la salida `hash nombre` se asocia por hash; con `--name-only` un objeto que git salte desalinearía la salida.
- **Mismo repo en varias carpetas.** El primer paso es `rev-parse --is-inside-work-tree --show-toplevel` (sigue siendo una invocación). Dos `repo_root` distintos con la misma carpeta raíz de git (p. ej. un proyecto en una subcarpeta del repo) son un solo repo: se lee una vez y las llamadas de las sesiones de todas sus carpetas cuentan para él (también en el coste por rama fusionada). Sin esto, la prueba con datos reales contaba dos veces los commits.
- **Nombre del repo.** Si varios proyectos comparten `repo_root`, lo representa el proyecto cuya carpeta es la raíz y, si no hay, el de menor id; con carpetas distintas del mismo repo, el primero por orden de `repo_root`.
- **Periodo exacto.** `--since=@{from/1000}`/`--until=@{to/1000}` acotan el `log` en segundos y después se filtra en ms: `from` incluido, `to` excluido, como en `Filter`.
- **Fechas de los padres.** Se conocen las de todos los commits listados por `log` (de cualquier autor); solo se leen con `log --no-walk=unsorted` las que faltan de los 50 commits con rama más recientes de cada repo (los únicos que pueden salir en `commitsLatest`), así que es como mucho una invocación por repo.
- **Ventana de coste de un commit.** Usa las llamadas del periodo (la misma lectura que el resto del resumen); las llamadas anteriores al inicio del periodo no cuentan en el primer commit de la ventana.
- **Serie diaria.** Va del día local de `from` (o de la primera actividad) al de `to − 1 ms` (o al de `now`). Con 0 repos leídos, `daily` queda vacía.
- **Coste por rama fusionada.** Una consulta por fila `merged` de la tabla (suma de llamadas sin periodo con `ts ≤` punta, mismo filtro de agentes y proyectos).
- **`FakeGit`.** Además de las respuestas por `(repo, args)`, admite respuestas por prefijo de argumentos (gana la última configurada) para `name-rev`, `log` y `for-each-ref --merged`, y hace fallar la prueba ante cualquier subcomando que no sea de lectura; así todas las invocaciones de las pruebas pasan por la lista blanca.
- **Timeout del adaptador.** Se prueba `run_with_timeout` con `ping -n 30 127.0.0.1` (Windows) o `sleep 30` (Unix) y un plazo de 200 ms; la salida normal y la de error se prueban con el `git` del sistema sin repos (`rev-parse --sq-quote` y `-C` a una carpeta inexistente).
- **Costes a cero.** Las sumas de coste empiezan en `+0.0`: la `Sum` de `f64` de un iterador vacío da `-0.0`, que se serializa como `-0.0` y la interfaz pintaba «-$0.00» en ramas sin llamadas (visto en la prueba con datos reales).
- **Logs.** El módulo no escribe trazas con datos de git; una prueba comprueba que su código no usa `info!`, `warn!` ni `error!`.
- **Mutation testing.** `cargo-mutants` no está instalado: muestreo manual de mutantes por grupo sobre el diff con un límite de 3 minutos.
- **Verificación con datos reales (12.3).** Sin tocar la app del usuario: `get_git_overview` del servidor MCP compilado sobre los logs y repos reales (5 repos, 343 commits en 30 días, sin omitidos, unos 2-7 s con el escaneo) y la pantalla Git del servidor de desarrollo en Chrome sin interfaz con ese resumen inyectado en lugar del mock; también el estado `gitAvailable = false` («No se encontró git en este equipo»).
- **Commits.** El estado de rama (`Repo::status`) se commitea con la tabla de ramas, su primer uso, para no dejar código sin usar entre commits.

## Risks / Trade-offs

- [`name-rev` elige el nombre «más cercano» y puede atribuir un commit compartido a otra rama] → aceptado: la spec fija exactamente esa regla; cada commit pertenece a una sola rama.
- [Repos grandes con `log` lento] → timeout de 10 s por invocación y el repo pasa a `skipped`; la UI muestra el aviso.
- [Git de versión antigua sin `--no-walk=unsorted` o `for-each-ref --merged`] → ambos existen desde git 2.7; un fallo cae en `skipped` con stderr.
- [Lectores del pool ocupados durante la lectura de git] → el comando mantiene la conexión mientras se lanza git. Mitigación si se mide contención: leer de la base, soltar la conexión, invocar git y volver a leer. No se hace ahora (YAGNI).
- [Procesos zombis al vencer el timeout] → `kill()` seguido de `wait()` siempre.
- [Fusión por squash/rebase no se detecta como `merged`] → limitación conocida de la regla de ancestro; la rama aparece `active`/`abandoned`.

## Migration Plan

- Sin migraciones de base ni de ajustes. El cambio sustituye el cuerpo del stub; revertir el commit devuelve el resumen vacío.
- Orden de archivo: después del cambio del nuevo frontend, que crea la capacidad `coste-git` (este cambio retira su requisito de resumen vacío).
