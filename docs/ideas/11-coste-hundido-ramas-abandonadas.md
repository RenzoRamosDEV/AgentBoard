# Idea 11: coste hundido en ramas abandonadas

## Problema

El apartado Git clasifica las ramas en activas, fusionadas y abandonadas y muestra el coste de cada una, pero nadie suma lo que se quedó en las abandonadas. Una rama probada durante dos días con un modelo caro y nunca fusionada sigue en la tabla mezclada con el trabajo entregado, así que el coste «útil» y el coste de explorar quedan indistinguibles y no hay señal para revisar o borrar esas ramas.

## Propuesta

Añadir en Git un bloque «Coste hundido» que suma el coste en IA de las ramas abandonadas (sin commits en 30 días y no fusionadas, con el criterio actual) y lo lista por rama: coste, días desde el último commit, sesiones y modelo principal. El bloque dice también qué parte del gasto del periodo en ese repo es coste hundido, en porcentaje. Pulsar una rama lleva a sus sesiones para decidir con contexto. No borra ramas ni ejecuta nada que escriba en el repo: solo lee con los subcomandos de consulta actuales y ofrece «Copiar nombre de rama» para que la persona actúe en su terminal si quiere.

## Cómo se vería

```text
┌ Git · AgentBoard ────────────────────────────────┐
│  💸 Coste hundido: $11,40 (18 % del repo)        │
│   feat/prueba-graphql   $6,20  hace 44 días      │
│   spike/nuevo-parser    $3,10  hace 61 días      │
│   fix/intento-cache     $2,10  hace 38 días      │
│   [Ver sesiones] [Copiar nombre de rama]        │
│  (abajo, la tabla de ramas como hoy)             │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Git ya lee las ramas en solo lectura, ya distingue fusionadas de abandonadas y ya cruza coste por rama y por commit contando solo los commits de la cuenta conectada. Este bloque solo agrega lo que la tabla dispersa: cuánto dinero quedó sin entregar y dónde. Ayuda a limpiar ramas y a aprender qué exploraciones salen caras, sin pedir más permisos, sin red nueva y sin escribir en ningún repositorio.

## Coste aproximado

S

## Riesgos

- «Abandonada» por fecha no significa inútil: una rama en pausa larga puede retomarse, así que el texto debe decir «sin actividad en 30 días», no «basura».
- El coste por rama se estima desde el commit anterior, como en los últimos commits; el bloque debe heredar esa cautela y no presentar la cifra como exacta al céntimo.
- Sin cuenta de GitHub conectada el apartado ya pide conectarla; el bloque no debe mostrarse con datos parciales como si fueran totales.
