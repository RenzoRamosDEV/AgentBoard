# Idea 33: herramientas más lentas por latencia global

## Problema

La latencia p50 y p95 por herramienta solo se ve dentro del detalle de una sesión o de un proyecto. A escala del periodo no hay forma de saber qué herramienta es sistemáticamente lenta —la que tarda minutos en cada sesión— porque Tools ordena por uso y por errores, no por tiempo. Una herramienta lenta consume la paciencia y alarga cada turno sin dejar rastro en coste, así que nunca aparece como problema en ningún apartado.

## Propuesta

Añadir a Tools dos columnas, «p50» y «p95», calculadas con todas las sesiones del filtro, y permitir ordenar por ellas. Sobre la tabla, un mini-resumen nombra la herramienta con peor p95 con un mínimo de usos («`npm test`: p95 de 48 s en 210 usos») para que se entienda sin saber estadística. Al pulsar una herramienta se llega a las sesiones donde más tardó, reutilizando el detalle de sesión que ya muestra su latencia. Herramientas con muy pocos usos muestran la latencia con una marca de «pocos datos» y no entran en el resumen de «más lenta».

## Cómo se vería

```text
┌ Tools ─────────────────────── periodo: 30d ──────┐
│  Más lenta: npm test · p95 48 s (210 usos)       │
│  Herramienta     Usos  Errores   p50      p95    │
│  npm test         210      4 %    12 s     48 s  │
│  cargo build       96      1 %    20 s     41 s  │
│  Leer archivo   1.204      0 %   0,1 s    0,4 s  │
│  (ordenable por p95 ↓ · clic: sesiones lentas)   │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

La app ya calcula p50 y p95 por herramienta en la sesión y en el proyecto; esto solo lo agrega al alcance del periodo donde viven las decisiones («este comando siempre me hace esperar»). Encaja en Tools sin pantallas nuevas, usa duraciones ya registradas por la ingesta y se calcula en local. Complementa errores y uso con la tercera pata que falta —el tiempo— sin mezclarla con el coste en dinero, que ya tiene sus apartados.

## Coste aproximado

S

## Riesgos

- Un p95 con tres usos no dice nada; el mínimo de usos debe aplicarse y mostrarse, o el resumen coronará rarezas.
- No todos los agentes registran duraciones igual; donde no haya dato, la celda debe decir «sin dato» y no ordenar como si fuera instantánea.
- Agregar percentiles no se hace promediando percentiles de sesiones: debe calcularse desde las duraciones del filtro, y el coste de hacerlo no debe ralentizar el apartado.
