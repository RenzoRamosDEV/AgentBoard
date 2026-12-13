# Design

## Context

- Contrato fijo en `src-tauri/src/github.rs` (`GithubProfile`, `ContributionDay`, `serde(rename_all = "camelCase")`) y `src/lib/api.ts`; el comando `get_github_profile(force)` de `commands.rs` llama hoy a un stub `profile(force) -> None`. Los errores llegan a la UI como cadena (`CmdResult<T> = Result<T, String>`).
- `settings.rs` ya guarda `github_user`/`github_token`, valida el login con `is_github_login` (privada) y enmascara el token en `Debug`. `memory_only` decide el modo de la caché SQLite; `set_settings` detecta el cambio con `cache_mode_change`.
- `pricing/http.rs` tiene el patrón de cliente: `reqwest::blocking` con rustls sin proveedor propio (`install_crypto_provider`, privada), timeout 8 s, `SystemClock`. `pricing/source.rs` escribe `pricing-cache.json` en `db::data_dir()` con `.tmp` + `rename`.
- CSP de la app: `"csp": null` en `tauri.conf.json`. Dependencias disponibles: `reqwest` (blocking, rustls), `serde`/`serde_json`, `chrono`, `tracing`, `tracing-subscriber` (`fmt`), `tempfile` (dev). No hay `regex` ni parser HTML.

## Goals / Non-Goals

**Goals:**
- Dominio puro y testeable sin red: HTTP, caché y reloj inyectados; todo el comportamiento de los specs cubierto con fakes.
- Cero dependencias nuevas; reutilizar el cliente y la validación existentes.
- El token nunca sale de `api.github.com` ni llega a logs, caché o errores.

**Non-Goals:**
- Cambios de CSP (sigue en `null`; los data URL de imagen no necesitan host externo).
- Coordinar llamadas concurrentes (dos llamadas simultáneas pueden descargar dos veces; es inocuo).
- Limpiar `github-cache.json` al cambiar o borrar el usuario (una caché de otro login se ignora y se sobrescribe).

## Decisions

### D1. Módulo `github/` con puertos y adaptadores
`src-tauri/src/github.rs` pasa a `src-tauri/src/github/`:

| Archivo | Responsabilidad |
| --- | --- |
| `mod.rs` | Tipos del contrato (sin cambios), `GithubError`, función de dominio `profile(...)` (política de caché y orquestación) |
| `http.rs` | Puerto `GithubHttp`, `HttpResponse`, `NetError`, adaptador `ReqwestGithubHttp`, construcción de cabeceras por host |
| `parse.rs` | Parseo puro: JSON REST del usuario, JSON GraphQL, HTML de contribuciones |
| `calendar.rs` | Puro: normalización (orden, duplicados, recorte 371), `totalLastYear`, rachas |
| `cache.rs` | Puerto `ProfileCache` con `DiskCache { dir }` y `MemoryCache` (estático de proceso) |

Puerto HTTP:
```rust
pub struct HttpResponse { pub status: u16, pub body: String }
pub struct NetError; // conexión, DNS, timeout o cuerpo ilegible; sin mensaje (no filtra URL ni cabeceras)
pub trait GithubHttp: Send + Sync {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<HttpResponse, NetError>;
    fn post_json(&self, url: &str, headers: &[(&str, &str)], body: &str) -> Result<HttpResponse, NetError>;
}
```
Dominio:
```rust
pub enum GithubError { Offline, NotFound, Unauthorized, RateLimited, Message(String) }
// Display: "offline" | "not_found" | "unauthorized" | "rate_limited" | el mensaje
pub fn profile(http: &dyn GithubHttp, cache: &dyn ProfileCache, user: Option<&str>,
               token: Option<&str>, force: bool, now: i64) -> Result<Option<GithubProfile>, GithubError>
```
- Alternativa: `cache_dir: Option<&Path>` con `None` = memoria. Descartada: la caché en memoria necesita un sitio donde vivir y el dominio acabaría con un estático global; el puerto `ProfileCache { load() -> Option<CachedProfile>, save(&CachedProfile) }` deja el estático en el adaptador y los tests usan `MemoryCache::default()` o `DiskCache` sobre `tempfile`.
- Reloj: `now: i64` (ms) como parámetro; el comando pasa `pricing::http::SystemClock.now_ms()`. Un trait más sería ceremonia.
- `user: Option<&str>`: `None` → `Ok(None)` antes de tocar caché o red (spec «Peticiones solo con usuario configurado»).

