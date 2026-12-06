# Spec Delta

## ADDED Requirements

### Requirement: Barras de scroll finas en color de acento
Toda barra de scroll de la app SHALL mostrarse como una línea de 6px de grosor (vertical y horizontal) con el thumb de esquinas redondeadas en el color de acento al 70% de opacidad, sin flechas y con carril y esquina transparentes. Al pasar el puntero, el thumb SHALL pasar al acento opaco sin cambiar de grosor. El color SHALL derivarse del token de acento, sin colores fijos.

#### Scenario: Scroll del área principal
- **GIVEN** una vista cuyo contenido excede la altura del área principal
- **WHEN** el usuario mira el borde derecho del área principal
- **THEN** ve una barra naranja de 6px, sin flechas arriba ni abajo y sin carril gris visible

#### Scenario: Hover sobre el thumb
- **GIVEN** una barra de scroll visible en el panel lateral
- **WHEN** el puntero está sobre el thumb
- **THEN** el thumb pasa al acento opaco y su grosor sigue siendo 6px

#### Scenario: Contenedor sin overflow
- **GIVEN** un contenedor con scroll automático cuyo contenido cabe entero
- **WHEN** se renderiza
- **THEN** no se muestra barra de scroll ni carril visible

#### Scenario: Motor sin pseudo-elementos de scrollbar
- **GIVEN** un motor de renderizado que no soporta `::-webkit-scrollbar`
- **WHEN** se muestra un contenedor con overflow
- **THEN** la barra se muestra fina y en color de acento sobre carril transparente
