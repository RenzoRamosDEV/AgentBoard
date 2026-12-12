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