### D2. Comando
`get_github_profile(force)` → `run_blocking`: `settings::load()`; cache = `MemoryCache::global()` si `memory_only` o no hay `db::data_dir()`, si no `DiskCache::new(dir)`; `github::profile(&ReqwestGithubHttp::new(), cache, user, token, force, now)`, error → `e.to_string()`. Sin cambios en `generate_handler!`. `set_settings`: cuando `cache_mode_change` devuelve `Memoria`, borra `github-cache.json` (best-effort, `NotFound` ignorado) con una función de `github::cache`.

### D3. Cabeceras por host, decididas en un solo sitio
Función pura `headers_for(url, token) -> Vec<(&str, String)>` en `http.rs`: siempre `User-Agent: AgentBoard`; si `url` empieza por `https://api.github.com/` añade `Accept: application/vnd.github+json`, `X-GitHub-Api-Version: 2022-11-28` y, con token, `Authorization: Bearer {token}`. El dominio la usa para cada petición; el fake registra lo recibido y los tests comprueban host a host. La comprobación por prefijo exacto (`https://api.github.com/` con barra) evita `api.github.com.evil` y similares.

### D4. Adaptador `reqwest`
`ReqwestGithubHttp` construye un `reqwest::blocking::Client` con `timeout(8 s)`, `redirect(Policy::none())` y `install_crypto_provider()` (pasa a `pub(crate)` en `pricing/http.rs`). Cualquier error de envío o de lectura del cuerpo → `NetError` sin mensaje. Sin redirecciones el token no puede viajar a otro host y un 3xx sale como «GitHub respondió 3xx». Tests con `TcpListener` local de una respuesta (patrón de `pricing/http.rs`): cabeceras recibidas, cuerpo POST, 3xx no seguido, conexión rechazada → `NetError`.

### D5. Clasificación de respuestas
Función pura `classify(status, body) -> Result<(), Failure>` común a las tres peticiones del perfil y del calendario (el avatar no la usa: cualquier fallo suyo es `null`):

| Estado | Resultado |
| --- | --- |
| 200 | OK |
| 404 | `NotFound` |
| 401 | `Unauthorized` |
| 429; 403 con cuerpo que contiene `rate limit` (sin distinguir mayúsculas) | `RateLimited` |
| 500–599 | `Transient` (como fallo de red) |
| otro | `Message("GitHub respondió {status}")` |

- Se descarta leer `x-ratelimit-remaining`: obligaría a ampliar `HttpResponse` con cabeceras; GitHub incluye «rate limit» en el cuerpo de los límites primario y secundario, y 429 se clasifica siempre como límite. Un 403 sin ese texto (p. ej. token sin permisos) sale como «GitHub respondió 403».
- GraphQL 200 con `errors`: `NOT_FOUND` → `NotFound`, `RATE_LIMITED` → `RateLimited`, otro → `Message("GitHub respondió con errores")`. JSON ilegible → `Message("respuesta de GitHub no válida")`.

### D6. Orden de peticiones y política de caché
1. Validar login (`settings::is_github_login`, pasa a `pub(crate)`) → si no, `Message("usuario de GitHub no válido")` sin red.
2. `cache.load()` filtrado por `login.eq_ignore_ascii_case(user)`. Si `!force` y `now - fetched_at < 3_600_000` → devolver con `stale = false`.
3. Perfil REST; si falla, no se pide nada más. Después avatar (D9, nunca falla el perfil) y calendario: GraphQL con token; HTML sin token.
4. Éxito → `GithubProfile` con `fetched_at = now`, `stale = false`; `cache.save` (un fallo al escribir se registra a `warn` sin ruta ni datos y no rompe la respuesta).
5. Fallo `Transient`/`NetError`/`RateLimited` + caché del mismo login → caché con `stale = true`. Sin caché → `Offline` o `RateLimited`. `NotFound`, `Unauthorized` y `Message` se devuelven tal cual.

Formato de `github-cache.json`: `{ "login", "fetchedAt", "profile": GithubProfile }` (`GithubProfile` gana `Deserialize`; no cambia la serialización). Escritura `github-cache.json.tmp` + `rename`; archivo ilegible → sin caché. El token no forma parte de ningún tipo serializado.

