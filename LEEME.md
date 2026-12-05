# Panel personal para X32 Rack

Primera versión de escritorio local para Windows. La interfaz se abre en el navegador, mientras un pequeño servicio Node.js envía y recibe OSC por Ethernet.

## Iniciar

1. Instala Node.js 20 o posterior si el equipo no lo tiene.
2. Ejecuta `Iniciar X32 Personal.bat`.
3. La IP `192.168.1.113` ya aparece puesta; pulsa **Conectar**. Puedes cambiarla si la mesa recibe otra dirección.

El puerto OSC predeterminado es UDP 10023. El ordenador y la mesa deben tener conectividad de red entre sí. El servicio de la interfaz escucha solo en el propio ordenador (`127.0.0.1`).

## Incluye

- 32 canales de entrada con nombre, fader, mute y solo.
- Envío y recepción OSC; mantiene `/xremote` activo y solicita el estado inicial de cada canal.
- Diseño adaptable a ventana ancha y móvil.

Los faders muestran la posición OSC normalizada, no una lectura exacta en dB. El medidor está reservado en la interfaz, pero todavía no está conectado a los paquetes de medidores de la X32.

## Limitaciones de esta primera versión

- Todavía no guarda páginas, orden ni distribución personalizada de controles.
- No se ha comprobado contra una X32 Rack física; hace falta probar la respuesta del firmware y el ajuste de red de la mesa.
- Para salir, cierra la ventana de terminal que abre el archivo `.bat`.
