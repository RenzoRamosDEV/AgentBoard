## ADDED Requirements

### Requirement: Registros de consumo vacíos
Un `event_msg` `token_count` cuyo último consumo no tenga ningún token de entrada, caché, salida ni razonamiento MUST NOT convertirse en una llamada.

#### Scenario: Solo el total
- **WHEN** un `token_count` trae todo el desglose a cero y `total_tokens=3210`
- **THEN** no se guarda ninguna llamada

#### Scenario: Con consumo
- **WHEN** un `token_count` trae `output_tokens=10` y el resto a cero
- **THEN** se guarda una llamada
