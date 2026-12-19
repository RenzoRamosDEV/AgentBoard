# Idea 21: detectar bucles de reintentos en una sesión

## Problema

Los avisos cuentan comandos que fallan en todo el periodo, pero no el bucle concreto: la misma sesión que ejecuta el mismo test veinte veces seguidas con el mismo error, pagando cada intento. Ese gasto se reparte entre «comando que falla» y el total de la sesión, sin que nadie vea el patrón «estás en un bucle» ni cuánto lleva costado el bucle frente al resto del trabajo útil de esa sesión.

## Propuesta

Un aviso nuevo en «Lo que deberías saber» y en `get_insights`: «Bucle de reintentos», que salta cuando en una sesión el mismo comando o la misma herramienta falla tres o más veces seguidas (o cinco en total) sin un acierto entre medias. El aviso enlaza a la sesión y marca en su detalle el tramo del bucle: intentos, error repetido, duración y coste de ese tramo frente al total de la sesión. Comandos auxiliares ya excluidos en otros avisos (`echo`, `cd`, `grep`) no cuentan. Como el resto de avisos, se puede silenciar desde las preferencias si el patrón es esperado, por ejemplo en sesiones de depuración deliberadas.

## Cómo se vería

```text
┌ Lo que deberías saber ───────────────────────────┐
│  🔁 Bucle de reintentos: «npm test» falló 8      │
│     veces seguidas en la sesión de las 11:03.    │
│     Tramo del bucle: $0,94 de $2,10 de la sesión │
│     [Ver sesión con el tramo marcado]            │
│                                                  │
│  En el detalle: turnos 12–19 sombreados «bucle»  │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Shell Commands ya agrega uso y errores por comando y los avisos ya detectan el comando que falla en el periodo; esto baja al caso que duele, una sesión concreta con su coste enmarcado en el detalle que ya muestra turnos y latencia. Reutiliza la clasificación de errores y las exclusiones actuales, se expone igual en el panel y por MCP —donde el propio agente puede darse cuenta de su bucle— y se calcula en local sin leer nada nuevo.

## Coste aproximado

S

## Riesgos

- Reintentar es legítimo mientras se corrige entre intentos; el aviso debe exigir fallos seguidos sin ediciones intermedias, o lloverá sobre depuración normal.
- El mismo comando con argumentos distintos no siempre es el mismo intento; la agrupación debe normalizar como ya hace Shell Commands y, ante la duda, no agrupar.
- Marcar el tramo exige que el detalle de sesión localice turnos por posición; si una sesión se relee y cambia, la marca no debe señalar turnos equivocados.
