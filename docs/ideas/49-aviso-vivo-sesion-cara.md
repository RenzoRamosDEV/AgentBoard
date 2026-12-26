# Idea 49: aviso en vivo de sesión que se encarece

## Problema

La sesión más cara solo aparece como aviso cuando ya terminó y se mira el periodo. Mientras está ocurriendo, «Hoy en directo» enseña su coste creciendo, pero nadie vigila la ventana mientras el agente trabaja en otra pantalla. Cuando la persona vuelve, la sesión que se fue a varios dólares ya es historia y el aviso llega tarde para decidir si valía la pena dejarla seguir.

## Propuesta

Un umbral opcional «Avísame si una sesión pasa de» en Ajustes › Presupuesto, con 5 $ por defecto si se activa, y notificación nativa única por sesión cuando la sesión activa lo cruza, tras una relectura del vigilante: «La sesión en AgentBoard lleva $5,20 y sigue activa». Pulsar la notificación abre esa sesión en vivo. Si cruza también el doble del umbral, un segundo y último aviso. Sin notificaciones si la app está en primer plano en esa misma sesión, porque ya se está viendo. Desactivado por defecto, y lo que ya terminó sin cruzar en vivo no genera avisos retroactivos al abrir la app.

## Cómo se vería

```text
┌ Ajustes › Presupuesto ───────────────────────────┐
│  [x] Avísame si una sesión activa pasa de: $5,00 │
│                                                  │
│  Notificación (una por umbral y sesión):         │
│  «La sesión en AgentBoard lleva $5,20 y sigue    │
│    activa»  → abre la sesión en Hoy en directo   │
│                                                  │
│  Sin segundo aviso salvo que duplique el umbral. │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

La sesión activa, su coste al momento y las notificaciones nativas de presupuesto ya existen por separado. Este aviso une las piezas en el único instante en que aún se puede actuar: mientras el agente sigue gastando. Reutiliza la relectura del vigilante en vez de crear sondeos, respeta las preferencias de avisos del 80 % y del 100 % sin mezclar umbrales, y todo ocurre con notificaciones del sistema en local.

## Coste aproximado

S

## Riesgos

- El vigilante notifica por relecturas; si llegan en bloque tras dormir el equipo, varias sesiones viejas no deben «cruzar en vivo» de golpe: solo avisa sesiones con actividad reciente.
- Un umbral único puede quedarse corto en modelos caros legítimos; debe ser importe de la persona y nunca un juicio sobre si la sesión «merece» el gasto.
- Notificar con la ventana visible mirando esa sesión es ruido; la deduplicación por sesión y umbral debe convivir con el estado de foco de la ventana.
