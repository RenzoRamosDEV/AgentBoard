# Idea 52: aviso cuando un proyecto dormido despierta

## Problema

Los proyectos se miran por lo que gastan, no por su silencio y su vuelta. Un repo aparcado durante dos meses que de pronto reaparece con una sesión cara —porque alguien retomó, porque un agente lo tocó en una tarea cruzada o porque se abrió por error— queda diluido en el total del periodo. Sin un aviso de reactivación, ese gasto inesperado en un sitio dormido no llama la atención de nadie.

## Propuesta

Un aviso informativo en «Lo que deberías saber» y en `get_insights`: «Proyecto que despierta», cuando un proyecto sin actividad durante al menos 30 días registra gasto de nuevo en el periodo y supera un mínimo visible (por ejemplo 1 $ o tres sesiones). El aviso dice cuánto llevaba sin actividad, cuánto ha gastado desde que volvió y enlaza al detalle del proyecto filtrado a los días recientes, donde se distinguen las sesiones nuevas de las viejas. Proyectos nuevos de verdad no cuentan como despertar: deben constar antes del silencio. Si el silencio se debe a logs rotados sin «Conservar el historial», el aviso no debe inventarse la fecha: requiere historial suficiente y calla cuando no lo hay.

## Cómo se vería

```text
┌ Lo que deberías saber ───────────────────────────┐
│  ℹ Proyecto que despierta: TiendaWeb             │
│     Sin actividad durante 64 días; desde el      │
│     martes lleva $4,30 en 5 sesiones.            │
│     [Ver sesiones recientes del proyecto]        │
│                                                  │
│  No salta con proyectos recién detectados.       │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Proyectos ya conoce las fechas de actividad y las sesiones de cada proyecto, y los avisos ya leen concentración, picos y sesiones caras sobre el filtro activo. Detectar el silencio largo seguido de actividad es leer la misma serie con memoria, algo que ningún apartado muestra al ordenar solo por coste del periodo. Llega igual por el panel y por MCP, es local y no necesita permisos ni datos nuevos: solo mirar también el hueco, no únicamente el gasto.

## Coste aproximado

S

## Riesgos

- Con la caché reconstruida o el historial no conservado, un proyecto viejo puede parecer que «despierta» cuando en realidad se releyó entero; el aviso exige escaneos estables previos y debe abstenerse tras reconstruir.
- Reactivar un proyecto es a menudo lo esperado al retomarlo; el aviso es informativo y debe poder silenciarse por proyecto si vuelve a ocurrir.
- El umbral de silencio fijo penaliza ciclos trimestrales legítimos; 30 días es el punto de partida, expuesto en la explicación del aviso y no una verdad universal.
