# Spec Delta

## ADDED Requirements

### Requirement: Trabajo acotado por aviso de datos
Con cada aviso de datos, la interfaz SHALL recargar solo las consultas que dependen de los logs. Las consultas de GitHub (cuenta, perfil, pull requests y detalle) y la versión de la app MUST NOT recargarse por un aviso de datos, solo al reintentar, al invalidarlas de forma explícita o al vencer su caducidad.

#### Scenario: Agente trabajando con el Resumen abierto
- **WHEN** llegan avisos de datos durante un minuto con la tarjeta de GitHub visible
- **THEN** no se repiten `github_account` ni `get_github_profile`

### Requirement: Respuestas idénticas sin repintado
Si una consulta devuelve un resultado igual al que ya tiene en caché, la caché SHALL conservar la referencia anterior y MUST NOT avisar a sus oyentes.

#### Scenario: Recarga sin cambios
- **WHEN** una consulta montada se recarga y el backend devuelve los mismos datos
- **THEN** el componente que la usa no vuelve a pintarse

### Requirement: Cálculos de presupuesto una vez por refresco
El refresco de la bandeja y de los avisos de presupuesto SHALL calcular el gasto del mes, su proyección y el gasto de hoy una sola vez por aviso de datos.

#### Scenario: Presupuesto diario y gasto de hoy en la bandeja
- **WHEN** hay presupuesto diario, la bandeja muestra el gasto de hoy y llega un aviso de datos
- **THEN** el gasto de hoy se consulta una vez, con los mismos valores que antes

### Requirement: Peticiones a GitHub en paralelo, condicionales y cacheadas
Las pull requests de varios repos y las partes del detalle de una PR SHALL pedirse en paralelo, con un número limitado de hilos y el mismo orden final. Las respuestas cacheadas con ETag MUST renovarse con `If-None-Match`. La caché de detalles MUST tener un tamaño máximo.

#### Scenario: Lista de PR con caché vigente
- **WHEN** se abre la pantalla Git con la caché de pull requests vigente
- **THEN** no se lanza un proceso `git` por cada raíz cuya configuración no cambió
