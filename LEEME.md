# X32 Personalizada

Aplicación de escritorio para Windows escrita en Rust. Se comunica con la Behringer X32 Rack por OSC/UDP, puerto 10023.

## Iniciar

- Ejecuta `Iniciar X32 Personal.bat`.
- La IP predeterminada es `192.168.1.113`; pulsa **Conectar**.
- El PC debe estar en la misma red que la mesa. La X32 Rack va conectada por Ethernet al router/punto de acceso; el PC puede usar Wi-Fi.

La conexión inicia `/xremote` y pide nombres, faders, mute y solo de los 32 canales. El sondeo inicial no cambia parámetros de la mesa. Al mover un fader o pulsar Mute/Solo, sí se envía el cambio correspondiente.

## Interfaz

Ventana nativa Rust/egui. El estilo usa tarjetas translúcidas, reflejos suaves y capas oscuras como interpretación visual de Liquid Glass. No usa APIs de Apple ni necesita macOS.

## Prueba de conexión

La captura de X32 Edit muestra `X32RACK-09-C4-28`, firmware 4.13, mesa `192.168.1.113` y PC `192.168.1.11`. Una consulta OSC de solo lectura enviada desde este entorno no recibió respuesta; queda pendiente confirmar la recepción al abrir esta versión Rust en el PC donde X32 Edit aparece conectado.

## Compilar

```powershell
cargo build --release
```

El ejecutable queda en `target\release\x32-personalizada.exe`.

## Diagnóstico OSC de solo lectura

```powershell
target\release\x32-personalizada.exe --probe 192.168.1.113
```

Consulta `/info`, `/status` y el fader del canal 1 durante tres segundos. No cambia la mezcla. Si Windows pregunta, permite la comunicación en redes privadas para recibir las respuestas UDP.
