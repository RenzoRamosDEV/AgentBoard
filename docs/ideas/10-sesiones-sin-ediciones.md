# Idea 10: avisar de sesiones caras sin ediciones

## Problema

Los avisos automáticos detectan compactaciones, modelos caros o herramientas que fallan, pero no el desperdicio más silencioso: una sesión que gasta varios dólares en explorar, conversar y reintentar sin editar nunca un archivo ni dejar resultado. Esa sesión se diluye en el total del proyecto, y la persona no distingue el gasto que produjo código del que no produjo nada, así que repite el mismo patrón al día siguiente.

## Propuesta

Un aviso nuevo en «Lo que deberías saber» y en `get_insights`: «Gasto sin ediciones», que salta cuando una sesión supera un umbral (por ejemplo, 1 $ o el 10 % del gasto del periodo) sin ningún turno con ediciones de archivo ni comandos de test superados. El aviso enlaza a la lista de esas sesiones con su coste, su actividad dominante y su duración, ordenadas de la más cara a la más barata, reutilizando que los turnos ya se clasifican por actividad y ya se sabe si un turno editó. No juzga sesiones de exploración o conversación pedidas a propósito: el texto dice «sin ediciones registradas» y cada persona decide si era lo esperado; un botón «No avisar de sesiones de solo lectura» lo apaga, como las preferencias de avisos actuales.

## Cómo se vería

```text
┌ Lo que deberías saber ──────────────────────────┐
│  ⚠ Gasto sin ediciones: 3 sesiones, $4,90       │
│     sin editar archivos (12 % del periodo).     │
│     Sesión 14:02 · explorar · $2,10 · 22 min    │
│     Sesión 09:41 · conversar · $1,60 · 35 min   │
│     [Ver sesiones]  [No avisar de solo lectura] │
│                                                  │
│  (el resto de avisos, como hoy)                  │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Es un aviso más sobre el filtro activo, junto a los que ya calculan la sesión más cara, el 1-shot o el modelo caro en tareas sencillas, y usa datos que la ingesta ya guarda: coste por sesión y si cada turno editó. Llega a la vez al panel y al agente que pregunta por MCP, que es justo donde se puede corregir el hábito («pide primero un plan», «cambia de modelo para explorar»). Todo se calcula en local sobre los logs ya leídos, sin leer el texto de los prompts ni enviar nada fuera.

## Coste aproximado

S

## Riesgos

- Explorar sin editar a veces es el encargo correcto; un umbral bajo convertiría el aviso en ruido, así que debe exigir coste relevante y respetar el apagado por tipo de actividad de solo lectura.
- No todos los agentes anotan las ediciones igual; donde no se pueda saber, la sesión no debe contarse como «sin ediciones», sino excluirse del aviso.
- El umbral fijo en dólares castiga igual a quien gasta 5 $ y a quien gasta 500 $; conviene combinar importe y porcentaje del periodo, como hacen otros avisos de concentración.
