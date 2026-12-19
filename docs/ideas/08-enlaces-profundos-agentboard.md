# Idea 08: enlaces agentboard:// a vistas y sesiones

## Problema

AgentBoard se consulta desde muchos sitios —la terminal, el README de un proyecto, una nota, la respuesta de un agente por MCP— pero no hay forma de enlazar a lo que se está mirando. Para enseñar «mira el coste de este proyecto» hay que describir la ruta («abre Proyectos, busca…») o hacer una captura, y un agente que cita una sesión en su respuesta no puede dejar un enlace que la abra. El panel sabe mostrarlo todo, pero nada fuera de la ventana puede señalarlo.

## Propuesta

Registrar el esquema `agentboard://` en el sistema para abrir la app ya en el sitio indicado: `agentboard://proyecto/<nombre>`, `agentboard://sesion/<id>`, `agentboard://apartado/modelos?periodo=30d` o `agentboard://resumen?periodo=hoy`. Dentro de la app, un botón «Copiar enlace» en el detalle de proyecto y de sesión y en la barra superior copia esa URI al portapapeles. Si la app ya está en la bandeja, el enlace la trae al frente en la vista pedida; si no, la arranca ahí. La URI solo lleva identificadores y filtros visibles (apartado, periodo, proyecto, sesión), nunca rutas completas ni tokens, y un enlace con un proyecto que ya no existe abre el apartado con un aviso «ya no está» en vez de fallar.

## Cómo se vería

```text
En una nota, un README o la respuesta de un agente:
  «El gasto está aquí: agentboard://proyecto/AgentBoard»

En la app, al copiar desde el detalle:
┌ Proyecto AgentBoard ─────────── [Copiar enlace] ┐
│  agentboard://proyecto/AgentBoard               │
│  → al abrirlo: Proyectos, ese proyecto, 30d     │
│  agentboard://sesion/01a29040…  → esa sesión    │
└─────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

La app ya vive en la bandeja y ya sabe saltar a un apartado, un proyecto o una sesión con Ctrl K; el enlace profundo es esa misma navegación dirigida desde fuera, sin inventar pantallas nuevas. Sirve al flujo real de trabajo —documentar un gasto, dejarlo en un issue local o que lo cite el MCP— manteniendo todo en la máquina: registrar un esquema y copiar texto no envía datos a ningún servicio. No reanuda la sesión en el agente ni comparte capturas; solo abre AgentBoard donde se le dice.

## Coste aproximado

M

## Riesgos

- Registrar un esquema en Windows, macOS y Linux tiene mecanismos distintos y el instalador debe hacerlo sin pedir privilegios nuevos; hay que probarlo en los tres paquetes.
- Un enlace puede llegar de cualquier programa; la app debe tratarlo como entrada no fiable: validar apartado, periodo e identificadores contra lo conocido antes de navegar.
- Dos instalaciones o la app en pruebas pueden disputarse el esquema; debe ganar la instalación estable y decirlo en Ajustes si no se pudo registrar.
