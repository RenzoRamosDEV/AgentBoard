# Spec Delta

## ADDED Requirements

### Requirement: Animaciones infinitas solo de composición
Toda animación CSS infinita de la interfaz SHALL animar únicamente `transform` y `opacity`. El pulso del punto de estado de una sesión activa MUST conservar su aspecto: punto de 8 px, anillo del color de «activo» que va de 3 px de grosor (20 % de opacidad del color) a 6 px (5 %) y vuelve, en 1,8 s con curva `ease-in-out`.

#### Scenario: Sesión activa en reposo
- **WHEN** «Hoy en directo» muestra una sesión activa y no hay interacción
- **THEN** el pulso del punto de estado no anima `box-shadow`, `filter` ni ninguna propiedad distinta de `transform` y `opacity`

#### Scenario: Mismo aspecto del pulso
- **WHEN** se compara el punto de estado activo antes y después del cambio
- **THEN** el anillo tiene 3 px en reposo y 6 px en el pico, mismo color y misma duración de 1,8 s

### Requirement: Movimiento reducido
Con la preferencia del sistema `prefers-reduced-motion: reduce`, la interfaz SHALL NOT ejecutar animaciones infinitas; el punto de estado activo MUST verse con el anillo estático de 3 px.

#### Scenario: Preferencia de movimiento reducido
- **WHEN** el sistema pide movimiento reducido y hay una sesión activa
- **THEN** el punto de estado muestra el anillo de 3 px sin animación

### Requirement: Animaciones en pausa con la ventana oculta
Mientras el documento esté oculto (ventana oculta o minimizada), toda animación CSS infinita SHALL quedar en pausa, y MUST reanudarse al volver a ser visible.

#### Scenario: Ventana minimizada
- **WHEN** la ventana se minimiza con una sesión activa
- **THEN** el pulso del punto de estado queda en pausa hasta que la ventana vuelve a ser visible

### Requirement: Texto relativo sin tics innecesarios
El texto «hace X» de la última relectura SHALL actualizarse solo cuando su valor cambia y sin volver a pintar el resto de la barra superior. Mantiene los textos actuales: «hace {n} s» por debajo de 60 s; «hace {n} min» con minutos redondeados por debajo de 60 min; «hace {n} h» con horas redondeadas a partir de ahí.

#### Scenario: Primer minuto
- **WHEN** la última relectura fue hace 59 s
- **THEN** el texto es «hace 59 s» y la siguiente actualización ocurre 1 s después, mostrando «hace 1 min»

#### Scenario: Cambio de minuto redondeado
- **WHEN** la última relectura fue hace 90 s
- **THEN** el texto es «hace 2 min» y la siguiente actualización ocurre 60 s después, mostrando «hace 3 min»

#### Scenario: Paso a horas
- **WHEN** la última relectura fue hace 59 min 29 s
- **THEN** el texto es «hace 59 min» y la siguiente actualización ocurre 1 s después, mostrando «hace 1 h»

#### Scenario: Horas
- **WHEN** la última relectura fue hace 2 h 10 min
- **THEN** el texto es «hace 2 h» y la siguiente actualización ocurre 20 min después, mostrando «hace 3 h»

### Requirement: Sin renders por temporizador con la ventana oculta
Mientras el documento esté oculto, ningún temporizador de la interfaz SHALL provocar renders; al volver a ser visible, el texto «hace X» MUST recalcularse de inmediato.

#### Scenario: Ventana oculta
- **WHEN** el documento pasa a oculto y transcurren 30 s
- **THEN** el texto «hace X» no programa ninguna actualización ni se re-renderiza

#### Scenario: Vuelta a visible
- **WHEN** el documento vuelve a ser visible tras 5 min oculto
- **THEN** el texto «hace X» muestra la antigüedad actual sin esperar al siguiente tic

### Requirement: Webviews ocultas sin pintar
En Windows, cuando una ventana de la app (principal o panel de la bandeja) se oculta o se minimiza, su webview SHALL marcarse como no visible para que su documento pase a oculto y deje de pintar; al mostrarse o restaurarse MUST volver a marcarse visible. El panel de la bandeja MUST empezar no visible hasta que se abre.

#### Scenario: Panel de la bandeja cerrado
- **WHEN** la app arranca y el panel de la bandeja no se ha abierto
- **THEN** el documento del panel está oculto y su renderer no produce fotogramas

#### Scenario: Ventana principal minimizada
- **WHEN** la ventana principal se minimiza
- **THEN** su documento pasa a oculto; al restaurarla vuelve a visible y se ve igual que antes

#### Scenario: Ventana cerrada a la bandeja
- **WHEN** se cierra la ventana principal (queda en la bandeja)
- **THEN** su documento pasa a oculto hasta que se vuelve a mostrar

### Requirement: CPU de la interfaz en reposo documentada
La auditoría de lo que repinta o recalcula en reposo y la CPU del árbol de procesos de la app (suma de todos los procesos descendientes durante 30 s sin interacción, tras 10 s de estabilización, en % del total de núcleos lógicos) SHALL quedar documentadas antes y después del cambio, con la ventana abierta en primer plano y minimizada.

#### Scenario: Tabla antes/después
- **WHEN** se consulta la documentación de rendimiento de la interfaz
- **THEN** hay una tabla con la CPU antes y después en ventana abierta y minimizada, el método de medición y la lista de sospechosos con archivo:línea, frecuencia e impacto
