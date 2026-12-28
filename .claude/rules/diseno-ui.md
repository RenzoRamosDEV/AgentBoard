---
paths:
  - "src/**"
  - "index.html"
  - "tray.html"
---

# Normas de diseño de la interfaz

Se aplican a cualquier cambio visual del frontend (`src/`, `index.html`, `tray.html`).
Los valores salen siempre de `src/styles/tokens.css` (decisiones D1 y D6 de
`openspec/changes/nuevo-frontend/design.md`); no se escriben colores, radios ni sombras
sueltos en los componentes.

## I. Bordes redondeados y formas

1. Usa radios distintos según el tamaño del componente: cuanto más grande el elemento,
   mayor el radio (`--radius-badge` 5 → `--radius-chip` 6 → `--radius-nav` 7 →
   `--radius-control` 8 → `--radius-group` 9 → `--radius-popover` 10 → `--radius-window` 12
   → `--radius-dialog` 14). Las tarjetas son rectas a propósito (`--radius-card: 0`).
2. Ajusta el radio de los elementos interiores al del exterior y al espaciado entre ellos:
   radio interior ≈ radio exterior − separación (p. ej. `.segmented` 9 con relleno 3 →
   `.segment` 6). Nunca un hijo más redondeado que su contenedor.
3. No hagas que todos los botones y etiquetas tengan forma de cápsula: `--radius-pill` se
   reserva para puntos, avatares e interruptores.
4. Mantén el mismo radio en todos los componentes del mismo tipo (todos los `.btn`, todos
   los `.chip`, todos los menús emergentes…).

## II. Espaciado y márgenes

5. Prioriza estos espaciados en px: **4, 8, 12, 16, 24, 32, 48** (`--space-1`, `-2`, `-3`,
   `-4`, `-6`, `-8`, `-12`). `--space-5` (20) y valores sueltos solo con motivo.
6. El espaciado dentro de un grupo debe ser menor que el espaciado entre grupos.
7. El texto no debe quedar pegado a los bordes de las tarjetas: relleno interior mínimo de
   12 px, y el mismo en todas las tarjetas equivalentes.
8. Evita los grandes espacios en blanco sin sentido: las rejillas se rellenan sin huecos a
   1024, 1280 y 1440 px de ancho.

## III. Alineación y diseño

9. Alinea estrictamente títulos, texto, iconos y botones (misma línea base, mismo borde
   izquierdo, iconos centrados en vertical con su texto).
10. Unifica el tamaño y el grosor de los iconos, y el espaciado entre letras.
11. Distingue los niveles del menú mediante sangrías.
12. No conviertas todo el contenido en tarjetas del mismo tamaño: el tamaño sigue a la
    importancia y a la cantidad de contenido.

## IV. Tipografía y jerarquía de la información

13. Cada zona debe tener un punto de atención visual claro (un único elemento dominante).
14. Evita poner todo el texto en negrita a la vez; la negrita marca lo que importa.
15. Atenúa el texto secundario (`--text-secondary`, `--text-label`, `--text-muted`), pero
    debe seguir siendo claramente legible: `--text-faint` no se usa para texto que haya
    que leer.
16. Destaca las cifras clave (`--fs-kpi`, `--fs-kpi-lg`) y unifica su alineación: números
    alineados a la derecha (`.num`) y con cifras tabulares en tablas y columnas.

## V. Color y decoración

17. No uses por defecto degradados azul-violeta ni efectos de resplandor.
18. No añadas fondos de color a todos los iconos.
19. Reduce las tarjetas dentro de tarjetas y los bordes repetidos: dentro de una tarjeta se
    separa con espaciado o con una sola línea, no con otra caja.
20. Usa sombras suaves y naturales (`--shadow-tooltip`, `--shadow-popover`,
    `--shadow-dialog`), solo en lo que flota; evita las sombras pesadas.
21. No distingas los estados solo por el color: acompáñalos de texto, icono o forma
    (los chips de estado llevan etiqueta, los errores dicen qué pasa).

## VI. Identidad del producto

22. Evita las plantillas de página todas iguales (héroe + tres tarjetas + llamada a la
    acción): AgentBoard es una herramienta de escritorio para consultar datos.
23. Decide el estilo según el uso del producto: panel denso, sobrio y de lectura rápida,
    con tema oscuro y tablas y gráficos por delante de la decoración.
24. Usa contenido real; no inventes datos ni funciones. En desarrollo, los datos de ejemplo
    salen de `src/dev/mock.ts` y deben parecer plausibles.
25. Mantén la coherencia de marca, tipografía y estilo de interacción: Geist Sans y Geist
    Mono, el acento ámbar (`--accent`) reservado para el dinero y lo activo, los colores de
    agente de `--agent-*` y los mismos controles (`.btn`, `.chip`, `.segmented`…) en todas
    las pantallas.

## Revisión antes de entregar

Revisar el código no basta para dar un cambio visual por terminado.

1. Levanta la UI en el navegador con `npm run dev` (fuera de Tauri carga los datos de
   `src/dev/mock.ts`) y abre cada pantalla afectada.
2. Haz capturas reales en tres anchos: **ordenador** (1440 × 900), **tableta** (768 × 1024)
   y **móvil** (390 × 844); añade 1024 px si el cambio toca rejillas.
3. Revisa en las capturas, uno por uno:
   - bordes redondeados
   - espaciado
   - alineación
   - puntos de atención visual
   - decoración
   - densidad de información
   - color
   - adaptación a cada pantalla
   - identidad del producto
4. Si encuentras problemas, corrígelos y vuelve a hacer las capturas para comprobarlo.
   Repite hasta que no quede ninguno.
5. Al entregar, di qué pantallas y anchos se revisaron y qué se corrigió.
