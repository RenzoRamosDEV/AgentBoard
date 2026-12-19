# Idea 47: apartado en una ventana independiente

## Problema

Todo el panel vive en una sola ventana: para mirar By Model mientras se trabaja en Proyectos hay que ir y volver, perdiendo el sitio en ambas partes. Quien tiene dos monitores no puede dejar un apartado fijo al lado de la ventana principal sin duplicar la aplicación, y comparar dos apartados a la vez —el uso más natural de un panel de control— es imposible.

## Propuesta

Un botón «Abrir en ventana nueva» en la cabecera de cada apartado que lo saca a una ventana Tauri propia, con el mismo filtro activo en ese momento y viva con las relecturas del vigilante. La ventana secundaria es de solo lectura: comparte filtros al nacer, pero cambiar luego el filtro en la principal no la arrastra salvo que se pulse «Sincronizar». Cerrar la secundaria no afecta a la principal ni a la bandeja, y puede haber hasta dos secundarias para no disparar el consumo. La principal recuerda qué apartados quedaron fuera solo durante la sesión, sin convertirlo en un ajuste persistente complicado.

## Cómo se vería

```text
┌ By Model ───────────── [Abrir en ventana nueva] ─┐
│   → Ventana 2: By Model (30d, filtros de origen) │
│                                                    │
│  Ventana principal: Proyectos (se sigue usando)  │
│  Ventana 2: By Model, viva · [Sincronizar] [×]   │
│  Ventana 3 (opcional): Git                       │
│                                                    │
│  Cerrar las secundarias no cierra la bandeja.    │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Tauri ya sostiene más de una ventana en este producto —el panel de hoy de la bandeja es una ventana emergente— y todos los apartados consumen el mismo filtro y las mismas consultas con lectores separados de la caché. Sacar un apartado a su ventana es reutilizar esa capacidad para comparar de verdad, sin cálculos nuevos y manteniendo la lectura en local. No rota solo ni impone pantalla completa: es la persona quien coloca cada vista donde la quiere, junto a la principal.

## Coste aproximado

M

## Riesgos

- Cada ventana viva que escucha relecturas puede multiplicar el trabajo de consultas; el límite de dos y compartir la instantánea cuando coincidan filtros es parte del diseño, no un adorno.
- Dos ventanas con filtros divergentes pueden confundir («¿por qué no cuadran?»): cada secundaria debe mostrar su periodo y filtros siempre en la cabecera.
- En Linux con WebKitGTK, crear ventanas dinámicas puede variar por compositor; si una plataforma no lo permite, el botón debe ocultarse allí en vez de fallar.
