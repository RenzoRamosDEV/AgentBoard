# Idea 17: auditoría de privacidad en local

## Problema

AgentBoard promete que ningún dato sale de la máquina, y el README detalla las únicas peticiones de red y qué se guarda en disco. Pero esa promesa se lee fuera de la app y no se puede comprobar dentro: la persona no ve qué carpetas se están leyendo ahora, cuándo fue la última descarga del catálogo de precios, si GitHub está conectado o qué archivos suyos existen en la carpeta de datos, así que tiene que fiarse del texto.

## Propuesta

Un apartado «Privacidad» en Ajustes que lo muestra con datos reales de la instalación, no con un texto fijo. Tres bloques: «Qué leo», con las fuentes detectadas por agente y la fecha de la última lectura; «Qué guardo», con los archivos de la carpeta de datos, su tamaño y qué contiene cada uno, con acceso directo a «Solo memoria», «Reconstruir caché» y borrar el perfil de GitHub; y «Red», con la última petición al catálogo de precios (cuándo y que fue un GET sin datos del usuario) y el estado de la cuenta de GitHub, o «sin cuenta conectada: ninguna petición a GitHub». Nada de esto finge ser un registro de seguridad: es el estado actual, y si algo no se puede saber, se dice «sin datos».

## Cómo se vería

```text
┌ Ajustes › Privacidad ────────────────────────────┐
│  Qué leo (solo lectura)                          │
│   Claude Code  ~/.claude/projects · hace 2 min   │
│   Codex        ~/.codex/sessions  · hace 2 min   │
│  Qué guardo                                      │
│   cache.sqlite 84 MB [Reconstruir] [Solo memoria]│
│   github-cache.json — sin cuenta conectada       │
│  Red                                             │
│   Precios LiteLLM: GET hace 6 h (sin tus datos)  │
│   GitHub: sin cuenta · ninguna petición          │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

«Local y privado» es el primer principio del proyecto en el README y la wiki; este apartado lo vuelve comprobable sin salir de la app, juntando información que ya existe repartida: fuentes y vigilante, carpeta de datos, caché de precios y estado de la cuenta. No añade telemetría ni envía nada para «demostrar» privacidad, lo cual sería contradictorio: todo se lee del propio equipo y se queda en la ventana.

## Coste aproximado

S

## Riesgos

- Mostrar rutas completas en pantalla puede filtrar el nombre de usuario en una captura; conviene abreviar el inicio del perfil como `~`, igual que la documentación.
- Las fechas de «última lectura» deben venir del escaneo real (`lastScanCompletedAt` o su equivalente en la app); un texto decorativo que no refleje el estado sería peor que no tener apartado.
- El bloque «Red» no puede prometer un historial que no se guarda; debe ceñirse a lo conocido (última descarga del catálogo y estado de la cuenta) y decir su límite.
