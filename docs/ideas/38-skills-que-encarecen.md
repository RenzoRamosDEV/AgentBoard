# Idea 38: qué skills encarecen las sesiones

## Problema

Skills & Agents cuenta cuántas veces se invoca cada skill y subagente, pero no qué pasa con el coste cuando aparece. Hay skills que disparan sesiones largas y caras cada vez que se usan y otras que resuelven en dos turnos; hoy ambas se ven iguales en la lista, por frecuencia. Quien mantiene sus skills no tiene señal para revisar la que sale cara cada vez que se invoca.

## Propuesta

En Skills & Agents, añadir por skill y por subagente el coste medio de las sesiones que lo invocan, su coste total asociado y la comparación con la sesión media del mismo agente sin esa skill: «las sesiones con `revisar-pr` cuestan de media $1,80 frente a $0,70 sin ella». Al pulsar una, la lista de sus sesiones más caras enlaza al detalle. La comparación se etiqueta como asociación, nunca como causa, y con menos de un mínimo de sesiones en cada lado se muestra «datos insuficientes». Solo se agregan sesiones ya ingeridas; no se atribuye a la skill el coste de llamadas anteriores a su invocación dentro de la misma sesión si el dato permite separar, y si no, se dice que es el coste de la sesión completa.

## Cómo se vería

```text
┌ Skills & Agents ───────────── periodo: 30d ──────┐
│  Skill        Usos  Sesiones  $/sesión  sin ella │
│  revisar-pr     14        12     $1,80    $0,70  │
│  resumen         9         9     $0,30    $0,65  │
│  explorar        6         5     datos insufic.  │
│  Asociación, no causa · clic: sesiones más caras │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Skills, subagentes y sesiones ya están enlazados en la ingesta —Agent Types y Skills & Agents salen de ahí—, así que comparar el coste de las sesiones según invoquen o no una pieza es agregar lo que ya se sabe. Da a quien escribe skills el mismo espejo que ya tienen modelos o herramientas: uso, errores y ahora impacto en coste. Todo local, sin ejecutar skills ni leer sus textos: solo cuentas de sesiones.

## Coste aproximado

M

## Riesgos

- La skill cara puede serlo porque se invoca para tareas difíciles; el «frente a sesiones sin ella» debe leerse como contexto, y el texto tiene que impedir la conclusión automática de «esta skill desperdicia».
- Una sesión puede invocar varias skills y contaría en todas; los totales asociados no deben presentarse como sumables entre sí.
- Invocaciones dentro de subagentes no siempre se enlazan a la sesión principal; donde falte el enlace, la skill queda fuera de la comparación y debe contarse aparte.
