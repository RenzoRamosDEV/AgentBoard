# Idea 35: borrar todos los datos locales de una vez

## Problema

Dejar AgentBoard como recién instalado —o entregar el equipo a otra persona— hoy exige cazar piezas por Ajustes: «Solo memoria» borra caché y perfil, «Reconstruir caché» borra lo conservado, GitHub se desconecta aparte y los ajustes permanecen. Nadie tiene un solo gesto que garantice «aquí no queda nada mío», y quedarse a medias es justo el fallo que no se nota hasta que otra persona abre la app y ve tu gasto.

## Propuesta

Un botón «Borrar todos mis datos…» en Ajustes › Datos, al final y en zona de peligro, que abre un diálogo con la lista exacta de lo que se borrará: caché SQLite con su historial conservado, `github-cache.json`, la caché de precios (pública, pero listada para que no quede duda), preferencias y presupuestos en `settings.json` y el token de GitHub del almacén de credenciales del sistema. Exige escribir «BORRAR» y, al confirmar, la app borra todo, olvida la cuenta y vuelve al estado de primera instalación, recordando que los logs de los agentes no se tocan (son de cada agente) y que al reabrir se releerán si la app sigue instalada. Opcional y desmarcado: también «y desregistrar el MCP» como recordatorio, sin ejecutar nada fuera de la app.

## Cómo se vería

```text
┌ Borrar todos mis datos ──────────────────────────┐
│  Se borrará, sin poder deshacer:                 │
│   • Caché e historial conservado                 │
│   • Perfil de GitHub y su token (llavero)        │
│   • Ajustes, presupuestos y perfiles             │
│  No se tocan los logs de tus agentes.            │
│  Escribe BORRAR para confirmar: [________]       │
│        [Cancelar]   [Borrar todo]                │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

El proyecto ya promete que la caché es reconstruible y borrable en cualquier momento y que el token vive en el almacén del sistema; esto reúne los borrados parciales que ya existen en un cierre completo y verificable. Vive en Datos, junto a «Solo memoria» y «Reconstruir caché», sin crear pantallas nuevas, y no envía nada a ningún sitio: borrar es la operación más local que hay. No es un panel informativo de privacidad: es la acción de salida que falta.

## Coste aproximado

S

## Riesgos

- Borrar el token del llavero y los ajustes a la vez exige orden: si algo falla a medias, la app debe decir qué quedó y cómo terminar, no declarar un borrado total que no fue.
- Con una consulta o reconstrucción en curso, los archivos pueden estar abiertos; el borrado debe esperar o delegar al cierre como ya hace «Solo memoria» en ese caso.
- La confirmación debe proteger de un clic en caliente sin convertirse en un laberinto: una escritura corta y la lista previa bastan, y «Cancelar» es el botón por defecto.
