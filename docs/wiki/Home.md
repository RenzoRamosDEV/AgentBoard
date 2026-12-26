# AgentBoard

AgentBoard es una aplicación de escritorio de **código abierto** que muestra qué hacen los
agentes de código de una persona —Claude Code, Codex CLI, GitHub Copilot CLI, Cursor CLI,
Gemini CLI, Muse Code y OpenCode— y cuánto cuestan, leyendo los registros que esos agentes ya dejan en
el ordenador.

El proyecto nace de una idea sencilla: los agentes de código generan mucha actividad (llamadas,
tokens, sesiones, herramientas, comandos) y un gasto que normalmente queda repartido y opaco.
AgentBoard lo reúne en un único panel, sin enviar tus datos fuera de la máquina.

## Principios

- **Local y privado.** No usa proxy, ni claves de API, ni telemetría. Ningún dato de uso sale
  del equipo: las únicas peticiones de red son un GET anónimo al catálogo público de precios de
  LiteLLM (como mucho una vez cada 24 h), la comprobación de versión nueva en las releases de
  GitHub y, solo con la cuenta de GitHub conectada, las del inicio de sesión (`github.com`), las
  de su perfil (`api.github.com` y `avatars.githubusercontent.com`) y las de las pull requests
  abiertas de los repos de tus proyectos; el token vive en el almacén de credenciales del
  sistema (ver [Funcionalidad](Funcionalidad.md#cuenta-de-github)).
- **Solo lectura.** Lee los logs existentes; no modifica el trabajo de los agentes.
- **Caché local reconstruible.** Lo leído de los logs se guarda en una caché SQLite en la carpeta
  de datos del usuario (solo legible por él) para que el arranque lea solo lo nuevo. Solo contiene
  lo que ya está en los logs y se puede borrar o reconstruir en cualquier momento; con «Solo
  memoria» no se guarda en disco (solo quedan los ajustes y el catálogo público de precios).
- **Multiplataforma.** Se compila y ejecuta en Linux, Windows y macOS (Tauri + Rust + React).

## Licencia

AgentBoard se distribuye bajo licencia **MIT**. El código está disponible para leerlo, usarlo,
modificarlo y redistribuirlo.

## Páginas de esta wiki

- **[[Funcionalidad]]** — qué muestra la app y sus funciones de escritorio.
- **[[Arquitectura]]** — cómo se montó el proyecto por dentro.
