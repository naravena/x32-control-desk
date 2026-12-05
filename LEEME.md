# X32 Control Desk

Aplicaci�n de escritorio independiente, escrita en Rust, para manejar una mesa Behringer X32 mediante OSC/UDP. No es un producto oficial de Behringer.

## Funciones incluidas

- Canales de entrada, entradas auxiliares, retornos de efectos, buses, DCA, matriz y salidas principales.
- En buses, modo de env�os desde los 32 canales para preparar mezclas de monitores.
- Vistas de ruteo para las 16 salidas Ultranet P16, las 8 salidas XLR y las 6 salidas Aux Out, con fuente, punto de toma y polaridad.
- Faders, mute, solo y medidores OSC en las vistas de mezcla.
- Ajustes de ancho de pista, ancho y alto de fader y alto de botones. Se guardan en el perfil local de Windows.
- Interfaz clara, adaptable a la ventana y desplazable horizontalmente para pantallas estrechas.
- Sincronizaci�n OSC peri�dica.

Las vistas XLR, Aux Out y Ultranet configuran el ruteo de las salidas f�sicas; el nivel se controla desde el bus, matriz o canal que alimenta cada salida.

## Conexi�n

1. Ejecuta `Iniciar X32 Control Desk.bat`.
2. Comprueba que el PC est� en la misma red que la mesa. El PC puede conectarse por Wi-Fi si llega a la red de la X32.
3. La IP inicial es `192.168.1.113` y el puerto OSC es `10023`.
4. Pulsa **Conectar**.

Al conectar, la app solicita el estado de las secciones y activa la suscripci�n de medidores. Consultar el estado no cambia la mezcla. Al mover un fader, cambiar un env�o, pulsar Mute/Solo o editar un ruteo s� se env�a el cambio a la mesa.

## Compilar

Requiere Rust y Cargo instalados. Desde esta carpeta:

```powershell
cargo build --release
```

El ejecutable se genera en `target\release\x32-control-desk.exe`.

## Diagn�stico OSC de solo lectura

```powershell
target\release\x32-control-desk.exe --probe 192.168.1.113
```

La prueba consulta informaci�n de la mesa y medidores durante unos segundos; no env�a cambios de mezcla. Si Windows solicita permiso de red, permite la comunicaci�n en redes privadas para recibir respuestas UDP.

