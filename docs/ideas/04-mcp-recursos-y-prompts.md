# Idea 04: recursos y prompts en el servidor MCP

## Problema

El servidor MCP expone 24 herramientas y funciona bien cuando el agente ya sabe qué preguntar. Pero quien llega sin conocer AgentBoard no descubre qué puede pedir: tiene que adivinar nombres como `get_cost_by_model` o leer la wiki fuera de la conversación. Además, las preguntas más repetidas («¿cuánto llevo este mes?», «¿qué modelo me conviene?») obligan a encadenar varias herramientas a mano cada vez, con resultados desiguales según el agente.

## Propuesta

Aprovechar las otras dos primitivas de MCP que hoy no se usan. Primero, recursos navegables con URI propia, por ejemplo `agentboard://resumen/30d` o `agentboard://proyecto/<nombre>`, que devuelven en JSON o Markdown lo mismo que calcula cada apartado, para que el agente pueda leer contexto sin «llamar» una herramienta. Segundo, prompts reutilizables del servidor —plantillas con argumentos como periodo o proyecto— para las tres preguntas frecuentes: resumen del periodo, «qué modelo me sale más caro y con qué alternativa ahorraría» y «en qué proyecto se va el gasto». El agente las ofrece en su interfaz y las rellena con las herramientas actuales; no hace falta ninguna herramienta de datos nueva. Todo sigue en stdio, sin app abierta y sin red.

## Cómo se vería

```text
En el agente (MCP):  Recursos disponibles
  agentboard://resumen/30d        → coste, sesiones, top…
  agentboard://proyecto/AgentBoard → detalle del proyecto

Prompts disponibles
  /resumen-gasto   (periodo=30d)   → «Resume mi gasto…»
  /modelo-conviene (proyecto=…)    → «Compara modelos…»
  /donde-se-va     (periodo=7d)    → «Explica el gasto…»
```

## Por qué encaja en AgentBoard

El MCP es ya la vía para «consultarlo desde otro agente» en mitad de una conversación; recursos y prompts son la parte del protocolo pensada para descubrir y reutilizar, y hoy está vacía. Reutiliza las consultas y los avisos de `get_insights` sin duplicar cálculos, mantiene al servidor respondiendo la negociación al instante y cargando en memoria con la primera consulta, y no abre ninguna petición de red nueva: el agente lee en local lo que ya lee por herramientas.

## Coste aproximado

M

## Riesgos

- No todos los clientes MCP muestran recursos y prompts igual; las herramientas deben seguir bastando por sí solas para no degradar a quien no los vea.
- Las URI deben validar el periodo y el nombre de proyecto como el resto de entradas del servidor, sin aceptar rutas que salgan de los datos agregados.
- Las plantillas de prompt envejecen si cambian los nombres de herramientas; conviene generarlas desde la misma lista que registra el servidor.
