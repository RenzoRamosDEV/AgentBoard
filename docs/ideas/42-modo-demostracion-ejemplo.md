# Idea 42: modo demostración con datos de ejemplo

## Problema

Si alguien instala AgentBoard antes de usar agentes, o en una máquina sin logs, el panel aparece vacío y no puede hacerse una idea de lo que verá cuando tenga datos. Los datos de ejemplo existen para desarrollar la interfaz en el navegador (`npm run dev`), pero no dentro de la aplicación ya instalada, que es justo donde una persona nueva decide si le sirve. Mostrar la app vacía como carta de presentación esconde el producto.

## Propuesta

Un «Modo demostración» activable desde el estado vacío y desde Ajustes, que carga el conjunto de datos sintético ya utilizado para el desarrollo —ampliado si hace falta— sin leer ningún log ni escribir en la caché real. Mientras está activo, una franja permanente dice «Demostración: datos inventados, nada es de este equipo», el vigilante no se inicia y ningún presupuesto puede disparar avisos con cifras falsas. Al salir, se vuelve exactamente a los datos reales o a la pantalla vacía anterior.

## Cómo se vería

```text
┌ Sin agentes con sesiones ────────────────────────┐
│  Cuando uses un agente, aquí verás su coste.     │
│  [Ver una demostración con datos de ejemplo]     │
│                                                  │
│  En demostración:                                │
│  ▓ DEMOSTRACIÓN · datos inventados ▓ [Salir]     │
│  Resumen, By Model, Proyectos… navegables,       │
│  pero identificados y sin avisos de presupuesto  │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

El proyecto ya mantiene datos de ejemplo fieles a las pantallas para trabajar sin el núcleo. Llevarlos a la aplicación instalada completa la bienvenida para instalaciones vacías y ayuda también a enseñar la app a otra persona sin mostrar el gasto propio. Todo ocurre localmente con datos generados, sin leer logs ajenos ni tocar la caché ni los ajustes de quien prueba.

## Coste aproximado

M

## Riesgos

- El mayor riesgo es confundir datos falsos con reales; la franja permanente y excluir avisos y bandeja son requisitos, no adornos.
- La demostración no debe crear una caché en disco ni mezclarse con «Conservar el historial»; al salir no puede quedar ningún resto.
- Los datos sintéticos deben parecerse en escala a un uso real, o enseñarán conclusiones engañosas sobre presupuestos y modelos.
