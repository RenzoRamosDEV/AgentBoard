# Idea 50: gasto por hora en todo el periodo

## Problema

El gasto por hora solo se desglosa en «Hoy». Para un periodo de 30 o 90 días no hay una foto de a qué horas suele ocurrir el trabajo con agentes: el único rastro es un aviso de porcentaje «fuera de horario» que dice si mucho gasto cae antes de las 9 o desde las 19, sin mostrar la forma del día. Quien quiere saber si su gasto es de mañanas, de tardes o de madrugadas no tiene gráfico donde verlo.

## Propuesta

En Daily Activity, una segunda vista «Por hora» que agrega todo el periodo filtrado en 24 barras (de 00 a 23): coste en cada hora y, entre paréntesis, número de días que contribuyen. Al pasar el ratón o enfocar dice agente y modelo dominantes de esa hora. La vista comparte periodo y filtros con la diaria, respeta el huso local que ya usan las consultas y no mezcla con el «por hora» de hoy, que sigue en el Resumen con su significado en vivo. Si el periodo es «Hoy», esta vista no se duplica: enlaza a la que ya muestra el Resumen.

## Cómo se vería

```text
┌ Daily Activity · Por hora ───── periodo: 30d ────┐
│  Coste por hora del día (todas las fechas):      │
│  ▂ ▁ ▁ ▂ ▅ █ ▇ ▅ ▃ ▂ …  de 00 a 23               │
│   10 h: $9,40 (30 días) · domina Claude Code     │
│  Madrugada 00–06: solo $1,10 en todo el periodo  │
│                                                  │
│  [Por día | Por hora]  (Hoy sigue en el Resumen) │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Las series por hora ya se calculan para «Hoy» y el aviso de fuera de horario ya agregaría el periodo sin enseñarlo. Esta vista hace visible ese agregado en el apartado donde vive la serie diaria, reutilizando la agregación horaria que el MCP ya ofrece como `get_hourly`. Todo es local, con las mismas marcas temporales que ya gobiernan qué cuenta como «hoy», y sin inventar horarios laborales de ningún país: enseña la forma y la persona concluye.

## Coste aproximado

S

## Riesgos

- Un periodo largo mezcla días laborables y fines de semana; la media por hora debe decir cuántos días aportan y no presentarse como «tu día típico» sin contexto.
- Cambios de hora y husos al viajar pueden desplazar llamadas una hora; se usa la zona local guardada en los ajustes de fechas, y debe constar en la ayuda.
- Sumar toda la historia («Todo») diluye patrones recientes; heredar los presets de periodo en vez de fijar el año es parte del diseño.
