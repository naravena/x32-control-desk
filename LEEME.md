# X32 Control Desk

## Migración v2 — soporte real de esta rama

Legacy sigue siendo la aplicación con mayor paridad funcional. No se ha
borrado el BAT ni se han migrado/borrado sus datos. La UI v2 no acredita aún
paridad total ni validación física.

| Plataforma | Disponible | Pendiente |
|---|---|---|
| Windows x64 | Tauri v2, Real manual/descubrimiento/DEMO Rust, mezcla/envíos/procesado/RTA/presets/FX conocidos/Monitor/Show lectura | instalación/firma, hardware, lector de pantalla y paridad avanzada |
| Web/bridge Windows x64 | Axum autenticado, dist, WS/binario, envíos IEM por bus, FOH/IEM simultáneos y QR de acceso | TLS desplegado, medidores proyectados IEM y pruebas físicas |
| iOS/Safari | Misma web vía bridge accesible | dispositivo real, contexto seguro/PWA completa, suspensión |
| Android arm64 | Proyecto generado, APK debug compilado/firmado para pruebas, permiso LAN Android 17 y guardas de suspensión | dispositivo sin PC, denegación/revocación de permiso, firma de producción |

Desde `ui`, con Bun 1.4.5 en PATH:

```powershell
bun install --frozen-lockfile
bun run desktop:dev
bun run desktop:build
```

El CLI Tauri 2.13.0 está fijado como herramienta de plataforma; Bun sigue
gestionando frontend. Dist es estático, sin backend Bun de producción.
Build manual sin repetir bundling si dist ya corresponde al mismo commit:

```powershell
cargo build --release --locked -p x32-desktop --features custom-protocol
cargo run -p x32-bridge -- --serve
```

Bridge está apagado sin `--serve`, loopback 127.0.0.1:8080 por defecto.
Introduce el código temporal mostrado al operador en Configuración; no se
guarda token en URL ni localStorage. Código de uso único, 5 minutos; cookie
de una hora. LAN exige `--listen IP:PUERTO --allow-lan --origin ORIGEN`.
`--iem-bus N --mixer IP:PUERTO` limita al músico a su bus y envíos. Añade
`--pair-iem N` por cada invitación adicional (máximo 16) para FOH/IEM simultáneos.
El QR de Setup solo abre el origen; introduce aparte el código temporal.
HTTPS/WSS necesita certificado confiable/proxy con Host preservado;
HTTP LAN no es PWA completa. No se saltan certificados.

Android: el proyecto se generó con el CLI fijado. Usa JDK 17, SDK 37.0,
build-tools 37.0.0, NDK 29.0.14206865; variables ANDROID_HOME y NDK_HOME
de tu instalación, Bun en PATH y `rustup target add aarch64-linux-android`.
Desde ui: `bun run android:build -- --ci --debug --apk --target aarch64`.
APK en `src-tauri/gen/android/app/build/outputs/apk/universal/debug/` incluye
solo arm64; «universal» es el nombre del flavor, no promete otras ABI.
Firma debug de pruebas, no producción. Android 17 solicita permiso LAN;
denegarlo no habilita escrituras ni sustituye la opción DEMO. No hay prueba
física ni garantía de segundo plano. No regeneres con android:init salvo que
vayas a reconciliar los ajustes de permisos y launcher Bun portables.
CI adjunta artefactos de prueba/checksums, no tags ni releases.

Aplicación de escritorio independiente, escrita en Rust, para manejar una mesa Behringer X32 mediante OSC/UDP. No es un producto oficial de Behringer.

## Funciones incluidas

- Canales de entrada, entradas auxiliares, retornos de efectos, buses, DCA, matriz y salidas principales.
- En buses, modo de envíos desde los 32 canales para preparar mezclas de monitores.
- Vistas de ruteo para las 16 salidas Ultranet P16, las 8 salidas XLR y las 6 salidas Aux Out, con fuente, punto de toma y polaridad.
- Faders, mute, solo y medidores OSC en las vistas de mezcla.
- Barras GR de gate y compresión en canales, y de compresión en buses, matrices y Main. La vista RTA muestra 100 bandas y permite elegir un canal, bus o Main; al cambiar de vista deja de renovar la suscripción al analizador.
- Ecualizador por canal para las 32 entradas: filtro pasa altos y cuatro bandas con tipo, frecuencia, ganancia y Q. Incluye una curva visual; arrastra los puntos para cambios rapidos y usa los controles de banda para ajustes precisos.
- EQ de seis bandas en los 16 buses, con grafico de respuesta, puntos arrastrables y controles de frecuencia, ganancia y Q para la banda seleccionada.
- Rack de FX 1-4: seleccion de fuente izquierda/derecha y parametros para Stereo Delay, Hall/Plate Reverb y Stereo Chorus. Los retornos se mezclan aparte en FX RETURNS; los slots 5-8 y otros algoritmos quedan pendientes.
- Editor de canal visible desde la barra principal: trim digital, polaridad, panorama, gate, dinamica/compresor y asignaciones a 8 DCA y 6 mute groups.
- Presets de partida para voz, coros, bombo, caja, bajo, guitarras y piano. Se aplican solo al canal elegido y nunca automaticamente; tambien puedes guardar presets propios para reutilizarlos. Ajusta cada preset escuchando la fuente en la mezcla.
- Presets locales de canal para guardar y recuperar EQ, HPF, trim, polaridad, panorama, gate, dinamica y grupos; opcionalmente incluyen nombre y color. No incluyen la fuente, los envios ni el fader.
- Botones de activacion de los seis mute groups.
- Vista **Monitor**: nivel, Dim, Mono y Mute del monitor; Talkback A/B permite ajustar nivel, atenuacion y modo fijo. La activacion del Talkback y sus destinos por bus siguen deshabilitados hasta verificar el comando de pulsacion/liberacion y el mapa de destinos en la X32 Rack.
- Vista **Escenas** en solo lectura: consulta el show manualmente y permite navegar por número, nombre y notas. La selección local no carga escenas; la app no puede confirmar qué escena está activa, solo qué fila aparece resaltada en la mesa.
- Interfaz con tema oscuro predeterminado, tema claro alternativo, bordes y roles semanticos. AccessKit habilitado; lector de pantalla y contraste aun pendientes de verificacion en Windows.
- Navegacion por mezcla y salidas; barra inferior fija con conexion, solos activos y capa actual.
- Ajustes persistentes de escala de interfaz, ancho de pista, ancho/alto de fader, alto de botones y diámetro independiente del pomo del fader. Las pistas empiezan en 120 px y el pomo en 48 px (ajustable de 20 a 64 px); se puede reducir el ancho para mostrar más canales y la pista se ensancha automáticamente si el pomo lo necesita.
- Los faders incluyen una base gris clara y un carril contrastado para que se distingan claramente del medidor incluso con brillo de pantalla alto.
- Sincronización OSC periódica.

