# Idea 40: sesiones con esperas entre turnos

## Problema

Proyectos muestra el tiempo activo de cada proyecto, pero no distingue el tiempo en que el agente trabajaba del tiempo en que esperaba: una sesión de tres horas puede tener veinte minutos de llamadas y el resto de huecos, entre esperas de herramientas lentas, de red o de la propia persona. Esa sesión «larga» se lee como trabajo intenso y contamina cualquier impresión de cuánto tardan las cosas, sin que ningún apartado señale dónde se fue el reloj.

## Propuesta

En el detalle de sesión, una línea «Tiempo» que reparte la sesión en tres: tiempo en llamadas y herramientas, esperas entre turnos y huecos mayores de cinco minutos tratados aparte, con los tres huecos más largos señalados en la lista de turnos («espera de 22 min antes de este turno»). A nivel de periodo, un aviso informativo en «Lo que deberías saber» cuando una parte relevante del tiempo de las sesiones son esperas con herramientas implicadas —no esperas de la persona—, enlazando a esas sesiones. La app no adivina causas que no consten: si el hueco no rodea a una herramienta, lo llama «sin actividad registrada», y las sesiones interactivas cortas quedan fuera del aviso.

## Cómo se vería

```text
┌ Sesión · Tiempo ─────────────────────────────────┐
│  Duración 3 h 10 min                             │
│  Trabajando (llamadas+herram.)   24 min  13 %    │
│  Esperas entre turnos             31 min  16 %   │
│  Huecos >5 min (sin actividad)  2 h 15 min       │
│   turno 8: ⏸ 22 min de espera antes de seguir   │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

La sesión ya guarda turnos con su latencia de herramientas y el proyecto ya suma tiempo activo; esto descompone ese tiempo donde la persona investiga una sesión que «duró toda la tarde». Reutiliza marcas temporales existentes sin leer nada nuevo y se queda en local. Distingue esperar al sistema de simplemente no estar, que es la diferencia entre un problema accionable y la vida normal con la app abierta.

## Coste aproximado

M

## Riesgos

- Los relojes de los logs pueden saltar (cambios de hora, suspensión del equipo); huecos imposibles o negativos deben descartarse y no contarse como esperas.
- Una espera larga suele ser la persona pensando o en otra cosa; sin una herramienta implicada, la interfaz no debe llamarla «espera del sistema» ni contarla en el aviso.
- Sesiones reanudadas al día siguiente inflarían los huecos: un hueco que cruza el cierre de la app debe tratarse como fin de sesión a efectos de este reparto, o avisar de ello.
