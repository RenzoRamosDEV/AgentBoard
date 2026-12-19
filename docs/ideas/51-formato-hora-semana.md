# Idea 51: formato de hora y primer día de semana

## Problema

En General solo se elige el idioma, y las horas y los inicios de semana se derivan de él o del sistema. Quien trabaja en español pero prefiere el reloj de 12 horas, o en inglés con la semana empezando en lunes, no puede decirlo: «Hoy en directo» etiqueta sus horas en un formato fijo y las lecturas por semana arrancan donde toque sin que la persona lo controle. Son preferencias de lectura básicas que hoy no existen en ningún ajuste.

## Propuesta

Dos preferencias nuevas en Ajustes › General, junto a Idioma: «Formato de hora: Sistema / 24 h / 12 h» y «La semana empieza en: Sistema / Lunes / Domingo». El formato de hora gobierna las etiquetas de horas en Hoy en directo, el gasto por hora y las horas de inicio y fin de sesión. El inicio de semana gobierna qué se considera semana en las agrupaciones que lo necesiten y el orden de los días donde se listen, sin cambiar cómo se agrupan los días naturales en Daily Activity ni cómo calcula el patrón semanal de la proyección, que lo dirá con su explicación. Por defecto, «Sistema», para que nadie note cambio alguno al actualizar.

## Cómo se vería

```text
┌ Ajustes › General ───────────────────────────────┐
│  Idioma          [Español ▾]  (como hoy)         │
│  Formato de hora (•) Sistema ( ) 24 h ( ) 12 h   │
│  Semana empieza  (•) Sistema ( ) Lunes ( ) Dom.  │
│                                                  │
│  Hoy en directo: «sesión de 9:04 a 10:15» o      │
│  «9:04 AM–10:15 AM», según lo elegido            │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

General ya centraliza el idioma del que hoy dependen los formatos; separar hora y semana como preferencias explícitas con «Sistema» por defecto respeta esa arquitectura y no altera ninguna cifra, solo cómo se leen. Son ajustes locales y exportables como el resto, sin red. Aunque parece menor, las horas están en el gesto más frecuente de la app, mirar Hoy en directo, y un formato que choca se paga muchas veces al día.

## Coste aproximado

S

## Riesgos

- Formateadores sueltos por pantalla pueden dejar alguna hora en el formato viejo; debe centralizarse como hoy se centraliza el idioma, incluidos la bandeja y el MCP cuando dé horas.
- Cambiar el inicio de semana no debe mover presupuestos ni meses: su alcance debe limitarse y enumerarse en la ayuda para no prometer más de lo que hace.
- Con «Sistema», el comportamiento depende del equipo; el ajuste debe mostrar el valor efectivo resultante («Sistema: 24 h, lunes»), no esconderlo.
