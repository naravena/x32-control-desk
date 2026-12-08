# Mapa de funciones de X32 Control Desk

**Las tablas históricas siguientes describen egui, no la paridad de v2.**
Consulta la sección «Migración v2 — estado de soporte» y PROGRESO.md para v2.

Estado de la aplicacion Rust para X32 Rack. **Implementado** significa que existe interfaz y envio/lectura OSC; la comunicacion con la mesa aun debe verificarse en el equipo real.

| Area de X32-Edit | Estado en Control Desk | Alcance actual / pendiente |
|---|---|---|
| Conexion | Implementado, sin verificar en mesa real | Conexion OSC/UDP a una mesa por IP, ultima IP persistente, busqueda broadcast con `/xinfo`, seleccion por IP/nombre y lectura de modelo/firmware. Estado sin respuesta y reconexion automatica. |
| Trabajo offline | Parcial | Se pueden preparar controles de canal y guardar presets locales. Aun no hay editor offline completo de escenas con todos los parametros. |
| Canales: mezcla | Implementado, sin verificar en mesa real | Fader con envio final al soltar, rueda y reset; mute, solo, medidor, envios a buses, panorama con reset y atajos de teclado. |
| Canales: procesado | Implementado, sin verificar en mesa real | Trim digital, polaridad, gate, dinamica/compresor, HPF y EQ. El EQ incluye curva orientativa, puntos arrastrables, rueda para Q, doble clic para ganancia 0 dB y presets locales. |
| Canales: identidad y fuente | Implementado, sin verificar en mesa real | Nombre editable por doble clic (maximo 12 caracteres), selector de 16 colores X32 y presentación visual por tira. Fuente de entrada no implementada. |
| Grupos | Parcial, sin verificar en mesa real | Asignacion a 8 DCA, seis mute groups con lectura/alternancia y boton global para quitar solos. Falta administrar grupos en una vista dedicada y verificarlo en Rack real. |
| Buses y monitores | Parcial | 16 masters, envios desde canales y EQ de seis bandas en cada bus con curva visual y edicion directa de bandas. Falta dinamica del bus, modo mono/estereo, panorama y otras opciones de bus. |
| Main y matrices | Parcial | Niveles y mute/solo de Main LR, Mono/C y matrices. Falta procesado detallado y asignacion completa de fuentes. |
| Efectos | Parcial | Se controlan los retornos FX 1-8 y se editan fuentes, Stereo Delay, Hall/Plate Reverb y Stereo Chorus en slots 1-4. Faltan slots 5-8, otros algoritmos, inserciones avanzadas y presets/libreria de efectos; la comunicacion debe comprobarse con la X32 Rack real. |
| Routing | Parcial | Ruteo de XLR, Aux Out y Ultranet P16. Falta routing completo de entradas, AES50, tarjeta USB/expansion, bancos y presets de routing. |
| Talkback y monitor | Parcial, sin verificar en mesa real | Monitor: nivel, Dim, Mono y Mute. Talkback A/B: nivel, atenuación y modo fijo. Los valores se leen al conectar y los controles solo se habilitan tras la lectura; escribir requiere una acción del usuario. Activación mantener/fijo y selección de destinos por bus siguen deshabilitadas hasta confirmar comando de pulsación/liberación y mapa de bits. |
| Scenes | Parcial, sin verificar en mesa real | Consulta manual de `/showdump`; muestra slots, nombres y notas en solo lectura y permite seleccionar una fila localmente. El índice de `/-show/prepos/current` se presenta solo como elemento resaltado; la escena activa no está confirmada. No hay comandos de carga, guardado ni borrado. Snippets y cue list no se muestran. |
| Libreria | Parcial | Presets EQ y presets locales de canal con EQ, gate, dinamica, trim, polaridad, panorama y grupos; opcionalmente incluyen nombre y color. No incluyen fuente, envios ni fader; tampoco FX o routing. |
| Medición y RTA | Implementado, sin verificar en mesa real | Medidores de nivel con pico retenido y CLIP. Barras de reducción gate/comp en canales y comp en buses, matrices y Main. RTA de 100 bandas con fuente seleccionable entre canales, buses y Main; la suscripción solo se renueva mientras la vista está abierta. Decodificación basada en la referencia OSC; contrastar niveles en la Rack. |
| Grabador USB / interfaz DAW | No previsto por OSC | La app no transporta audio ni configura el controlador/driver multicanal USB. La grabacion depende de la mesa, la tarjeta y el DAW. |
| Control DAW | Pendiente | Mackie Control/HUI y transporte no implementados. |
| Accesibilidad | Implementado, sin verificar en Windows | AccessKit activado, nombres accesibles para controles clave, foco visible y zona EQ ampliada; falta validar con lector de pantalla. |
| Superficie fisica X32 | Fuera de alcance actual | No reprograma encoders, botones y faders fisicos. La app tiene sus propias capas, controles y preferencias visuales. |
| Utilidades y firmware | Fuera de alcance actual | Guardar shows nativos y actualizar firmware no se hace desde esta app. |

