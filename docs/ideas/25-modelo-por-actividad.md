# Idea 25: qué modelo rinde mejor por actividad

## Problema

By Activity reparte el gasto por tipo de tarea y By Model da coste y 1-shot por modelo, pero por separado. La pregunta práctica —«para depurar, ¿qué modelo me sale mejor según mi propio historial: el caro que acierta a la primera o el barato que reintenta?»— exige cruzar ambas cosas mentalmente. Hoy solo hay un aviso suelto cuando el modelo caro se usa en tareas sencillas, sin la tabla que lo demuestre con los datos de la propia persona.

## Propuesta

Una tabla cruzada actividad × modelo en By Activity: por cada actividad (coding, testing, debugging, exploración…) y modelo con datos suficientes, coste por turno, porcentaje 1-shot y número de turnos. La mejor opción de cada actividad según coste por turno con 1-shot comparable se marca con «te rinde mejor» y su motivo en texto. Con pocos turnos la celda dice «datos insuficientes» en vez de recomendar. Es una lectura del historial propio, no un consejo genérico: si solo se ha usado un modelo para una actividad, no finge comparar y lo dice.

## Cómo se vería

```text
┌ By Activity · modelo por actividad (30d) ────────┐
│  Actividad   Modelo      $/turno  1-shot  Turnos │
│  debugging   sonnet-5     $0,09    88 %     210  │
│  debugging   opus         $0,21    91 %      64  │
│   → te rinde mejor sonnet-5: 1-shot parecido,    │
│     menos de la mitad por turno                  │
│  testing     haiku        $0,03    94 %     180  │
│  explorar    … «datos insuficientes» (<20 turnos)│
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Los turnos ya se clasifican por actividad y ya se calcula el 1-shot por modelo; cruzarlos es agregar lo mismo por dos claves que ya existen, en local y sin servicios externos. Convierte el aviso puntual de «modelo caro en tareas sencillas» en evidencia consultable y ayuda a elegir modelo por tipo de tarea con números propios, que es justo el tipo de decisión que el panel promete facilitar. No recomienda con datos ajenos ni envía nada fuera.

## Coste aproximado

M

## Riesgos

- Un 1-shot alto en turnos fáciles no significa mejor modelo: la tabla debe mostrar turnos y coste por turno juntos y abstenerse con muestras pequeñas, para no coronar al azar.
- Actividades mal clasificadas contaminan la recomendación; conviene heredar la clasificación actual sin crear una segunda.
- «Te rinde mejor» puede leerse como garantía; el texto debe anclarse al periodo («en tus últimos 30 días») y dejar la tabla visible tras la frase.
