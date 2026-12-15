## ADDED Requirements

### Requirement: Pantalla de Ajustes
Ajustes SHALL ser una pantalla con las secciones Apariencia, General, Datos y privacidad, Cuenta de GitHub, Presupuesto y Acerca de, y un índice que lleva a cada una. Guardar MUST conservar intactos los valores guardados que la pantalla no muestra (presupuestos por proyecto y agente, aviso al 100 % y gasto de hoy en la bandeja).

#### Scenario: Valores no mostrados
- **WHEN** hay un presupuesto del proyecto atlas-api guardado y se cambia el presupuesto mensual
- **THEN** el presupuesto de atlas-api sigue guardado sin cambios

### Requirement: Color de acento
Apariencia SHALL ofrecer 9 colores predefinidos —Naranja `#f2a33a` (por defecto), Ámbar `#e8c547`, Verde `#57c785`, Turquesa `#3cc7c0`, Azul `#5b9cf5`, Índigo `#7c86f0`, Violeta `#a77cf0`, Rosa `#ec6fb0` y Coral `#f2735e`— y un color personalizado en HEX, con «Restablecer», los derivados automáticos y una vista previa. El color elegido SHALL aplicarse al momento en toda la app y guardarse en `settings.json`.

#### Scenario: Elegir preajuste
- **WHEN** se pulsa Verde
- **THEN** toda la app pasa al verde en menos de 100 ms y el color queda guardado

#### Scenario: HEX inválido
- **WHEN** se escribe `#12345`
- **THEN** se muestra «Escribe un color en formato #RRGGBB.» y no se aplica ni guarda nada

#### Scenario: Ajuste AA visible
- **WHEN** se escribe `#3b4bd8`
- **THEN** se indica que se usa otro color más claro para llegar a AA y su contraste

### Requirement: Acento compatible con ajustes antiguos
El acento guardado MUST ser un color `#RRGGBB`; cualquier otro valor SHALL rechazarse al guardar con «color de acento no válido». Un `settings.json` sin acento SHALL leerse con `#f2a33a`. Se guarda el color elegido, no el ajustado.

#### Scenario: Archivo antiguo
- **WHEN** `settings.json` no tiene el campo del acento
- **THEN** los ajustes se leen con acento `#f2a33a` y los demás valores intactos

### Requirement: Idioma en Ajustes
General SHALL ofrecer Español, English, Português y Français. Si el idioma guardado es «sistema», SHALL aparecer seleccionado el idioma resuelto.

#### Scenario: Idioma del sistema
- **WHEN** el idioma guardado es «sistema» y el sistema está en francés
- **THEN** aparece seleccionado Français

### Requirement: Datos y privacidad en Ajustes
Datos y privacidad SHALL mostrar el modo solo en memoria, la carpeta de logs detectada de cada agente y «Reconstruir la caché» con un diálogo de confirmación que indica cuántos archivos se volverán a leer y ofrece «Cancelar» y «Reconstruir».

#### Scenario: Cancelar reconstrucción
- **WHEN** se pulsa «Reconstruir caché…» y después «Cancelar»
- **THEN** la caché no se toca

### Requirement: Presupuesto en Ajustes
Presupuesto SHALL permitir fijar o vaciar el presupuesto mensual y el diario en USD y activar «Avisar al llegar al 80%». Un valor no válido SHALL mostrar el error bajo su campo sin guardar.

#### Scenario: Vaciar presupuesto
- **WHEN** se borra el presupuesto diario y se guarda
- **THEN** no hay presupuesto diario y Gasto diario no dibuja su línea

### Requirement: Acerca de
Acerca de SHALL mostrar la versión instalada y el estado de las actualizaciones: al día, versión disponible con «Actualizar y reiniciar», o buscando.

#### Scenario: Versión disponible
- **WHEN** hay una versión nueva
- **THEN** Acerca de muestra «Versión X disponible» con «Actualizar y reiniciar»

## REMOVED Requirements

### Requirement: Presupuestos por proyecto y por agente
**Reason**: El nuevo diseño no ofrece estos presupuestos en la interfaz.
**Migration**: Los presupuestos ya guardados se conservan y siguen avisando; no se pueden crear nuevos desde la interfaz.

### Requirement: Preferencias de avisos
**Reason**: La interfaz solo ofrece el aviso al 80 %.
**Migration**: Ver «Presupuesto en Ajustes»; el aviso al 100 % y el gasto de hoy en la bandeja conservan su valor guardado.
