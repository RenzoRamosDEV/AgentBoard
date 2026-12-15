# Perfiles release en Windows

Se mantiene `opt-level = 3`. Los niveles `s` y `z` redujeron el tamaño total de los ejecutables un 21,3 % y un 27,6 %. Ambos superaron el límite del 10 % de regresión en las consultas y el arranque con la caché tras el refresco. Con `s`, el tiempo hasta los datos del Resumen pasó de 207,4 a 305,6 ms en esa carga. Con `z` subió a 285,4 ms y el escaneo inicial en disco pasó de 1201,2 a 1686,0 ms.

La repetición con el orden de los perfiles rotado y una caché recién creada dio resultados más favorables para `s`. Aun así, el Resumen completo fue un 46,3 % y un 14,7 % más lento en dos de las tres comparaciones por vuelta. En la serie con refrescos, los dos perfiles tardaron más de un 10 % en entregar los datos del Resumen en cuatro de las cinco vueltas. La variación entre repeticiones impide dar por cumplido el límite con `s`.

## Método

Medición del 15 de diciembre de 2026 en Windows x64 con dos jobs de Cargo. Los tres niveles usaron el mismo árbol de fuentes y los fixtures sintéticos `50m` de `scripts/gen-fixtures.py` (397 archivos, 49 000 líneas y 107 944 registros antes del refresco). Se seleccionó cada nivel mediante `CARGO_PROFILE_RELEASE_OPT_LEVEL` y se midieron los ejecutables directamente en el directorio `perf-release` de Cargo.

```text
cargo build --release -p agentboard -p agentboard-mcp --locked
cargo build --release -p agentboard --example perf_scan --locked
cargo bench --profile release -p agentboard --bench summary_queries --no-run --locked
```

`summary_queries` usa las medianas de Criterion, con 1 s de calentamiento y 3 s de medición. En `perf_scan` se informa de la mediana de cinco vueltas por perfil, cada una con una caché en disco nueva en `--phase all --repeat 20`, seguida de `--phase warm` sobre esa caché. Los refrescos de cada vuelta añaden 20 lotes de 1000 líneas sintéticas. La repetición intercalada rotó el orden de los tres perfiles y ejecutó tres vueltas de los benchmarks seleccionados y de `--phase cold` seguido de `--phase warm`, sin refresco.

Los porcentajes se calculan respecto al nivel `3`. Las fases de arranque miden hasta obtener los datos del backend. La primera pintura y el tiempo de arranque de WebView2 quedan fuera de esta medición.

## Tamaño

| Binario (bytes) | 3 | s | z |
|---|---:|---:|---:|
| `agentboard.exe` | 14 146 560 | 10 862 592 (−23,2 %) | 9 830 400 (−30,5 %) |
| `agentboard-mcp.exe` | 6 411 776 | 5 311 488 (−17,2 %) | 5 047 808 (−21,3 %) |
| Total | 20 558 336 | 16 174 080 (−21,3 %) | 14 878 208 (−27,6 %) |

## Escaneo e ingesta

| Fase (ms) | 3 | s | z |
|---|---:|---:|---:|
| Escaneo frío en disco | 1201,2 | 1287,7 (+7,2 %) | 1686,0 (+40,4 %) |
| Refresco en vivo | 74,1 | 70,4 (−5,0 %) | 85,8 (+15,8 %) |
| Resumen completo en frío | 194,8 | 394,0 (+102,3 %) | 304,3 (+56,2 %) |
| Apertura de caché y aplicación de precios | 60,5 | 80,7 (+33,4 %) | 67,7 (+11,9 %) |
| Arranque hasta datos del Resumen | 207,4 | 305,6 (+47,3 %) | 285,4 (+37,6 %) |
| Escaneo incremental | 288,5 | 340,8 (+18,1 %) | 295,9 (+2,6 %) |

## Consultas

| `summary_queries` (ms) | 3 | s | z |
|---|---:|---:|---:|
| `summary` | 0,123 | 0,283 (+130,4 %) | 0,317 (+158,0 %) |
| `timeseries(day)` | 0,119 | 0,257 (+116,1 %) | 0,264 (+122,1 %) |
| `breakdown(project)` | 0,303 | 0,588 (+94,2 %) | 0,542 (+79,2 %) |
| `breakdown(model)` | 0,201 | 0,322 (+60,0 %) | 0,360 (+78,7 %) |
| `activity` | 11,859 | 15,652 (+32,0 %) | 15,568 (+31,3 %) |
| `resumen_completo` | 40,150 | 50,978 (+27,0 %) | 32,918 (−18,0 %) |
| `snapshot_resumen` | 5,560 | 9,759 (+75,5 %) | 7,777 (+39,9 %) |
| `snapshot_todo` | 26,267 | 48,069 (+83,0 %) | 42,686 (+62,5 %) |
| `snapshot_actividad` | 16,151 | 13,498 (−16,4 %) | 16,800 (+4,0 %) |
| `snapshot_comandos` | 2,821 | 2,805 (−0,6 %) | 3,059 (+8,4 %) |
| `snapshot_gasto_diario` | 0,645 | 0,994 (+54,1 %) | 1,218 (+88,8 %) |
| `snapshot_herramientas` | 0,557 | 0,385 (−30,8 %) | 0,471 (−15,4 %) |
| `snapshot_mcp` | 0,758 | 0,658 (−13,2 %) | 0,596 (−21,3 %) |
| `snapshot_por_agente` | 0,355 | 0,432 (+21,6 %) | 0,565 (+59,0 %) |
| `snapshot_por_modelo` | 11,313 | 10,289 (−9,1 %) | 10,670 (−5,7 %) |
| `snapshot_precios` | 0,169 | 0,229 (+35,3 %) | 0,247 (+46,3 %) |
| `snapshot_skills` | 1,269 | 1,593 (+25,5 %) | 1,537 (+21,1 %) |
| `snapshot_subagentes` | 1,220 | 1,735 (+42,2 %) | 2,562 (+110,1 %) |
| `agentes_hora_agrupado` | 0,021 | 0,024 (+16,4 %) | 0,034 (+62,9 %) |
| `agentes_hora_individual` | 0,105 | 0,201 (+91,9 %) | 0,108 (+2,5 %) |
| `agentes_model_agrupado` | 0,158 | 0,188 (+18,7 %) | 0,197 (+24,3 %) |
| `agentes_model_individual` | 0,600 | 0,595 (−0,9 %) | 0,745 (+24,1 %) |
| `agentes_tool_agrupado` | 0,329 | 0,435 (+32,4 %) | 0,377 (+14,7 %) |
| `agentes_tool_individual` | 0,610 | 0,674 (+10,6 %) | 0,732 (+20,0 %) |

## Repetición intercalada

| Mediana de tres vueltas (ms) | 3 | s | z |
|---|---:|---:|---:|
| `resumen_completo` | 35,908 | 39,240 (+9,3 %) | 41,206 (+14,8 %) |
| `snapshot_resumen` | 8,988 | 8,729 (−2,9 %) | 11,678 (+29,9 %) |
| `snapshot_todo` | 35,965 | 26,904 (−25,2 %) | 48,340 (+34,4 %) |
| Escaneo frío con caché nueva | 1529,2 | 1305,4 (−14,6 %) | 1520,2 (−0,6 %) |
| Arranque hasta datos del Resumen | 97,9 | 86,8 (−11,3 %) | 113,3 (+15,7 %) |