Las vistas XLR, Aux Out y Ultranet configuran el ruteo de las salidas físicas; el nivel se controla desde el bus, matriz o canal que alimenta cada salida.

## Conexión

1. Ejecuta `Iniciar X32 Control Desk.bat`.
2. Comprueba que el PC esté en la misma red que la mesa. El PC puede conectarse por Wi-Fi si llega a la red de la X32.
3. La IP inicial es `192.168.1.113` y el puerto OSC es `10023`.
4. Pulsa **Buscar mesas** para recibir equipos que respondan al broadcast OSC, selecciona uno para copiar su IP o introduce la IP manualmente.
5. Pulsa **Conectar**.

Al conectar, la app solicita el estado de las secciones y activa la suscripción de medidores. Consultar el estado no cambia la mezcla. Al mover un fader, cambiar un envío, pulsar Mute/Solo o editar un ruteo sí se envía el cambio a la mesa. Si deja de recibir respuestas durante 5 segundos, muestra "Sin respuesta" y reintenta cada 3 segundos.

## Compilar

Requiere Rust y Cargo instalados. Desde esta carpeta:

```powershell
cargo build --manifest-path legacy/Cargo.toml --release --locked
```

El ejecutable egui se genera en `legacy\target\release\x32-control-desk.exe`.
La base v2 y sus comandos están documentados en [ARCHITECTURE.md](ARCHITECTURE.md).

## Diagnóstico OSC de solo lectura

```powershell
legacy\target\release\x32-control-desk.exe --probe 192.168.1.113
```

La prueba consulta información de la mesa y medidores durante unos segundos; no envía cambios de mezcla. Si Windows solicita permiso de red, permite la comunicación en redes privadas para recibir respuestas UDP.

## Atajos de teclado

Los atajos de mezcla solo actuan cuando no hay un campo de texto con foco:

- Flecha izquierda/derecha: seleccionar canal anterior/siguiente.
- Flecha arriba/abajo: mover el fader seleccionado; Shift reduce el paso.
- M: activar o quitar mute del canal seleccionado.
- S: activar o quitar solo.
- 1-9: cambiar de capa.
- Esc: cerrar el panel/ventana de procesado abierto.

## Ajustes de interfaz

En **Apariencia** puedes cambiar tema claro/oscuro, escala de interfaz, tamano de texto (0,85x-1,5x), reducir animaciones, ancho de pista, ancho/alto del fader, alto de botones y diametro del pomo. Los ajustes se guardan localmente.

La distribución usa el espacio visible de la ventana: el encabezado se desplaza si hace falta para conservar altura para los faders, las pestañas acortan sus etiquetas y pueden desplazarse horizontalmente, y Apariencia se abre en una ventana flotante redimensionable. No se ha comprobado todavía en todas las resoluciones ni escalas DPI de Windows.

La rueda sobre cualquier slider numérico ajusta su valor; Shift aplica paso fino y Ctrl paso amplio. Esto incluye mezcla, procesado, FX, monitor/Talkback y ajustes visuales. Los controles logarítmicos cambian proporcionalmente. El fader también admite rueda; doble clic lo restablece a 0 dB. Doble clic en panorama lo centra y doble clic en el gráfico EQ devuelve la ganancia de la banda a 0 dB. Estos gestos envían cambios a la mesa solo al usarlos directamente y solo si el control está habilitado. Faders, mute, solo y bandas EQ muestran un breve resalte azul cuando reciben un cambio originado en la mesa; la clasificación necesita comprobarse con X32 Rack real.

## Seguridad y verificacion

La app no ha sido probada con la X32 Rack real en esta ejecucion. Antes de usarla en directo, verifica la reconexion, mute groups, fader/mute/solo, EQ, panorama, envios y ruteos. Color, Monitor/Talkback, escenas, GR y RTA siguen las rutas implementadas segun la referencia OSC, pero requieren validacion en la Rack. La activacion de Talkback y sus destinos permanecen deshabilitados hasta confirmar su contrato OSC.
