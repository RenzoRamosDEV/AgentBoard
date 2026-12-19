# Idea 43: abrir el proyecto en el explorador o editor

## Problema

Al detectar en AgentBoard que un proyecto se está encareciendo o fallando, el paso siguiente ocurre siempre fuera: hay que buscar esa carpeta en el explorador de archivos o abrir el editor a mano y navegar hasta ella. El panel conoce la carpeta raíz de cada proyecto —Git la usa en modo de solo lectura—, pero no ofrece el camino de vuelta al sitio donde se va a trabajar.

## Propuesta

En Proyectos y en el detalle de cada proyecto, dos acciones junto a su nombre: «Abrir carpeta», que abre la carpeta raíz existente en el explorador de archivos del sistema, y «Abrir en el editor», que la abre en el editor configurado en un ajuste nuevo donde puede escribirse un comando opcional o elegirse el editor detectado. La ruta se pasa como argumento, nunca dentro de una cadena de shell. Si la carpeta ya no existe, el botón se desactiva diciendo «la carpeta ya no existe» en vez de fallar al pulsarlo. No se reanuda ninguna sesión de agente ni se escribe en el proyecto: solo se pide al sistema que abra el sitio.

## Cómo se vería

```text
┌ Proyecto · AgentBoard ───────────────────────────┐
│  /home/usuario/AgentBoard   rama: main           │
│  [Abrir carpeta] [Abrir en el editor ▾]          │
│                                                  │
│  Sesiones, modelos y coste (como hoy)…           │
│                                                  │
│  Ajustes: Editor [Detectado: code        ]       │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Los proyectos ya se detectan por carpeta y el proyecto conserva su `repo_root` para las lecturas de Git. Cerrar el círculo entre «ver el problema aquí» y «ir a resolverlo allí» es un paso de flujo de trabajo dentro de la misma máquina, sin servicios externos ni nuevas lecturas de datos. Es distinto de las sesiones: no lanza agentes ni comandos dentro del repositorio, únicamente abre la carpeta en las herramientas que la persona ya usa.

## Coste aproximado

S

## Riesgos

- Abrir programas externos es una superficie delicada: ruta siempre como argumento separado y editor solo si está configurado o detectado, sin ejecutar cadenas pegadas por el usuario sin mostrarlas.
- Un proyecto agrupa worktrees; debe abrirse la carpeta de la fila elegida y decir cuál si hay varias raíces, no una arbitraria.
- Si el editor no está instalado, el error debe ser comprensible y dejar intacta la opción de abrir la carpeta.
