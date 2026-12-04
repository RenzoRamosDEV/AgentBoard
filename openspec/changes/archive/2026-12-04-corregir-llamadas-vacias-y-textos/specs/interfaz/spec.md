## ADDED Requirements

### Requirement: Aviso de datos locales
El pie del panel lateral y la cabecera de Precios SHALL indicar que los datos son locales y MUST NOT afirmar que viven solo en memoria.

#### Scenario: Pie con caché en disco
- **WHEN** «Solo memoria» está desactivado
- **THEN** el pie muestra «Todo en local»

### Requirement: Apartados traducidos
Cada nombre de grupo y de apartado del panel lateral SHALL tener traducción al inglés, portugués y francés.

#### Scenario: Precios en inglés
- **WHEN** el idioma es inglés
- **THEN** el apartado «Precios» se muestra como «Prices»
