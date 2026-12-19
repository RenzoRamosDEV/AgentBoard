# Idea 26: panel giratorio para una segunda pantalla

## Problema

Quien deja AgentBoard en un monitor secundario mientras programa quiere echar un vistazo sin tocar nada: hoy la ventana se queda en el apartado donde quedó, y para alternar entre Resumen, el mes y los proyectos hay que ir a clicar. Un panel pensado para mirarse de reojo no existe, y acercarse con el ratón rompe el flujo justo en los días de trabajo intenso con agentes, que es cuando más se mira el gasto.

## Propuesta

Un modo «Panel en segunda pantalla» que pone la ventana a pantalla completa, con cifras grandes y rotación automática entre una lista corta y elegible de apartados (por defecto Resumen, By Model y Proyectos) cada 20 segundos, pausando la rotación 30 segundos en cuanto detecta ratón o teclado. Una barra fina muestra qué vista está y en cuánto cambia la siguiente; con `Esc` se sale al modo normal tal como estaba. Respeta movimiento reducido (sin transiciones animadas) y el filtro activo, para que lo que gira sea lo que la persona estaba mirando. Es solo presentación local: no comparte pantalla con nadie ni envía la vista a ningún sitio.

## Cómo se vería

```text
┌ PANTALLA COMPLETA · Resumen · siguiente en 12 s ─┐
│                                                    │
│   HOY $4,20        MES $38,10   PROY. $51,20       │
│                                                    │
│   Agente        Coste   Sesiones                   │
│   Claude Code   $24,10        38                   │
│   Codex         $ 9,80        21                   │
│                                                    │
│  ▓▓▓▓▓░░░  Resumen → By Model → Proyectos          │
│  (mover el ratón pausa · Esc sale)                 │
└────────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

El vigilante ya mantiene los datos vivos sin recargar y la bandeja ya es el vistazo rápido; este modo es el vistazo amplio para quien tiene dónde dejarlo abierto. Reutiliza los apartados existentes a otro tamaño y ritmo, sin cálculos nuevos ni red, y convive con temas y acento actuales. No es un modo para capturar ni compartir imágenes: es la misma ventana, pensada para quedarse quieta en otro monitor.

## Coste aproximado

M

## Riesgos

- Rotar mientras se edita un ajuste robaría el sitio; el modo debe negarse a arrancar desde pantallas de edición y guardar la vuelta exacta al salir.
- En un solo monitor, la pantalla completa puede atrapar a quien entró por error: `Esc` y un aviso de salida siempre visibles son obligatorios, no opcionales.
- Girar con datos parciales sin decirlo engaña de lejos; cada vista en rotación debe heredar los avisos de parcialidad de su apartado normal.
