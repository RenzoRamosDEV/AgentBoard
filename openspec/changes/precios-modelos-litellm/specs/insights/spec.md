# Spec Delta

## MODIFIED Requirements

### Requirement: Modelo caro en tareas sencillas
El sistema SHALL sumar el coste de los turnos de exploración y conversación cuyo modelo dominante es de gama alta (Opus o Fable) y estimar el ahorro si se hubieran hecho con `claude-sonnet-5`, en proporción al precio de entrada. El precio de entrada de cada modelo SHALL ser el materializado en `prices` (`valid_from = 0`) o, si el modelo no se ha usado y no está materializado, el del catálogo vigente. SHALL avisar con gravedad `warn` si el ahorro estimado supera 1 USD.

#### Scenario: Exploración con Opus
- **WHEN** hay 10 USD de turnos de exploración con un modelo de 5 USD/M de entrada y claude-sonnet-5 cuesta 2 USD/M
- **THEN** el aviso estima un ahorro de 6 USD

#### Scenario: Modelo de referencia sin usar
- **GIVEN** solo hay llamadas de `claude-opus-4-5` y `prices` no tiene `claude-sonnet-5`
- **WHEN** hay 10 USD de turnos de exploración con Opus y el catálogo da a `claude-sonnet-5` 2 USD/M de entrada
- **THEN** el aviso sale y estima un ahorro de 6 USD

### Requirement: Modelos sin precio
El sistema SHALL avisar (`warn`) si hay modelos sin precio en el filtro, con cuántos son y cuántas llamadas cuentan como 0 USD. Los modelos locales (origen `local`) tienen precio 0 y MUST NOT contar como modelos sin precio.

#### Scenario: Dos modelos
- **WHEN** gpt-6-luna y gemini-3.8-flash no tienen precio
- **THEN** hay un aviso «2 modelos sin precio» con enlace a Precios y presupuestos

#### Scenario: Modelo local
- **WHEN** en el filtro hay un modelo sin precio y otro local (`phi-3-gguf`)
- **THEN** el aviso dice «1 modelo sin precio» y no nombra al local
