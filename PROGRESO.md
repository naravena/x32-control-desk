# Progreso de X32 Control Desk

## Estado general
Fase 0 hecha. `cargo build --release` finalizó sin warnings. No se conectó ni escribió a la X32. Repositorio existente; último commit al retomar: `78da26e` (`Refactoriza la aplicación en módulos`). Trabajar en commits locales, sin push.

## Plan por fases
| Fase | Estado | Plan |
|---|---|---|
| 0 | hecha | Completar la separación sin cambios funcionales: OSC, red, modelos, ajustes, tema y vistas UI. |
| 1 | hecha | Corregir envío final/reset del fader, alternancia de mute groups, estado visual de MUTE y altura/scroll de tiras. |
| 2 | hecha | Centralizar colores en Theme, añadir tema claro/oscuro, escala de texto y reducción de animaciones. |
| 3 | hecha | Añadir atajos seguros, medidores con tiempos reales/picos/clip y control global de solo. |
| 4 | bloqueada | Sustituir ventanas de procesado por panel fijo de canal con pestañas reutilizando lógica existente. |
| 5 | bloqueada | Añadir edición de nombre/color solo con formato OSC documentado; completar etiquetas compactas y presets opcionales. |
| 6 | bloqueada | Descubrir por broadcast, guardar IP, detectar pérdida de conexión/reconectar y leer modelo/firmware. |
| 7 | hecha parcialmente | Activar AccessKit, etiquetas accesibles, foco visible e interacción EQ por rueda/doble clic; revisar con lector de pantalla. |
| 8 | bloqueada | No se añadieron controles de Monitor/Talkback: faltan formatos de valores y mapa de destinos confirmados para la Rack. |
| 9 | bloqueada | No se añadió lectura de escenas: falta confirmar el formato de respuesta y cómo identificar la escena actual sin comandos de escritura. |
| 10 | bloqueada | No se activaron GR ni RTA: el bloque de medidores y su empaquetado no están confirmados con índices/escala verificables. |
| 11 | hecha parcialmente | Superficies oscuras, barra fija, roles semánticos, rueda/restablecimiento y feedback de control; cambio externo no resaltado. |

## Registro de ejecución

### Fase 7 hecha parcialmente
- Activada la característica `accesskit` de eframe 0.38, confirmada en el manifiesto local del crate. El `cargo build --release` termina correctamente.
- Fader, mute y solo personalizados reciben nombres accesibles completos; el gráfico EQ se anuncia como panel. Los widgets egui nativos conservan sus etiquetas visibles como etiquetas accesibles.
- El estado de foco de teclado usa un contorno de 2 px con el color de texto sobre acento. El recorrido Tab sigue el orden normal de creación de egui; no se ha añadido una reordenación manual.
- El EQ selecciona puntos con radio de 22 px (44 px de diámetro), permite cambiar Q con la rueda y restablece la ganancia a 0 dB con doble clic. Estas acciones envían únicamente los parámetros ya usados por el editor EQ, tras interacción directa del usuario.
- Estado/medidor conserva texto y escala, además de color; CLIP aparece escrito y se reconoce con clic. No se conectó a la mesa. Verificar con lector de pantalla Windows, recorrido Tab, contraste del foco en ambos temas, rueda/doble clic del EQ y persistencia de ajustes.

## Rutas OSC nuevas previstas y fuente
Fuente de referencia: documentación no oficial del protocolo OSC X32/M32 de Patrick-Gilles Maillot, repositorio del autor https://github.com/pmaillot/X32-Behringer y su documento de protocolo enlazado desde allí. Las rutas marcadas “por verificar” no se activarán hasta comprobar ruta, tipos y semántica.

- `/xinfo`: consulta de identificación y respuesta de la mesa; documentada por el protocolo. Uso previsto en fase 6.
- `/config/mute/[1…6]`: valores enteros 0/1; documentada por el protocolo. Lectura/alternancia de mute groups en fase 1.
- `/config/talk/enable`, `/config/talk/source`, `/config/talk/A/level`, `/config/talk/B/level`, `/config/talk/A/latch`, `/config/talk/B/latch`, `/config/talk/A/dim`, `/config/talk/B/dim`, `/config/talk/A/destmap`: aparecen en el protocolo; fase 8 requiere confirmar lectura/escritura y destino exacto por bus. `B/destmap` y mapeo de buses: por verificar; deshabilitado hasta confirmar.
- `/config/solo/level`, `/config/solo/dim`, `/config/solo/mono`, `/config/solo/mute`: aparecen en el protocolo; fase 8 requiere confirmar tipos y semántica antes de habilitar edición.
- `/meters/16`: bloque documentado para ganancias de gate/compresor con campos empaquetados; fase 10 requiere verificar índices y conversión para cada tira antes de mostrar GR.
- `/meters/15` (posible bloque RTA): por verificar. No se habilitará ni suscribirá hasta confirmar contenido, codificación y escala.
- `/-prefs/rta/source` y relacionados: prefijos/rutas extraídos de la referencia requieren confirmar ortografía y contrato OSC; no se usarán mientras estén por verificar.
- `/showdump` y `/-show/showfile/scene/[001…100]`: por verificar formato de petición/respuesta, notas y escena activa; fase 9 no tendrá controles de escritura.
- `/ch/NN/config/color` y equivalentes: por verificar formato/enum de los 16 colores y soporte por objeto. Fase 5 dejará el selector deshabilitado si no se confirma.