### D7. Parseo HTML mínimo con `str::find`
Sin crate nuevo (un parser HTML completo, p. ej. `scraper`, arrastra `html5ever` y decenas de crates para leer dos atributos):
- Tooltips: recorrer `<tool-tip`, leer el atributo `for` del tag de apertura y el texto hasta `</tool-tip>` → `HashMap<id, texto>`.
- Celdas: recorrer `<td`, tomar el tag hasta `>`; quedarse con las que tienen `ContributionCalendar-day` como token del atributo `class`; leer `data-date`, `id`, `data-level`.
- Lectura de atributo: `name="` precedido de espacio en blanco (para que `id` no coincida con `data-id` ni `for` con `data-for`), valor hasta la siguiente `"`. Orden de atributos indiferente; comillas simples no soportadas (GitHub usa dobles).
- Fecha válida con `chrono::NaiveDate::parse_from_str("%Y-%m-%d")`; celda con fecha ilegible se descarta.
- Recuento: texto recortado; empieza por `No contributions` → 0; si empieza por dígitos y comas → entero sin comas; si no, ilegible. Un día sin tooltip o con texto ilegible → toda la respuesta usa `data-level` (0→0, 1→1, 2→4, 3→7, 4→11; nivel ausente o fuera de rango → la celda se descarta) con `approximate = true`.
- Ningún día → `Message("no se pudo leer el calendario de GitHub")`.
- Tests golden con fixtures pequeños escritos a mano en `src-tauri/src/github/fixtures/` (`contributions-exact.html`, `contributions-missing-tooltip.html`, `contributions-empty.html`, `user.json`, `graphql-calendar.json`, `graphql-not-found.json`), con `octocat` y fechas de ejemplo, sin datos personales reales; se incluyen con `include_str!`.

GraphQL: cuerpo construido con `serde_json::json!` (escapa el login aunque ya esté validado):
`{"query":"query($login:String!){user(login:$login){contributionsCollection{contributionCalendar{totalContributions weeks{contributionDays{date contributionCount}}}}}}","variables":{"login":"{usuario}"}}`.

### D8. Calendario y rachas
`calendar::normalize(days) -> Vec<ContributionDay>`: ordenar por fecha, deduplicar (gana la última aparición), recortar a fechas `> última − 371 días`. `total_last_year`: suma de fechas `> última − 365 días`. Rachas sobre `NaiveDate`: un hueco de fechas corta la racha; la actual empieza en el último día o, si su recuento es 0, en el anterior. Funciones puras, tabla de casos de los specs.

### D9. Avatar descargado en el backend como data URL
El panel debe mostrar la imagen de GitHub del usuario. `GithubProfile` gana `avatar_data_url: Option<String>` (`avatarDataUrl: string | null` en `src/lib/api.ts`; `src/dev/mock.ts` con un data URL pequeño de ejemplo).
- Origen: `avatar_url` de la respuesta REST del usuario. Solo se acepta si empieza exactamente por `https://avatars.githubusercontent.com/`; si no, no se pide nada y `avatarDataUrl = null`.
- Petición: `GET` con el mismo puerto `GithubHttp`, añadiendo `s=96` (`?s=96` o `&s=96` si la URL ya tiene `?`). Cabeceras de `headers_for` (solo `User-Agent`: el host no es `api.github.com`, así que nunca lleva `Authorization`). Para leer bytes y tipo, el puerto gana `get_bytes(url, headers) -> Result<BinaryResponse { status, content_type, body: Vec<u8> }, NetError>`; el fake lo configura por URL igual que `get`.
- Aceptación: estado 200, `Content-Type` (sin parámetros, sin distinguir mayúsculas) en `image/png`, `image/jpeg`, `image/gif`, `image/webp`, y cuerpo de 1 a 262 144 bytes. Resultado `data:<mime>;base64,<datos>`.
- Base64: no hay crate `base64` como dependencia directa (solo transitiva) y no se añaden dependencias; `github/avatar.rs` incluye un codificador estándar mínimo (alfabeto RFC 4648 con relleno `=`) con tests de los vectores de la RFC.
- Orden: después del perfil REST y antes del calendario. Cualquier fallo del avatar (red, estado, tipo, tamaño, URL no permitida) deja `avatarDataUrl = null` sin afectar al perfil ni a la política de caché.
- Caché: el data URL forma parte de `GithubProfile` y se guarda con él (funciona sin red).
- UI: `GithubPanel.tsx` muestra `<img src={avatarDataUrl} alt={login}>` redonda de 64 px (diseño: «avatar 64»), y el identicon actual cuando es `null`.
- CSP: `tauri.conf.json` tiene `"csp": null`, así que no se toca; si algún día deja de ser `null`, bastará con `img-src 'self' data:`.
- Alternativa descartada: `<img src="https://avatars.githubusercontent.com/...">` directo en el webview: el webview contactaría un tercer host en cada render, no funcionaría sin red y no se aplicaría el límite de tamaño y tipo.

