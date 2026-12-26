# Idea 48: atrás y adelante en la navegación

## Problema

La navegación es por apartados, paleta y clics en detalles, pero sin memoria: al abrir una sesión desde una lista y volver, la pantalla se reconstruye y se pierde el desplazamiento, el orden de la tabla o el contexto de dónde se venía. Quien investiga saltando entre Resumen, un proyecto y tres sesiones repite camino a cada vuelta, como si cada clic cerrara la puerta anterior.

## Propuesta

Un historial de navegación propio con botones atrás y adelante junto al buscador, y sus atajos habituales (Alt+flecha izquierda o derecha y los botones laterales del ratón donde el sistema los entregue). Cada paso del historial guarda apartado, proyecto o sesión y el filtro vigente; atrás restaura también el desplazamiento y el orden de tabla de esa vista si aún son aplicables. La paleta y los enlaces internos añaden pasos como cualquier clic. El historial es solo de la sesión de la ventana: al cerrar la app se olvida, sin guardarlo en ajustes ni mezclarlo con los datos.

## Cómo se vería

```text
┌ Barra superior ──────────────────────────────────┐
│  [←] [→]  Apartado: Sesión · Proyecto AgentBoard │
│  Alt+← vuelve a Proyectos tal como estaba        │
│  Alt+→ regresa a esta sesión                     │
│                                                  │
│  Resumen → Proyecto → Sesión 12 → (atrás: estás  │
│  de nuevo en el proyecto, con su scroll)         │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Moverse entre apartados, proyectos y sesiones es ya el gesto básico de la app —la paleta, «Hoy en directo» y los tops enlazan entre sí constantemente—. Dotar a ese movimiento de atrás y adelante hace usable la investigación real, sin cambiar ninguna pantalla ni ningún cálculo. Es interfaz local, efímera y sin permisos nuevos, en la línea de cuidar el foco y el teclado que la app ya practica.

## Coste aproximado

S

## Riesgos

- Restaurar scroll y orden sobre datos que el vigilante acaba de cambiar puede colocar a la persona en una fila que ya no es la que dejó; debe restaurarse por identidad de fila cuando exista.
- Un atrás que atraviesa un diálogo o la paleta puede atrapar el foco; esos elementos quedan fuera del historial y devuelven el foco como ya hacen.
- Historial infinito en sesiones largas de investigación debe acotarse, por ejemplo a los últimos 50 pasos, sin que nadie lo note.
