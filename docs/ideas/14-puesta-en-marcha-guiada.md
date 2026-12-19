# Idea 14: puesta en marcha guiada en tres pasos

## Problema

La primera vez, AgentBoard abre directamente el panel. Si no detecta agentes, la persona ve apartados vacíos sin saber si es normal; si los detecta, nadie le explica de dónde salen los datos, que no se envía nada fuera ni qué presupuesto le conviene fijar. Esa explicación está en el README y la wiki, pero fuera de la app, así que el primer minuto —el que decide si se queda— es el más confuso.

## Propuesta

Solo en instalaciones nuevas (sin `settings.json` previo, con el criterio actual que ya distingue una instalación nueva para el tema), mostrar una bienvenida en tres pasos saltables en cualquier momento. Paso 1, «Qué encontró»: los agentes detectados y si tienen sesiones, con «sin sesiones todavía» cuando falten. Paso 2, «Tus datos se quedan aquí»: de qué carpetas lee, que es solo lectura y que la única red es el catálogo público de precios (y GitHub solo si se conecta después). Paso 3, «Pon un límite si quieres»: fijar el presupuesto mensual con un valor sugerido desde el gasto detectado o dejarlo sin límite. Al terminar cae en el Resumen con los filtros normales; un botón «Repetir bienvenida» en Ajustes permite volver a verla.

## Cómo se vería

```text
┌ Bienvenida a AgentBoard ──────── Paso 1 de 3 ────┐
│  Esto he encontrado en tu equipo:                │
│   ✓ Claude Code    38 sesiones                   │
│   ✓ Codex          21 sesiones                   │
│   ○ Cursor         instalado, sin sesiones aún   │
│  Solo leo esos registros; no envío tus datos.    │
│        [Saltar]              [Siguiente →]       │
│  Paso 2: privacidad · Paso 3: presupuesto        │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

La detección de agentes instalados aunque no tengan sesiones, la distinción de instalación nueva y los presupuestos ya existen por separado; la bienvenida solo los ordena en el primer arranque. Responde dentro de la app a las dos preguntas del primer minuto —«¿por qué está vacío?» y «¿adónde van mis datos?»— sin telemetría, sin cuenta y sin red nueva. Quien ya usa AgentBoard no la ve nunca, porque solo salta cuando no hay ajustes previos.

## Coste aproximado

M

## Riesgos

- Si la detección tarda en equipos con muchos logs, la bienvenida no debe bloquear: paso 1 admite «leyendo…» y deja saltar igual.
- El presupuesto sugerido desde un historial corto puede quedar muy bajo o muy alto; debe presentarse como punto de partida editable, nunca fijarse solo.
- Repetir la bienvenida no debe resetear ajustes al cerrarla a mitad; solo guarda lo que la persona confirme en cada paso.
