# Idea 15: autodiagnóstico de rendimiento en Ajustes

## Problema

Cuando AgentBoard va lento —arranque largo, panel que tarda, CPU en reposo alta— la persona no sabe si es su historial enorme, un log gigante de un agente o la caché, y quien mantiene el proyecto solo recibe un «va lento» sin cifras. El trabajo de rendimiento existe (benchmarks y presupuestos en `docs/perf/`), pero es interno: la app no se mide a sí misma delante de la persona usuaria.

## Propuesta

Un bloque «Rendimiento» en Ajustes › Datos que mide y muestra en local: cuánto tardó la última ingesta y la última reconstrucción, cuánto ocupa la caché SQLite, cuántos archivos de log se vigilan y cuál es el más grande por agente, y cuánto tarda en calcularse el Resumen actual. Si algo supera un umbral razonable, lo dice en lenguaje llano con la acción que ya existe («un log de Codex ocupa 400 MB; reconstruir la caché no lo reduce: es el historial del agente»). Un botón «Copiar diagnóstico» deja ese resumen en texto en el portapapeles, sin rutas completas ni contenido de logs, para pegarlo en un issue si la persona quiere.

## Cómo se vería

```text
┌ Ajustes › Datos › Rendimiento ───────────────────┐
│  Última lectura de logs      1,8 s  ✓            │
│  Resumen (30d)               0,3 s  ✓            │
│  Caché local                 84 MB  ✓            │
│  Logs vigilados              312 archivos        │
│   ⚠ Codex: rollout de 410 MB (el mayor)          │
│  [Copiar diagnóstico]  (sin rutas ni contenido)  │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

La ingesta incremental por offsets, la caché reconstruible y el vigilante son el corazón técnico de la app; hacer visibles sus tiempos convierte un «va lento» en un dato accionable sin abrir herramientas externas. Vive donde ya están «Solo memoria» y «Reconstruir caché», reutiliza contadores que la ingesta ya conoce y no envía nada: copiar es una acción manual de la persona, como copiar el resumen en Markdown.

## Coste aproximado

M

## Riesgos

- Medir no debe ralentizar lo medido: los tiempos deben recogerse de las operaciones ya hechas, no lanzar lecturas extra solo para el panel.
- El diagnóstico copiado no debe filtrar rutas de usuario ni nombres de proyecto sensibles; solo tamaños, tiempos y agentes, revisables antes de copiar.
- Un umbral fijo de «lento» en un equipo modesto avisaría siempre; los avisos deben ser relativos (el log mayor, la parte que domina el tiempo), no notas de examen.
