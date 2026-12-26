# Idea 09: pausar el vigilante para ahorrar batería

## Problema

El vigilante de archivos mantiene «Hoy en directo» al instante, pero trabaja igual cuando el portátil va con batería, cuando no hay ninguna sesión de agente activa o cuando la persona está de viaje sin programar. Quien nota el consumo no tiene un interruptor claro: puede cerrar la app y perder la bandeja y los avisos de presupuesto, o dejarla vigilando carpetas que nadie toca. Falta un modo de bajo consumo que no apague AgentBoard entero.

## Propuesta

Un ajuste «En vivo» en Ajustes con tres estados: «Siempre» (como hoy), «Pausar con batería» y «Manual». En manual, el vigilante se detiene y la barra superior muestra «En vivo pausado · datos de hace 12 min» con un botón «Actualizar ahora» que hace una relectura incremental puntual, como la del arranque. Con batería, la pausa entra sola al pasar a batería y «En vivo» vuelve al enchufar, avisándolo en ese mismo indicador para que nunca parezca que los datos están frescos si no lo están. Los avisos de presupuesto se evalúan tras cada actualización manual o al volver la corriente, y la bandeja lo refleja con el texto «pausado» junto al gasto. Por defecto, «Siempre», para no cambiar el comportamiento de quien ya la usa.

## Cómo se vería

```text
┌ Ajustes › Datos › En vivo ─────────────────────┐
│  (•) Siempre  ( ) Pausar con batería           │
│  ( ) Manual: solo al pulsar «Actualizar»       │
│                                                │
│  Barra superior en pausa:                      │
│  ⏸ En vivo pausado · hace 12 min  [Actualizar] │
│  Bandeja: «Mes $38,10 · en vivo pausado»       │
└────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

El vigilante con `notify` y la relectura incremental por offsets ya existen, y la app ya distingue estar en bandeja de estar cerrada; esto solo permite dormir la parte que gasta sin perder presupuestos ni el panel de hoy. Es un ajuste de Datos como «Solo memoria» o «Conservar el historial», con la misma filosofía de aplicarse sin reiniciar. Y es honesto con el dato: en vez de cifras viejas que parecen vivas, la interfaz dice de cuándo son, algo que el servidor MCP ya hace con `lastScanCompletedAt` y aquí llega también a la ventana.

## Coste aproximado

M

## Riesgos

- Detectar batería y corriente no es igual en Windows, macOS y Linux; si un sistema no lo informa, «Pausar con batería» debe mostrarse no disponible en vez de fallar en silencio.
- Un presupuesto puede superarse mientras está pausado; el aviso llegará a la siguiente actualización, y el texto del ajuste debe decirlo para no prometer inmediatez.
- Volver de la pausa debe releer solo lo nuevo por offsets, no reconstruir la caché, o el ahorro se pierde en un arranque caro tras cada enchufada.
