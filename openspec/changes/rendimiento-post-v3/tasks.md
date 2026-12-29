# Tasks

## 1. Interfaz

- [x] 1.1 La caché conserva la respuesta anterior si la nueva es igual (`src/lib/jsonEqual.ts`); las pasadas de Git se encadenan a la promesa de `invalidate`
- [x] 1.2 Consultas no vivas (`{ live: false, staleMs }`) para GitHub, versión de la app y resumen de Git (como mucho una vez por minuto); guardar solo el tema o el acento no invalida
- [x] 1.3 Clave estable para «Hoy en vivo», con `retryQuery` en cada tick
- [x] 1.4 Calendario de contribuciones memoizado, con etiquetas precalculadas y un manejador delegado
- [x] 1.5 Diffs del detalle de PR pintados solo al desplegarlos; `Markdown` memoizado
- [x] 1.6 Caché de `Intl.DateTimeFormat` por idioma y tipo, con salida idéntica en es/en/pt/fr
- [x] 1.7 Estado de datos (`lastUpdate`, `watchedFiles`) en un store propio; pantalla y manejadores memoizados
- [x] 1.8 Gráficos (`StackedArea`, `AreaLine`, `DualAxis`) sin recalcular trazados al pasar el ratón
- [x] 1.9 `saveLastGit` solo si cambió el resumen
- [x] 1.10 Acento del arcoíris memoizado por tono (se mantiene el ritmo de 100 ms)
- [x] 1.11 Tabla virtual repintada solo al cambiar el tramo visible; columnas estables (`src/lib/memoLast.ts`)
- [x] 1.12 Panel de la bandeja sin `nav` ni el barrel de gráficos (−13,1 kB precargados)
- [x] 1.13 Un temporizador por elemento en las barras de scroll
- [x] 1.14 Esqueleto y barra indeterminada animados con `transform`; test que lo exige en todas las hojas

## 2. Backend

- [x] 2.1 Gasto del mes, proyección y gasto de hoy en una consulta por refresco, compartida por tooltip, avisos y menú de la bandeja
- [x] 2.2 Caché del origin por raíz (invalidada por la fecha y el tamaño de `.git/config`) y lectura en paralelo de los que faltan
- [x] 2.3 Repos de PR (hasta 6) y las 4 descargas del detalle en paralelo; calendario a la vez que `/user`; avatar reutilizado si no cambia su URL
- [x] 2.4 Un único cliente `reqwest` compartido (GitHub y precios)
- [x] 2.5 El llavero solo se lee con una cuenta conectada
- [x] 2.6 `github_login_cancel` fuera de la hebra de la interfaz
- [x] 2.7 El pool de lectores entrega el primero que se libere
- [x] 2.8 Caché de PR con `Arc` y un tope de 128 entradas por mapa
- [x] 2.9 ETag en las listas de PR (de una página) y en `/user`; el detalle de PR queda sin ETag (4 endpoints paginados)
- [x] 2.10 Comparación de rutas sin reservar memoria y búsqueda del proyecto principal por clave
- [ ] 2.11 Índice en `projects(repo_root)`: aplazado a la próxima migración que suba la versión del esquema

## 3. Verificación

- [x] 3.1 `npm test`, `npm run build`, `cargo fmt --check`, `cargo clippy -D warnings` y `cargo test` en verde
- [x] 3.2 Capturas antes y después de Resumen, Gasto diario, Git y Proyectos a 1440, 768 y 390 px, iguales píxel a píxel; animaciones comparadas fotograma a fotograma
