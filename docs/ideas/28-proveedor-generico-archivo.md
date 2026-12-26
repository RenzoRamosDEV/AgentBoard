# Idea 28: proveedor genérico desde un archivo

## Problema

AgentBoard solo ve los agentes con proveedor propio. Quien usa un agente nuevo, uno interno de su empresa o un script propio que llama a modelos queda fuera del panel, y cada caso pediría escribir y mantener un parser en Rust. Mientras tanto, esa parte del gasto no existe para los totales, y no hay una vía sencilla y documentada de «apuntar» datos con el formato común sin tocar el código de la app.

## Propuesta

Un proveedor «Archivo genérico» que vigila una carpeta elegida en Ajustes y lee archivos JSONL con un formato mínimo documentado en la wiki: una línea por llamada con fecha, sesión, proyecto, modelo y tokens (y, opcionalmente, coste declarado). Esas llamadas entran en la caché con el agente ficticio que nombre la persona («Agente interno») y aparecen en todos los apartados como un agente más, con el origen marcado. La app valida cada línea y descarta las inválidas contándolas en Estado de las fuentes, sin romperse. El formato, con un ejemplo de cinco líneas, se documenta para que cualquier script lo genere; nadie tiene que escribir Rust para sumar su agente.

## Cómo se vería

```text
┌ Ajustes › Datos ─────────────────────────────────┐
│  Archivo genérico                                │
│   Carpeta: [~/agentboard-importar      ]         │
│   Nombre en el panel: [Agente interno  ]         │
│   datos.jsonl · 1.204 llamadas · 3 líneas no     │
│   válidas (ver Estado de las fuentes)            │
│                                                  │
│  Ejemplo de línea (wiki):                        │
│  {"ts":…,"session":"s1","model":"…","in":1200,…} │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Los proveedores ya traducen formatos ajenos a unos tipos comunes (sesiones, llamadas, turnos) y la ingesta ya identifica cada llamada sin duplicar. Definir ese tipo común también como formato de entrada es abrir la puerta que la arquitectura ya dibuja, para agentes que nunca tendrán parser propio. Todo es local y en solo lectura sobre una carpeta elegida deliberadamente, sin red ni claves, y queda claro qué es dato declarado frente a dato leído de un agente soportado.

## Coste aproximado

M

## Riesgos

- Un formato demasiado libre se llenará de variantes incompatibles; la primera versión debe aceptar solo los campos mínimos y rechazar el resto avisándolo, no adivinar.
- Dato declarado puede mentir o duplicar lo que un proveedor real ya lee; el agente genérico debe poder excluirse de los presupuestos y marcarse siempre como «declarado».
- Si el archivo crece sin rotar, la ingesta por offsets debe comportarse como con cualquier log que encoge o se sustituye: retirando lo que ya no esté, sin costos fantasmas.
