# X32 Control Desk

Aplicación de escritorio independiente, escrita en Rust, para manejar una mesa Behringer X32 mediante OSC/UDP. No es un producto oficial de Behringer.

## Funciones incluidas

- Canales de entrada, entradas auxiliares, retornos de efectos, buses, DCA, matriz y salidas principales.
- En buses, modo de envíos desde los 32 canales para preparar mezclas de monitores.
- Vistas de ruteo para las 16 salidas Ultranet P16, las 8 salidas XLR y las 6 salidas Aux Out, con fuente, punto de toma y polaridad.
- Faders, mute, solo y medidores OSC en las vistas de mezcla.
- Ecualizador por canal para las 32 entradas: filtro pasa altos y cuatro bandas con tipo, frecuencia, ganancia y Q. Incluye una curva visual; arrastra los puntos para cambios rapidos y usa los controles de banda para ajustes precisos.
- EQ de seis bandas en los 16 buses, con grafico de respuesta, puntos arrastrables y controles de frecuencia, ganancia y Q para la banda seleccionada.
- Rack de FX 1-4: seleccion de fuente izquierda/derecha y parametros para Stereo Delay, Hall/Plate Reverb y Stereo Chorus. Los retornos se mezclan aparte en FX RETURNS; los slots 5-8 y otros algoritmos quedan pendientes.
- Editor de canal visible desde la barra principal: trim digital, polaridad, panorama, gate, dinamica/compresor y asignaciones a 8 DCA y 6 mute groups.
- Presets de partida para voz, coros, bombo, caja, bajo, guitarras y piano. Se aplican solo al canal elegido y nunca automaticamente; tambien puedes guardar presets propios para reutilizarlos. Ajusta cada preset escuchando la fuente en la mezcla.
- Presets locales de canal para guardar y recuperar EQ, HPF, trim, polaridad, panorama, gate, dinamica y grupos; no incluyen la fuente, los envios ni el fader.
- Botones de activacion de los seis mute groups.
- Interfaz Fluent 2 inspirada: paleta clara de alto contraste, superficies separadas, texto más legible, botones de 48 px y espaciado basado en múltiplos de 4 px.
- Navegacion agrupada por mezcla y salidas, con una breve descripcion de cada vista y atajos contextuales.
- Ajustes persistentes de escala de interfaz, ancho de pista, ancho/alto de fader, alto de botones y diámetro independiente del pomo del fader. Las pistas empiezan en 120 px y el pomo en 48 px (ajustable de 20 a 64 px); se puede reducir el ancho para mostrar más canales y la pista se ensancha automáticamente si el pomo lo necesita.
- Los faders incluyen una base gris clara y un carril contrastado para que se distingan claramente del medidor incluso con brillo de pantalla alto.
- Sincronización OSC periódica.

Las vistas XLR, Aux Out y Ultranet configuran el ruteo de las salidas físicas; el nivel se controla desde el bus, matriz o canal que alimenta cada salida.

## Conexión

1. Ejecuta `Iniciar X32 Control Desk.bat`.
2. Comprueba que el PC esté en la misma red que la mesa. El PC puede conectarse por Wi-Fi si llega a la red de la X32.
3. La IP inicial es `192.168.1.113` y el puerto OSC es `10023`.
4. Pulsa **Conectar**.

Al conectar, la app solicita el estado de las secciones y activa la suscripción de medidores. Consultar el estado no cambia la mezcla. Al mover un fader, cambiar un envío, pulsar Mute/Solo o editar un ruteo sí se envía el cambio a la mesa.

## Compilar

Requiere Rust y Cargo instalados. Desde esta carpeta:

```powershell
cargo build --release
```

El ejecutable se genera en `target\release\x32-control-desk.exe`.

## Diagnóstico OSC de solo lectura

```powershell
target\release\x32-control-desk.exe --probe 192.168.1.113
```

La prueba consulta información de la mesa y medidores durante unos segundos; no envía cambios de mezcla. Si Windows solicita permiso de red, permite la comunicación en redes privadas para recibir respuestas UDP.
