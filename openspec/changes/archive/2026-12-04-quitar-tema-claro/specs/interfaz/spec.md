# Spec Delta

## ADDED Requirements

### Requirement: Agrupación del panel lateral
El panel lateral SHALL mostrar el logo de AgentBoard y los apartados agrupados bajo los encabezados *Coste*, *Trabajo* y *Herramientas*, conservando dentro de cada grupo el orden de apartados de la v0.1 (By Activity pasa a *Trabajo*), con Ajustes al pie. SHALL poder colapsarse a solo iconos y recordar ese estado.

#### Scenario: Navegar
- **WHEN** el usuario pulsa «By Model» en el grupo *Coste*
- **THEN** se abre la vista ampliada de By Model y el elemento queda marcado como activo

### Requirement: Paleta de color Grafito
La interfaz SHALL usar una única paleta neutra de grises y negros: fondo `#0f0f10`; superficies `#161618`, `#1c1c1f`, `#232326`; borde `#262629`; separador de filas `#1e1e21`; texto primario `#ededee` y secundario `#b4b4b8`; pista de barras `#232326`.

#### Scenario: Paleta de colores
- **WHEN** se muestra la ventana de AgentBoard
- **THEN** el fondo es `#0f0f10` y el texto primario `#ededee`

### Requirement: Legibilidad del texto atenuado
El texto atenuado SHALL tener un contraste de al menos 4.5:1 sobre el fondo de la ventana, partiendo de `#77777d` y oscureciéndolo lo mínimo necesario cuando no alcance ese contraste.

#### Scenario: Contraste del texto atenuado
- **WHEN** se mide el contraste del texto atenuado sobre `#0f0f10`
- **THEN** es igual o superior a 4.5:1

### Requirement: Color del borde degradado de las tarjetas
El color con el que arranca el borde degradado de las tarjetas SHALL ser naranja `#f2a33a`.

#### Scenario: Color del borde
- **WHEN** se muestra cualquier tarjeta (panel, KPI o contenedor equivalente)
- **THEN** su borde degradado arranca en naranja `#f2a33a` en la esquina superior izquierda

### Requirement: Esquinas rectas en elementos de interfaz
Las etiquetas e insignias (atajos de teclado, versión, «nuevo», etiquetas de origen y de comparación, indicador «En vivo»), las entradas de navegación y de menú, las opciones de desplegable y de buscador rápido, los campos de precio y de rango, las filas seleccionables, el anillo de foco y el interruptor (pista y pulgar) SHALL tener esquinas rectas. El logotipo y los puntos de estado y en vivo MUST seguir siendo círculos.

#### Scenario: Barra superior
- **WHEN** se muestra la barra superior con los desplegables de agentes y proyectos, el buscador con su atajo, el botón de exportar y el indicador «En vivo»
- **THEN** todos tienen esquinas rectas y el punto del indicador sigue siendo un círculo

#### Scenario: Interruptor
- **WHEN** se muestra el interruptor «Comparar con periodo anterior»
- **THEN** su pista es un rectángulo y su pulgar un cuadrado, ambos de esquinas rectas

#### Scenario: Foco con teclado
- **WHEN** el usuario enfoca un control con el teclado
- **THEN** el anillo de foco tiene esquinas rectas

### Requirement: Barra de acento del elemento activo en el panel lateral
El elemento activo del panel lateral SHALL mostrar a la izquierda una barra vertical recta de 2 px en el color de acento de tarjeta, a toda la altura del elemento, conservando su fondo gris y el texto en color primario. La barra MUST NOT desplazar el texto ni los iconos.

#### Scenario: Elemento activo
- **WHEN** el usuario está en la vista By Model
- **THEN** el elemento «By Model» muestra a su izquierda una barra naranja `#f2a33a` de 2 px y su texto e icono quedan en la misma posición que en los elementos inactivos

#### Scenario: Elemento activo con el panel plegado
- **WHEN** el panel lateral está plegado a solo iconos
- **THEN** el elemento activo conserva la barra de 2 px a la izquierda y su icono sigue centrado

## MODIFIED Requirements

### Requirement: Colores de gráficos intactos
El rediseño MUST NOT cambiar los colores de gráficos y series (agentes, actividades, modelos, paletas categóricas y series).

#### Scenario: Gasto diario por agente
- **WHEN** se muestra el gasto diario apilado por agente tras el rediseño
- **THEN** cada agente conserva el mismo color que antes del rediseño

## REMOVED Requirements

### Requirement: Panel lateral agrupado
**Reason**: El logo ya no cambia según el tema (solo existe la versión oscura), así que el requisito que describía dos versiones del logo y el escenario «Tema claro» ya no aplican.
**Migration**: Sustituido por «Agrupación del panel lateral» en ADDED Requirements, con un único logo.

### Requirement: Paleta Grafito
**Reason**: Se elimina la paleta de modo claro; ya no existen los escenarios «Modo claro» ni «Tema del sistema» porque no hay otro modo al que cambiar.
**Migration**: Sustituido por «Paleta de color Grafito» en ADDED Requirements, con una única paleta.

### Requirement: Texto atenuado legible
**Reason**: Se elimina el valor de contraste específico del modo claro (`#8a8a92`) y su escenario «Contraste en claro».
**Migration**: Sustituido por «Legibilidad del texto atenuado» en ADDED Requirements, con un único valor de contraste.

### Requirement: Color de arranque del borde de tarjeta
**Reason**: El color ya no es un «token propio de tema» con dos valores; al no existir más un tema al que cambiar, el escenario «Cambio de tema» deja de tener sentido.
**Migration**: Sustituido por «Color del borde degradado de las tarjetas» en ADDED Requirements, con un color fijo.

### Requirement: Elementos de interfaz rectos
**Reason**: Se elimina la pestaña «Tema» de Ajustes y, con ella, la miniatura de vista previa; el escenario «Miniatura de tema» deja de aplicar.
**Migration**: Sustituido por «Esquinas rectas en elementos de interfaz» en ADDED Requirements, sin la miniatura de tema.

### Requirement: Acento del elemento activo del panel lateral
**Reason**: El escenario «Elemento activo en tema claro» comprobaba el acento celeste del modo claro, que ya no existe.
**Migration**: Sustituido por «Barra de acento del elemento activo en el panel lateral» en ADDED Requirements, con el acento naranja único.
