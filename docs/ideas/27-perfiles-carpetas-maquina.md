# Idea 27: perfiles de carpetas en la misma máquina

## Problema

Hay quien usa dos identidades de agentes en el mismo equipo: las carpetas de siempre para proyectos personales y otras (con `CLAUDE_CONFIG_DIR`, `CODEX_HOME` o un segundo usuario de OpenCode) para el trabajo. AgentBoard lee un conjunto de carpetas y mezcla todo en los mismos totales, sin forma de mirar «solo trabajo» o «solo personal» sin andar cambiando variables de entorno y reiniciando.

## Propuesta

Perfiles de fuentes en Ajustes › Datos: guardar hasta tres conjuntos con nombre («Personal», «Trabajo»…) donde cada perfil elige qué carpetas de logs de cada agente se leen, detectadas automáticamente o señaladas a mano cuando el agente usa una carpeta alternativa. Un selector de perfil en la barra superior cambia el conjunto activo y todo el panel —totales, proyectos, presupuestos y avisos— pasa a contar solo ese perfil, diciéndolo siempre junto al filtro. Cada perfil tiene su propia caché o una caché con marca de perfil, para no releer todo al cambiar. Los presupuestos pueden ser por perfil si la persona quiere, y el perfil por defecto al arrancar se recuerda.

## Cómo se vería

```text
┌ Barra superior ──────────────────────────────────┐
│  Perfil: [Trabajo ▾]  Periodo: 30d  Agentes: …   │
│   Personal · Trabajo · + Nuevo perfil            │
│                                                  │
│  Ajustes › Datos › Perfiles                      │
│   Trabajo: Claude ~/.claude-work, Codex … [x]    │
│   (al cambiar, el Resumen dice «Perfil Trabajo») │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Los proveedores ya saben localizar carpetas alternativas por variables de entorno y Ajustes ya lista las «Carpetas de logs detectadas»; los perfiles solo permiten tener varios conjuntos guardados y conmutables sin reiniciar ni mezclar totales. Es la misma máquina y los mismos logs en solo lectura, sin cuentas ni nube, y encaja con el selector de filtros que ya gobierna cada apartado. No une máquinas distintas: separa contextos dentro de esta.

## Coste aproximado

L

## Riesgos

- Mezclar sin querer es el fallo grave: el perfil activo debe verse siempre en la barra y en la bandeja, y un presupuesto no debe dispararse con datos del otro perfil.
- Dos perfiles que apunten a la misma carpeta duplicarían su gasto si se sumaran; nunca se suman, se alternan, y la interfaz debe dejarlo claro al configurarlos.
- El servidor MCP debe decir qué perfil está sirviendo en `get_data_info`, o un agente citará cifras del perfil equivocado sin saberlo.