## Nota sobre el EQ

En los canales de entrada, el protocolo X32 expone cuatro bandas de EQ parametrico y el filtro pasa altos; los buses exponen seis bandas. Por eso la vista de canal tiene cuatro bandas y la vista de bus tiene seis. La curva es una estimacion visual de los parametros de frecuencia, ganancia, Q y tipo de filtro; OSC no entrega audio para medir la respuesta real del DSP de la mesa. Los presets son puntos de partida y cada ajuste debe escucharse y adaptarse a la fuente, microfono y sala.

## Siguiente orden de implementacion

1. Verificar en una X32 Rack la lectura/escritura de EQ, gate, dinamica y grupos; corregir cualquier diferencia de firmware o protocolo.
2. Completar nombres/colores, fuente de entrada, panorama y envios como editor de canal.
3. Anadir procesado de buses/Main/Matrix y mas routing de AES50/Card.
4. Anadir FX y libreria de procesadores.
5. Investigar formato y sincronizacion de scenes/snippets/cues antes de escribir en la mesa; una carga completa puede reemplazar muchos parametros.
6. Despues, RTA, talkback, control DAW y utilidades compatibles con OSC.

## Estado de las fases 0-11

La fase 0 separa la aplicacion en modulos. Las fases 1-6, 10 y 11 están implementadas, sin validación en mesa real; fase 7 es parcial por falta de validación con lector de pantalla; fase 8 es parcial: monitor y parámetros configurables de Talkback están implementados, mientras activación y destinos permanecen deshabilitados; fase 9 es parcial con escenas en solo lectura, pero sin identificación fiable de la escena activa. El detalle de lo que falta y de las rutas por verificar está en `PROGRESO.md`.

La compilacion release termina correctamente. No se ha conectado ni probado esta version en una X32 Rack real: las funciones marcadas «sin verificar en mesa real» requieren una comprobacion antes de usarlas en directo.

Fase 11 implementada: roles de color semánticos, contraste adaptado para nombres y puntos EQ con color de canal, transiciones, barra fija, cambios externos resaltados unos 400 ms y rueda para todos los sliders numéricos. Shift afina y Ctrl amplía el paso. El reconocimiento de cambios externos correlaciona eco OSC por ruta/valor en una ventana de 750 ms; requiere validación con la mesa y puede clasificar mal respuestas cuantizadas o tardías.

En ajustes se puede cambiar entre tema oscuro/claro, reducir animaciones y modificar escala de interfaz, tamano de texto, ancho de pista, tamano del fader, boton y pomo. El selector de color usa las rutas y valores documentados en la referencia OSC; falta probarlo con una X32 Rack real. La vista Monitor expone nivel, Dim, Mono y Mute, y Talkback A/B expone nivel, atenuación y latch. La activación y los destinos por bus continúan deshabilitados hasta verificar el contrato OSC en la mesa.
# Migración v2 — estado de soporte

La lista histórica siguiente corresponde a egui, que se conserva intacto en
legacy y mediante el BAT. No significa que las fases v2 estén aceptadas.
V2 dispone de mezcla básica observada, FX flotantes conocidos 1–4, Monitor y
configuración Talkback, Show de solo lectura y bridge con permisos por bus.
EQ/Gate/Dinámica, envíos y RTA están integrados con unidades core y estado
observado; presets editables y aplicación confirmada. Pendientes: respuesta
EQ DSP exacta, routing físico/preamp resuelto, catálogo FX ampliado,
operaciones Show y utilidades no acreditadas.
No se prueba phantom, recall, oscilador ni routing sobre hardware.
Windows x64 y APK Android arm64 debug compilan; Android carece aún de prueba
en dispositivo y firma de producción. iOS requiere bridge y prueba Safari real.
Legacy conserva las funciones que aún faltan en v2.
Detalles y comandos vigentes en [LEEME.md](LEEME.md) y [PROGRESO.md](PROGRESO.md).
