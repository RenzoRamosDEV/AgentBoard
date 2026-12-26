# Idea 18: unir dos máquinas con un archivo agregado

## Problema

Quien programa en un sobremesa y un portátil tiene dos AgentBoard con medias verdades: cada uno ve solo sus logs, y el gasto real del mes es la suma mental de dos ventanas. Subir los datos a una nube para unirlos rompería el principio local del proyecto, así que hoy no hay forma de ver «todo mi gasto» en un solo sitio sin renunciar a la privacidad.

## Propuesta

Exportar e importar un «paquete agregado» por archivo: un JSON pequeño, pensado para llevarlo en un USB o una carpeta sincronizada por la propia persona, que contiene solo agregados diarios por agente, modelo y proyecto (coste, llamadas, sesiones y tokens por día), la etiqueta de la máquina que elija («sobremesa», «portátil») y el periodo cubierto. Sin sesiones sueltas, sin turnos y, como siempre, sin texto de prompts ni respuestas. Al importarlo en la otra máquina, un interruptor «Incluir otras máquinas» muestra el total combinado con el desglose por máquina, y los datos importados quedan marcados y se pueden quitar de un clic. Reimportar el mismo paquete no duplica: cada paquete lleva un identificador y su fecha de generación.

## Cómo se vería

```text
┌ Resumen ── periodo: 30d ── [x] Incluir otras máquinas ┐
│  Total combinado   $71,30  (esta $38,10 + 2 más)      │
│   Esta máquina  $38,10 · Sobremesa $22,40             │
│   Portátil $10,80 (paquete del 12 dic, hace 3 días)   │
│  [Exportar paquete agregado] [Importar] [Quitar]      │
│  El paquete solo lleva totales por día, sin sesiones  │
└───────────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Respeta la regla de oro —ningún dato sale de la máquina salvo que la persona mueva un archivo con sus manos— y a la vez responde a tener más de un equipo, que es lo normal con agentes en sobremesa y portátil. El paquete reutiliza los agregados diarios que la caché ya materializa, así que exportar es barato, y el combinado es una suma etiquetada por máquina, sin mezclar sesiones ni fingir que los logs remotos están aquí. No es una exportación de tabla para hojas de cálculo: es un formato propio, reimportable y sin duplicar.

## Coste aproximado

L

## Riesgos

- Los nombres de proyecto pueden revelar más de lo que la persona quiere llevar encima; la exportación debe listar qué campos van y permitir excluir proyectos del paquete.
- Dos máquinas con husos o cierres de día distintos pueden partir un día en dos; el paquete usa fecha local del origen y debe decirlo al importar.
- Un paquete viejo importado como reciente engaña sobre el total; la interfaz debe fechar siempre cada máquina («hace 3 días») y nunca presentarlo como vivo.
