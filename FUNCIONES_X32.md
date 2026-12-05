# Mapa de funciones de X32 Control Desk

Estado de la aplicacion Rust para X32 Rack. **Implementado** significa que existe interfaz y envio/lectura OSC; la comunicacion con la mesa aun debe verificarse en el equipo real.

| Area de X32-Edit | Estado en Control Desk | Alcance actual / pendiente |
|---|---|---|
| Conexion | Parcial | Conexion OSC/UDP a una mesa por IP; funciona sobre la red local cableada o Wi-Fi. Sin lista de varias mesas ni sincronizacion completa de shows PC↔mesa. |
| Trabajo offline | Parcial | Se pueden preparar controles de canal y guardar presets locales. Aun no hay editor offline completo de escenas con todos los parametros. |
| Canales: mezcla | Implementado | Fader, mute, solo, medidor; envios a buses en modo sends-on-fader; panorama. |
| Canales: procesado | Implementado | Trim digital, polaridad, gate, dinamica/compresor, HPF y EQ; curva visual orientativa con puntos arrastrables, controles de banda y presets locales del procesado de canal. |
| Canales: identidad y fuente | Parcial | Se muestra el nombre leido. Falta editar nombre, color/icono y asignar fuentes de entrada de todas las interfaces. |
| Grupos | Parcial | Asignacion de canal a 8 DCA y 6 mute groups, y botones de mute group. Falta editar grupos desde una vista de asignaciones y probar el ciclo real en la mesa. |
| Buses y monitores | Parcial | 16 masters, envios desde canales y EQ de seis bandas en cada bus con curva visual y edicion directa de bandas. Falta dinamica del bus, modo mono/estereo, panorama y otras opciones de bus. |
| Main y matrices | Parcial | Niveles y mute/solo de Main LR, Mono/C y matrices. Falta procesado detallado y asignacion completa de fuentes. |
| Efectos | Parcial | Se controlan los retornos FX 1-8 y se editan fuentes, Stereo Delay, Hall/Plate Reverb y Stereo Chorus en slots 1-4. Faltan slots 5-8, otros algoritmos, inserciones avanzadas y presets/libreria de efectos; la comunicacion debe comprobarse con la X32 Rack real. |
| Routing | Parcial | Ruteo de XLR, Aux Out y Ultranet P16. Falta routing completo de entradas, AES50, tarjeta USB/expansion, bancos y presets de routing. |
| Talkback y monitor | Pendiente | Falta controlar talkback, destino, solo/dim y funciones de escucha. Los buses permiten preparar mezclas de monitores. |
| Scenes, snippets y cue list | Pendiente | No se leen ni escriben archivos de show/scene ni se administran cues. Los presets de canal no reemplazan una scene de X32. |
| Libreria | Parcial | Presets EQ y presets locales de canal con EQ, gate, dinamica, trim, polaridad, panorama y grupos. No incluyen fuente, envios ni fader; tampoco FX o routing. |
| Medicion y RTA | Parcial | Medidores de nivel de canales/salidas. Falta gain reduction, RTA de 100 bandas y vista espectral. |
| Grabador USB / interfaz DAW | No previsto por OSC | La app no transporta audio ni configura el controlador/driver multicanal USB. La grabacion depende de la mesa, la tarjeta y el DAW. |
| Control DAW | Pendiente | Mackie Control/HUI y transporte no implementados. |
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