## Validación de hardware pendiente
No se ha hecho ninguna escritura ni prueba de conexión a la X32 en esta sesión. Las consultas de estado y cualquier control que dependa de la semántica real de firmware se indicarán por fase; usuario debe verificar en la X32 Rack real `192.168.1.113` antes de usarlo en directo.



### Fase 1 completada
- El fader ya enviaba cambios limitados durante el arrastre y el valor final al soltar; doble clic restablece el valor de 0 dB de la escala existente. Revisado y conservado.
- Los mute groups ya alternaban en la interfaz; ahora se solicitan sus estados al conectar y siguen sincronizándose por respuesta /config/mute/N (documentada; lectura pendiente de probar en la Rack).
- MUTE ya se mostraba con etiqueta constante y rojo al silenciar; conservado. La reserva fija de espacio de la tira se redujo para que el fader use más altura disponible; la cabecera continúa siendo el único scroll vertical del mezclador.
- No se conectó a la mesa real. Verificar: estado inicial de MG 1–6, alternancia de cada grupo, que el fader termina exactamente en el valor soltado y que ninguna tira requiere scroll vertical.



### Fase 2 completada
- Theme centraliza los colores de interfaz y los temas claro/oscuro; el tema oscuro es predeterminado. Las vistas ya no contienen colores RGB literales.
- Escala de texto persistente 0,85×–1,5×, con tamaño mínimo de 12 px. Contraste corregido en los roles de texto/selección y desvanecimiento de texto deshabilitado eliminado para mantener legibilidad.
- Reducir animaciones se persiste en settings.ini y ajusta nimation_time a cero. La preferencia es manual; no se consulta la configuración de accesibilidad de Windows.
- No requiere prueba de mesa. Verificar visualmente ambas apariencias y el contraste de estados deshabilitados en Windows.



### Fase 3 completada
- Atajos solo cuando egui no detecta foco de entrada de teclado; flechas seleccionan canal/mueven fader, M mute, S solo, 1–9 capa y Esc cierra el panel abierto. Se añadió borde de selección y ayuda visible.
- Barra global SOLO ACTIVO cuenta solos y ofrece quitarlos mediante acción explícita del usuario.
- Medidores visuales de al menos 10 px, escala −60/−40/−20/−10/−6/0 dB, suavizado exponencial con delta temporal, pico retenido 1,5 s y caída posterior. El clip queda retenido hasta pulsar CLIP; con animaciones reducidas queda fijo.
- Repintado periódico limitado a 30 FPS al conectar y 4 FPS desconectado para procesar eventos/estado. No se añadieron rutas OSC ni se cambió la decodificación existente.
- Compila en release, sin warnings. No probado en mesa real: escala/unidades de los bloques existentes, umbral de clip, lectura visual y estado de solo externo.



### Fase 4 bloqueada
- Las cinco vistas actuales (preamp_window, gate_window, dynamics_window, q_window, us_eq_window) están implementadas como gui::Window con lógica OSC y estados de apertura mutuamente excluyentes. Empaquetarlas con un SidePanel seguro exige separar cada cuerpo de ventana y reordenar el árbol principal de UI; no se hizo una sustitución parcial que dejara ventanas flotantes duplicadas o estados distintos.
- No se hicieron cambios de código en esta fase. Requiere una refactorización de UI dedicada; no requiere escribir OSC nuevo.



