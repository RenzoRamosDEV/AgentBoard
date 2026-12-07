# Spec Delta

## Purpose

Mantiene al día las instalaciones de AgentBoard: la app detecta las versiones nuevas publicadas, las ofrece al usuario y las instala verificadas con la firma del proyecto, y cada release publica el manifiesto que lo hace posible.

## ADDED Requirements

### Requirement: Comprobación al arrancar
Al arrancar, la ventana principal SHALL comprobar una sola vez si hay una versión más nueva publicada. El panel de la bandeja y las ejecuciones en modo desarrollo MUST NOT comprobarlo.

#### Scenario: Arranque de la ventana principal
- **WHEN** la ventana principal de una app instalada termina de cargar
- **THEN** se consulta el manifiesto de la última release

#### Scenario: Panel de la bandeja o desarrollo
- **WHEN** carga el panel de la bandeja, o la app corre en modo desarrollo
- **THEN** no se consulta ningún manifiesto

### Requirement: Aviso de versión disponible
Si hay una versión más nueva, la app SHALL mostrar un aviso discreto «Versión X disponible» con los botones «Actualizar» y «Más tarde», traducido al idioma activo. Si no la hay, no SHALL mostrar nada.

#### Scenario: Hay versión nueva
- **WHEN** la comprobación encuentra la versión 2.1.0
- **THEN** se muestra «Versión 2.1.0 disponible» con «Actualizar» y «Más tarde»

#### Scenario: Sin versión nueva
- **WHEN** la comprobación no encuentra ninguna versión más nueva
- **THEN** no se muestra ningún aviso

#### Scenario: Más tarde
- **WHEN** el usuario pulsa «Más tarde»
- **THEN** el aviso desaparece y no se descarga nada

### Requirement: Instalar la actualización
Al pulsar «Actualizar», la app SHALL descargar e instalar la actualización mostrando el progreso y, al terminar, SHALL reiniciarse con la versión nueva. Cada instalación MUST actualizarse con su mismo tipo de paquete.

#### Scenario: Actualizar
- **WHEN** el usuario pulsa «Actualizar»
- **THEN** el aviso muestra el progreso de la descarga y, al completarse la instalación, la app se reinicia

### Requirement: Fallos silenciosos
Un error de red, de descarga o de verificación de la firma MUST NOT interrumpir la app: SHALL registrarse en la consola y el aviso SHALL desaparecer o no llegar a mostrarse.

#### Scenario: Sin red al comprobar
- **WHEN** la comprobación falla por falta de red
- **THEN** se registra el error en la consola, no se muestra ningún aviso y la app sigue funcionando

#### Scenario: Falla la descarga o la firma
- **WHEN** la descarga falla o la firma del paquete no es válida
- **THEN** se registra el error en la consola, el aviso desaparece y no se reinicia la app

### Requirement: Solo paquetes firmados
La app MUST instalar únicamente paquetes cuya firma valide con la clave pública del proyecto embebida en la configuración.

#### Scenario: Paquete con firma ajena
- **WHEN** el manifiesto apunta a un paquete cuya firma no corresponde a la clave del proyecto
- **THEN** la instalación se rechaza

### Requirement: Manifiesto de la release
Cada release publicada SHALL incluir un asset `latest.json` con `version`, `pub_date`, `notes` (opcional) y `platforms`. Cada entrada de `platforms` SHALL llevar `url`, la dirección de descarga del asset con su nombre final, y `signature`, el contenido de su firma `.sig`.

#### Scenario: Release completa
- **WHEN** se publica una release con los instaladores de Windows, Linux y macOS y sus firmas
- **THEN** su `latest.json` apunta a los nombres finales `AgentBoard-App_<versión>_…` y cada firma coincide con la de su asset

### Requirement: Entradas por plataforma e instalador
El manifiesto SHALL incluir `windows-x86_64-nsis` (setup.exe), `windows-x86_64-msi` (msi), `windows-x86_64` (setup.exe por defecto), `linux-x86_64` y `linux-x86_64-appimage` (AppImage), y `darwin-aarch64`, `darwin-x86_64`, `darwin-aarch64-app` y `darwin-x86_64-app` (`.app.tar.gz` universal). Un instalador sin firma MUST NOT aparecer.

#### Scenario: Falta una firma
- **WHEN** la release tiene el `.msi` pero no su `.msi.sig`
- **THEN** `latest.json` no incluye `windows-x86_64-msi` y sí el resto de entradas firmadas

#### Scenario: Assets ajenos
- **WHEN** la release incluye los binarios sueltos del servidor MCP, `.deb`, `.rpm` o `.dmg`
- **THEN** no aparecen en `latest.json`

#### Scenario: Ningún instalador firmado
- **WHEN** la release no tiene ningún instalador actualizable con firma
- **THEN** la generación de `latest.json` falla y la release no se publica

### Requirement: Firmas válidas tras retocar un paquete
Si el pipeline modifica un paquete después de firmarlo, SHALL volver a firmarlo y reemplazar su `.sig`. Al renombrar los instaladores, SHALL renombrar sus `.sig` a `<nombre final>.sig`.

#### Scenario: AppImage arreglado
- **WHEN** el pipeline reempaqueta el AppImage para quitarle librerías
- **THEN** la `.sig` publicada corresponde al AppImage reempaquetado

#### Scenario: Renombrado
- **WHEN** se renombra `AgentBoard_2.1.0_x64-setup.exe` a `AgentBoard-App_2.1.0_windows_x64-setup.exe`
- **THEN** su firma pasa a llamarse `AgentBoard-App_2.1.0_windows_x64-setup.exe.sig`