### D10. Logs
El módulo `github` no emite eventos con URL, cabeceras, cuerpo ni ajustes; como mucho el estado HTTP y el tipo de error a `debug`/`warn`. El comando conserva `#[tracing::instrument(skip_all)]`. Un test instala un suscriptor `tracing_subscriber::fmt` con nivel `TRACE` y escritor en memoria (`with_default`) alrededor de `profile` con token y fake (éxito y fallo) y comprueba que la salida no contiene el token.

## Risks / Trade-offs

- [GitHub cambia el HTML de contribuciones] → la ruta sin token degrada a aproximada (sin tooltips) o a «no se pudo leer el calendario»; la ruta con token (GraphQL) es estable. Fixtures golden detectan regresiones del parser.
- [Sin `x-ratelimit-remaining`, un 403 de límite con cuerpo atípico sale como «GitHub respondió 403»] → aceptado; los cuerpos documentados contienen «rate limit».
- [Sin token, la API REST limita a 60 peticiones/h por IP] → la caché de 1 h deja una petición REST por hora en uso normal.
- [Redirecciones desactivadas] → si GitHub redirige alguna URL, el panel muestra «GitHub respondió 30x» en vez de seguirla; preferible a arriesgar el token.
- [Dos llamadas simultáneas descargan dos veces] → inocuo; la escritura atómica evita archivos corruptos.
- [Parser ad hoc] → acotado a lo que se lee; tests de particiones (orden de atributos, `data-id`/`data-for` señuelo, comas de miles, tooltip ausente, nivel fuera de rango).

## Migration Plan

- Sin migración de datos: `github-cache.json` es nuevo y desechable. Rollback = revertir los commits; el archivo sobrante se ignora.
- La UI no cambia: el stub devolvía `null` («Conecta GitHub»); ahora llega perfil o error con los códigos que la UI ya maneja.

## Implementation Decisions

- El avatar se pide con `get_bytes` del puerto HTTP en lugar de ampliar `HttpResponse`: las tres peticiones de texto no necesitan bytes ni tipo, y el límite de 256 KB se comprueba sobre los bytes reales.
- Las cabeceras viajan como `&[(&'static str, String)]` (lo que devuelve `headers_for`) en lugar de `&[(&str, &str)]`, para no convertir en cada petición.
- `http` y `cache` son `pub(crate)` (los usa `commands.rs`); `parse`, `calendar` y `avatar` son privados del módulo. Hasta conectar el comando, los submódulos llevaron `#[allow(dead_code)]`, retirado en el commit del comando.
- GraphQL con `data.user = null` y sin `errors` se trata como `not_found`.
- El avatar se pide con `headers_for(url, None)`: nunca recibe el token, aunque el host ya lo excluiría.
- El envoltorio del comando (`github_profile_for` en `commands.rs`) normaliza los ajustes (usuario en blanco = sin cuenta) y elige `MemoryCache::global()` con «Solo memoria» o sin carpeta de datos. `forget_github_disk_cache` borra `github-cache.json` cuando `cache_mode_change` devuelve `Memoria`.
- Interfaz: `<img class="gh-avatar">` de 64 px y `border-radius: 50%` (diseño: «avatar 64»); el identicon de respaldo conserva su tamaño. `src/dev/mock.ts` usa un GIF de 1×1 en el color de acento.
- Verificación con red real: test `#[ignore]` `perfil_real_de_octocat` (usuario público `octocat`, sin token) que confirma el parseo del HTML real de contribuciones (sin aproximación) y la descarga del avatar PNG. El HTML real coincide en forma con los fixtures; no hizo falta ajustar el parser.
- Mutation testing: `cargo-mutants` no está instalado; muestreo manual por grupo con copia de seguridad, restauración garantizada y lotes de menos de 3 minutos.