### Fase 5 bloqueada parcialmente
- Nombre: doble clic abre edición, Enter confirma, Esc cancela y el límite de 12 caracteres se conserva. En modo compacto se usa elipsis y el nombre completo aparece al pasar el ratón. Se añade franja superior de color y borde de selección.
- Color deshabilitado y lectura OSC separada eliminada. La referencia de Patrick-Gilles muestra nombre/icono/color dentro de /ch/01/config (cadena de configuración con el color codificado como texto, ejemplo YE), pero no confirma /ch/NN/config/color ni un entero; se conserva esa ruta únicamente como función marcada POR VERIFICAR, sin uso.
- Presets de canal no incluyen aún nombre/color, porque el formato de color no está verificado.
- Fuente consultada: https://sites.google.com/site/patrickmaillot/x32 (apartado de estructura OSC y ejemplos). No probado con X32 real. Debe verificarse en mesa la confirmación de nombre por Enter y el comportamiento de doble clic.



### Fase 6 bloqueada parcialmente
- Última IP guardada/cargada desde settings.ini; los cambios de mezcla siguen deshabilitados cuando online=false; se añadió banner de desconexión y se quitó el modelo/firmware fijo no verificable.
- Reconexión: tras 5 s sin respuesta se marca Sin respuesta y consulta /xinfo cada 3 s. Al volver una respuesta OSC, se vuelve a pedir el estado y medidores. /xinfo es de solo lectura y está documentada en el protocolo; no se ha probado su respuesta con la Rack real.
- Búsqueda por broadcast y nombre/modelo/firmware quedaron bloqueados: el documento consultado no establece en esta implementación el formato exacto de respuesta para extraer esos campos ni se detecta la dirección broadcast de cada adaptador. No se inventará un parser. No hay un control Buscar mesas en la UI.
- Probar en la mesa real: apagar/desconectar red, confirmar banner y bloqueo de controles; reconectar y observar repoblación; revisar que la IP persiste al reiniciar.


### Fase 8 bloqueada
- No se añadieron botones ni sliders de Monitor/Talkback. Aunque la referencia lista rutas de talkback y solo, no se verificó en esta sesión el formato de latch, niveles, destinos por bus ni lectura inicial de la X32 Rack. Un control de mantener pulsado requiere confirmar también que el comando de liberación llega de forma fiable.
- No se envió OSC ni se cambió la mezcla. Verificar con documentación de protocolo/mesa real los tipos, rangos, rutas de destino y comportamiento de liberación antes de implementar esta pestaña.
### Fase 9 bloqueada
- No se suscribió ni se consultó `/showdump` o rutas `/-show/...`: sus formatos de respuesta y semántica para número, nombre, notas y escena actual no quedaron verificados. No se añadieron comandos de carga, guardado ni borrado.
- No se envió OSC ni se cambió la mesa. Verificar el formato de volcado de escenas y la consulta de escena activa contra la referencia/firmware antes de implementar el visor.
### Fase 10 bloqueada
- No se decodificó GR del bloque `/meters/16`: aunque hay referencias a campos empaquetados, no quedó confirmado el índice exacto por canal/compresor/gate ni la escala para la X32 Rack. No se dibuja GR para evitar indicar una reducción inexistente o invertida.
- RTA no implementado ni suscrito. `/meters/15` y las rutas de selección de fuente siguen por verificar; no se conoce de forma fiable el empaquetado, número de bandas ni escala. Tampoco se añadieron comandos de suscripción.
- No se enviaron comandos OSC ni se cambió la mezcla. Verificar los bloques y su contrato con documentación de protocolo/firmware antes de habilitar estas vistas.
### Fase 11 hecha parcialmente
- Los roles danger/warning/success/selection/neutral de Theme se usan para mute/clip, solo/avisos, señal, selección/foco y estado neutro. El tema oscuro usa fondo, tarjeta y control en tres niveles; se quitaron sombras de tarjetas, paneles, ventanas y popups y se conservan bordes.
- Añadida barra inferior fija con estado en texto, solos activos con acción para quitarlos y capa actual. Se retiró el pie decorativo anterior.
- Rueda del ratón sobre fader cambia nivel: Shift = fino, Ctrl = grande; envía el valor final por la ruta existente. Doble clic del panorama lo centra. EQ admite rueda para Q y doble clic para ganancia 0 dB. Al arrastrar fader/EQ aparece el valor junto al puntero. Los botones activos mute/solo muestran borde contrastado.
- Las transiciones egui duran 120 ms y usan el ajuste Reducir animaciones existente. El resaltado breve de cambios externos queda pendiente: el flujo actual no marca el origen de cada actualización lo suficiente para separar con seguridad cambios de mesa y ediciones locales.
- El color de canal sigue bloqueado por formato OSC no verificado; por tanto, no colorea aún nombre ni curva EQ. No se conectó a la mesa. Verificar especialmente fader/pan/EQ con rueda/restablecimiento, barra de estado y ambos temas en monitor de directo.