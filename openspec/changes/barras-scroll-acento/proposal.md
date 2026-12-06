# Proposal

## Why

Las barras de scroll de AgentBoard usan el estilo nativo de Windows en WebView2: grises, anchas (~17px) y con flechas. Desentonan con la paleta Grafito, donde el acento naranja y las líneas finas definen el lenguaje visual (panel lateral, área principal, desplegables, buscador rápido).

## What Changes

- Todas las barras de scroll de la app (documento, panel lateral, área principal, listas de los desplegables, buscador rápido y cualquier contenedor con overflow) pasan a ser una línea fina de 6px en el color de acento.
- El thumb usa el acento al 70% en reposo y el acento opaco al pasar el ratón, sin ensancharse.
- El carril y la esquina son transparentes y no hay flechas.
- En motores sin soporte de los pseudo-elementos `::-webkit-scrollbar`, se usa como alternativa la barra fina estándar en color de acento.
- No cambia el layout, los anchos de paneles ni ningún otro estilo.

## Capabilities

### New Capabilities

### Modified Capabilities
- `interfaz`: se añade un requisito sobre el aspecto de las barras de scroll (finas, en color de acento, sin flechas ni carril visible).

## Impact

- `src/styles.css`: nuevo bloque global de reglas de scrollbar.
- `src/components/__tests__/styles-grafito.test.ts`: nuevas comprobaciones del bloque de scrollbar.
- Sin dependencias nuevas ni cambios en Rust/Tauri.
