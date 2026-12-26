# Idea 31: ajustar la sensibilidad de los avisos

## Problema

Los avisos automáticos usan umbrales fijos: herramienta que falla con más del 10 %, pico de gasto al doble de la media, cache hit bajo al 70 %. Para quien gasta diez dólares al mes, esos avisos pueden ser ruido; para quien gasta quinientos, pueden llegar tarde. Hoy las preferencias solo encienden o apagan los avisos de presupuesto al 80 % y al 100 %: el resto no admite ni un «avísame antes» ni un «déjame en paz con esto», así que la lista de «Lo que deberías saber» no se adapta a la escala de cada persona.

## Propuesta

En Ajustes, la sección de avisos gana una sensibilidad por familia con tres niveles —«Antes», «Como ahora» y «Solo lo grave»— aplicada a los umbrales que ya existen: picos de gasto y ritmo, fallos de herramientas y comandos, y cache hit y compactaciones. Cada nivel dice en texto qué cambia («Antes: pico desde 1,5× tu media diaria») sin mostrar fórmulas. Además, cada aviso concreto en el Resumen lleva «Silenciar este tipo» que lo apaga sin buscar el ajuste. «Como ahora» es el valor por defecto y no cambia nada a quien no toque el ajuste. Los cambios aplican al recalcular avisos tras la siguiente relectura y también a lo que devuelve `get_insights` por MCP, para que el agente y la ventana cuenten lo mismo.

## Cómo se vería

```text
┌ Ajustes › Avisos ────────────────────────────────┐
│  Picos y ritmo      ( ) Antes (•) Como ahora     │
│                     ( ) Solo lo grave            │
│   Antes: pico desde 1,5× tu media diaria         │
│  Herramientas que fallan   (•) Como ahora …      │
│  Caché y compactaciones    ( ) Solo lo grave …   │
│                                                  │
│  En un aviso: [… Silenciar este tipo]            │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

«Lo que deberías saber» es una función central, con sus avisos ordenados de más a menos grave y duplicados en el MCP; hacerlos ajustables es afinar algo propio en vez de añadir un canal nuevo. Reutiliza las preferencias de avisos ya existentes en Ajustes (80 % y 100 %) y mantiene los valores actuales como centro, así que nadie recibe un comportamiento distinto por actualizar. Todo se decide y se calcula en local, sin perfiles en la nube ni aprendizaje automático opaco: tres niveles legibles por familia.

## Coste aproximado

M

## Riesgos

- Si cada familia tuviera un número libre, el ajuste sería ininteligible y cada aviso necesitaría su propia explicación; los tres niveles legibles son deliberadamente pocos.
- Cambiar la sensibilidad no debe resucitar avisos ya vistos como si fueran nuevos; la deduplicación actual por periodo debe respetarse al recalcular.
- «Solo lo grave» no puede esconder avisos de datos (modelos sin precio o totales parciales) mezclados con los de gasto: esas familias deben quedar fuera de este ajuste o con su propio control claro.
