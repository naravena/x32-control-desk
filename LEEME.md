# X32 Control Desk

Aplicación de escritorio independiente, escrita en Rust, para manejar una mesa Behringer X32 mediante OSC/UDP. No es un producto oficial de Behringer.

## Funciones actuales

- Vista de canales 1–16, 17–32 y vista general 1–32.
- Faders con lectura en dB y medidores de señal recibidos de la mesa.
- Controles de mute y solo por canal.
- Interfaz clara, adaptable al tamaño de la ventana y con botones grandes.
- Sincronización OSC periódica.

## Conexión

1. Ejecuta `Iniciar X32 Control Desk.bat`.
2. Comprueba que el PC esté en la misma red que la mesa. El PC puede conectarse por Wi-Fi si llega a la red de la X32.
3. La IP inicial es `192.168.1.113` y el puerto OSC es `10023`.
4. Pulsa **Conectar**.

Al conectar, la app solicita el estado de canales y activa la suscripción de medidores. Consultar el estado no cambia la mezcla. Al mover un fader o pulsar Mute/Solo sí se envía el cambio a la mesa.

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
