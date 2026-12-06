# CPU de la interfaz en reposo

Objetivo: con la ventana abierta y sin interacción, la CPU de AgentBoard en Windows debe estar cerca de 0 %. En v2.0.1 rondaba el 3–4 % de 12 núcleos, casi todo en los procesos de WebView2 (el backend Rust estaba en ~0 %).

## Auditoría

Lectura del código de `src/` (sin `src/dev/`, que solo se carga en desarrollo) y desglose por proceso de la v2.0.1 instalada (20 s en primer plano, una sesión activa): proceso GPU 4,2 s de CPU, renderer del panel de la bandeja **oculto** 2,5 s, renderer de la ventana principal 0,55 s, backend 0,06 s.

| Archivo:línea | Frecuencia | Qué repinta/recalcula | Impacto |
| --- | --- | --- | --- |
| `src-tauri/src/lib.rs` (panel creado con `.visible(false)`) y ocultar/minimizar ventanas | continuo | WebView2 solo fija `SetIsVisible` al crear la webview: el panel oculto y la ventana minimizada siguen pintando a ritmo completo y su `document.visibilityState` nunca es `hidden` | alto |
| `src/styles.css:523-524` `.status-dot.on` anima `box-shadow` en bucle | cada fotograma (~60 Hz) con una sesión activa | repintado del punto en el renderer y composición en el proceso GPU (también en el panel oculto) | alto |
| `src/components/Topbar.tsx:36` `setInterval` de 1 s en `useAgo` | 1 Hz, siempre | re-render de toda la barra superior | medio |
| `src/views/TodayLive.tsx:56` recarga de 30 s | cada 30 s, solo visible | 4 consultas y re-render de la tarjeta | bajo |
| `src/App.tsx:99`, `src/views/Pricing.tsx:179` `setTimeout` | una vez por aviso o guardado | resalte/aviso puntual | ninguno |
| `src/components/DataTable.tsx:95` `requestAnimationFrame` | solo durante scroll | filas virtuales | ninguno |
| `src/styles.css:550,552` degradados de cards y menú | estáticos | se pintan una vez | ninguno |
| `src/lib/live.ts` listeners de Tauri | solo por evento del backend | invalidación de consultas | ninguno |

## Arreglos

- Webviews de ventanas ocultas o minimizadas marcadas no visibles (`ICoreWebView2Controller::SetIsVisible`), en `src-tauri/src/visibility.rs`.
- Pulso del punto de estado con un anillo `::after` que solo anima `transform` y `opacity` (mismo aspecto); sin animación con `prefers-reduced-motion: reduce`.
- Animaciones infinitas en pausa con el documento oculto (`data-hidden` en la raíz).
- Texto «hace X» aislado en su componente y con tics solo cuando cambia el texto; ninguno con la ventana oculta.

## Medición

Script: [`medir-cpu-reposo.ps1`](medir-cpu-reposo.ps1). Suma el tiempo de CPU de `agentboard.exe` y todos sus descendientes (`msedgewebview2`) durante 30 s sin interacción tras 10 s de estabilización, en % del total de núcleos lógicos.

Condiciones (2026-12-06): Windows 11, 12 núcleos lógicos, WebView2 158, builds de release (`npm run tauri build -- --no-bundle`) de `main` (8f383ac) y de la rama, con una sesión de agente activa (punto de estado latiendo). Para aislar cada build de la instancia instalada que seguía abierta, cada una se lanzó con su propia carpeta `WEBVIEW2_USER_DATA_FOLDER` (si no, la webview se cuelga de los procesos de la instancia ya abierta). Dos rondas en orden inverso.

| Estado | Antes (main) | Después | Backend antes → después | WebView2 antes → después |
| --- | --- | --- | --- | --- |
| Ventana abierta en primer plano | 6,08 % / 5,39 % | **0,29 % / 0,24 %** | 359 → 16 ms | 19 062 → 844 ms |
| Ventana minimizada | 6,04 % / 4,72 % | **0,14 % / 0,03 %** | 312 → 0 ms | 16 672 → 94 ms |

(Rondas 1 / 2; desglose de la ronda 2, CPU en 30 s.) RAM privada del árbol tras el arranque: ~315 MB antes, ~220–265 MB después.

La v2.0.1 instalada, medida con el mismo script en su sesión habitual, daba 3,30 % en primer plano y 3,53 % minimizada: minimizar no ahorraba nada.
