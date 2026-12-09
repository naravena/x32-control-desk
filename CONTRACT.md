# Contrato X32Transport v1 — borrador de base

## Cierre adicional — estado discreto y medidores

Snapshot.discreteCursor es string decimal u64. `events({sessionId,after})`
devuelve StateBatch: snapshot coherente hasta cursor, sessionId, cursor,
resync y eventos ordenados {sequence:string,change}. Change: control{control},
details{view} o fx{slots}; solo datos semánticos, nunca rutas OSC. Log acotado
a 256 cambios: desbordamiento exige resync explícito a snapshot, sin replay de
escrituras. IEM recibe solo cambios de sus controles; cursor global no revela
valores de otros destinos. Suscripción por sondeo serial liberada con dispose,
sin colas por cliente. WS conserva snapshots/buffers binarios latest separados.

Snapshot.meterBindings asigna target/bloque/índice/kind/label desde core.
Bloque binario propio 7: 24 niveles de salida dBFS, con Main L/R combinado por
máximo en Rust y Mono separado. UI no conoce posiciones de OSC ni combina
señales. Los envíos muestran explícitamente nivel de entrada, no nivel del envío.
Gate/comp usan GR positiva por bloques 2/3/5 y equivalentes accesibles DOM.
Identidad visual de entidad independiente del orden de claves JSON entre IPC y
bridge. Paquetes de épocas anteriores no pintan controles de la nueva sesión.

RTA backend: Snapshot.rtaSources; target analyzer/parameter source enum validado
en core. `set_rta({sessionId,active})` solo FOH, lease de 3 s que debe renovarse;
cierre/expiración deja de renovar /meters/15 y limpia bloque 6. No activa RTA
al montar/conectar. La vista RTA todavía no se ha integrado en este cierre.

`apply_preset({request})`: sessionId, target, confirmed y values por clave
semántica. Core exige confirmación, valida toda la selección antes del primer
envío y revalida cada campo en actor. Resultado {total,sent,outcome,message}:
Pending tras envío UDP, Rejected si nada salió, Unknown ante fallo parcial.
Sin transacciones, reintentos ni Undo inventado. Cambiar canal/sesión invalida
lo pendiente. La UI confirma preset y destino leído; importar nunca lo aplica.

CoreSnapshot añade identity {name,model,firmware} solo desde xinfo ,ssss válido,
y writeSupported false hasta modelo X32/M32 reconocido. Toda escritura core
revalida esa capacidad además del campo observado; modelo desconocido es solo
lectura. DEMO sigue etiquetada por Mode Rust, no por el nombre del modelo.
La proyección sintética de mensajes ahora reside en core::emulator; x32-sim
solo conoce transporte/fallos de red, no duplica rutas OSC ni reglas de mezcla.

## Cierre adicional Fase 2 — envíos y edición de tiras

`read_details({sessionId,target})` selecciona canal 1–32 o bus 1–16 y consulta
solo sus parámetros, pautados sin escribir defaults. CoreSnapshot.details
contiene target y properties (key semántica, label, kind number/integer/boolean,
minimum, maximum, unit y observed anulable). Catálogo extraído de mensajes
EQ/Gate/Dinámica existentes; no gain analógico ni phantom. `write_detail`
revalida sesión, destino seleccionado, clave de catálogo, tipo, rango y lectura
individual. Cambiar selección invalida órdenes del panel previo. Bus: seis
bandas EQ; canal: cuatro, HPF/trim/polaridad/grupos/puerta/dinámica. Unidades
normalizadas explícitas, sin duplicar conversiones en TS ni inventar curva DSP.
FOH puede seleccionar/escribir; IEM no recibe details ni puede forjar esta API.
La selección de procesado es compartida por FOH; último cambio invalida panel
anterior. UI mantiene foco y no reconstruye controles por cambio de valor.

Target send añade index 1–32 y bus 1–16; solo fader/mute, separados de mezcla
principal. Fader conserva dB/curva core; mute se traduce a on absoluto. IEM
puede observar/escribir solo sus envíos y bus asignado; los demás se filtran.
Parameter pan solo en channel, normalizado 0 izquierda / 0,5 centro / 1 derecha.
Nombres/colores editables solo con lectura conocida. La comparación de eco
numérico tolera 0,0001 para redondeo f32; nunca se confirma solo por enviar UDP.
El barrido inicial no se reinicia a mitad al renovar xremote, evitando que
catálogos largos de envíos dejen controles finales sin consultar.

## Cierre adicional Fase 1 — presets

`import_presets({text})` valida/convierte TSV legacy de 24/49/51 columnas a
presets editables con claves semánticas separadas por puntos (no rutas OSC).
Las filas originales, inválidas y nombres repetidos se conservan; duplicados
reciben sufijo, nunca sobrescriben. Importar no aplica mezcla ni guarda solo.
`save_presets` ahora añade generaciones presets-NNN.json bajo app_data_dir,
con lock create_new y rename atómico, sin sobrescribir JSON/TSV previos.
read_presets elige última generación, fallback al formato v1 inicial sin borrar.
Un lock/tmp residual por caída provoca error conservador, no borrado automático.
UI nativa permite importar/editar/exportar JSON y confirmar nueva generación;
la aplicación a canal sigue pendiente de integrar con procesado tipado.

Fase 6: preferencias visuales v1 se almacenan bajo x32.ui.preferences.v1 en
localStorage, sin credenciales ni parámetros de mezcla; rangos de presentación
validados ante datos no finitos. No hay migración destructiva de datos legacy.
Android suspende cerrando sesión; reanudar no reproduce órdenes. La compilación
Android queda pendiente del proyecto generado con SDK/NDK reales.

## Fase 5 — bridge y publicación binaria

Identificadores de sesión ahora aleatorios u64 decimal por época, también tras
reinicio del proceso; no son credenciales. Store conserva hasta 64 sesiones
retiradas para rechazar respuestas tardías tras cambiar Real/DEMO o reconectar.

Toda llamada IPC añade version:1 en argumentos; el dispatcher Tauri rechaza
ausentes/incompatibles antes de ejecutar handlers. HTTP exige
X-X32-Contract-Version:1, WebSocket subprotocolo x32-v1, también antes de efectos.

Bridge standalone solo arranca con --serve; loopback por defecto, LAN requiere
--allow-lan y --origin exacto. POST /api/pair con {code}: código efímero 5 min,
cinco intentos, uso único; cookie HttpOnly/SameSite Strict de una hora, Secure
cuando origen HTTPS. Nunca token en URL/storage/log. Roles fijados en servidor:
FOH o IEM(bus); IEM solo observa/controla fader y mute de su bus, no Main,
preamp, routing, FX, Show, conexión u otro bus. Los envíos IEM siguen pendientes.
En IEM se requiere sesión iniciada por operador local --mixer.
Origin y Host se validan; límite de cuerpo 16 KiB. No hay CORS abierto.
WebSocket /api/ws exige cookie/origen, transmite snapshots proyectados JSON
y, solo FOH, medidores binarios. Backpressure limita cada envío a 2 s y cierra.
Clientes solo envían heartbeat/control WS; escrituras van por POST autenticado,
nunca se reenvían tras reconexión. Conexión compartida: FOH explícito cambia
sesión para todos; IEM no puede hacerlo. Un emparejamiento por arranque por ahora.
CoreSnapshot.mode real/demo procede de Rust, no inferido de IP o UI.

Catálogo binario v1 implementado: bloque 1=32 niveles entradas dBFS; 2=32 GR
gate positivas dB; 3=32 GR comp positivas dB; 4=25 niveles salidas dBFS;
5=24 GR salidas positivas dB; 6=100 RTA dB (decodificado, suscripción aún no
habilitada). Floor −120 dB para cero, no NaN/Infinity. Buffers watch latest por
bloque separados del snapshot. IPC `read_meter({block})` devuelve Response raw,
no array JSON. DeskTransport.meter devuelve ArrayBuffer; cliente valida cabecera,
sesión, versión, unidad, longitud, número de muestras y valores finitos.
Canvas de entradas con equivalente meter DOM, visible a 30 FPS máximo; sin
trabajo de pintura si secuencia no cambió. Falta integrar salida/GR/RTA visible.

Dist incluye manifest/icono/safe areas, sin service worker ni caché de estado.
HTTPS/WSS confiable requerido para capacidades de contexto seguro; HTTP LAN
no se presenta como PWA completa. Safari/iOS, QR y emparejamiento multirrol
concurrente siguen pendientes. No se relajan certificados.

## 4D — lectura Show

`read_show({sessionId})` consulta manualmente showdump y fila resaltada, sin
recall. CoreSnapshot añade scenes [{index 0–99,name,notes}] y highlightedScene
anulable. Mensajes node son strings X32node estrictamente decodificados por
core, no OSC reenviado a TS. El índice resaltado no es escena activa. No se
exponen Load/Save/GoNext/snippets/cues/Undo sin contrato acreditado por firmware.

## 4C — utilidades conocidas

Target añade monitor/talkA/talkB sin índice; Parameter añade level/dim/mono/latch.
level es Float normalizado 0–1, los demás bool; mute de monitor es directo,
no inverso de mix/on. Solo combinaciones documentadas: monitor level/dim/mono/mute,
Talkback A/B level/dim/latch. Estado individual desconocido bloquea escritura.
No se expone activación Talkback ni destmap, oscilador, USB o tarjeta/DAW.
Los mismos comandos write/session/rangos del transporte existente se aplican.

## 4A — guardas sensibles, no rutas habilitadas

## 4B — FX conocido

CoreSnapshot.fx: ocho slots con slot, algorithm anulable, name, supported y
parameters ({index 1-based, label, raw anulable normalizado 0–1}). Solo FX 1–4
y algoritmos 0/5/10/13 del modelo legacy tienen catálogo flotante. Enums,
inserts, bypass y FX 5–8 no se habilitan sin evidencia. `write_fx({command})`
con FxWrite {sessionId, slot, algorithm, index, raw}: Rust revalida algoritmo
observado antes de enviar y rechaza parámetros desconocidos. Sin reintentos
ni optimismo: raw sigue siendo observado hasta eco. Un cambio de algoritmo
vacía parámetros observados. Unidades físicas del catálogo heredado aún no
expuestas; UI indica explícitamente normalizado, sin duplicar conversiones.

PreampResolution vincula physicalId, affectedChannels y routingRevision.
Confirmation añade sessionId y debe ser idéntica al volver a resolver antes
de cualquier escritura. Cambio de destino, canales afectados, revisión o
sesión invalida confirmación. RoutingCapability inicial sin firmware/preamp y
writeSupported false; ningún adaptador ofrece todavía gain/phantom/routing.
ApplyOutcome separa Observed/Pending/Unknown/Rejected; UDP no es transacción.

## Adaptador de sesión core — Fase 1

Fase 3: comandos IPC `connect({mode,endpoint})`, `disconnect`, `snapshot`,
`write({command: CoreWrite})`, `read_presets`, `save_presets({file: PresetFile})`.
Solo ventana principal local, sin plugins shell/fs/http genéricos. PresetFile
v1: presets por nombre y campos Setting, legacyRows preservadas; ubicación
inyectada desde app_data_dir. No se toca el directorio de datos legacy.
La conexión siempre cierra sesión anterior y DEMO anterior antes de abrir otra.
Error IPC de momento string español; sobre tipado de errores aún pendiente.
No se declara IPC binario completado: los medidores siguen pendientes.

Fase 2 añade `DeskTransport` (connect, disconnect, snapshot, write, dispose) para
IPC Tauri o bridge mismo origen. No hay simulación TS. El store ignora revisiones
antiguas; cambio de sesión cancela gestos/valores pendientes. Durante gesto no
se sobrescribe el input por cambios externos; al soltar se envía el último valor
absoluto y se espera observación. Los snapshots son sondeos seriales, no un
canal de eventos discretos ordenados: esa integración queda pendiente.

`CoreSnapshot`/`CoreWrite`/`Control`/`Target` y `Parameter` en el espejo TS
corresponden a los DTO serde Rust de sesión (no reemplazan todavía el sobre
de transporte). `CoreSnapshot`: sessionId string decimal efímero, revision
entera, connected, controls. Cada control incluye target discriminado por kind
(channel 1–32, aux/fxReturn/dca 1–8, bus 1–16, matrix/muteGroup 1–6, main/mono
sin índice), parameter (fader/mute/solo/name/color), observed y pending anulables.
Fader en dB finitos −90…+10; −90 es posición mínima/off, no lectura acústica.
Mute/solo booleanos absolutos, name hasta 12 caracteres, color entero 0–15.
Rust rechaza rangos, estado desconocido y sesiones antiguas. No hay preamp
físico resuelto: ganancia y +48 V no están expuestos. Reconectar renueva sesión,
vacía pendientes y solo consulta; cola de acciones 64 con rechazo explícito.
La respuesta a write significa envío aceptado, nunca aplicación observada.
Estado discreto disponible por snapshot latest; delta ordenado pendiente de
integración. Medidores: decodificador de bloques 1/2 y 15 separado; falta
suscripción/publicación latest en sesión. No es validación física.

Espejo tipado: [contract.ts](ui/src/types/contract.ts). No hay IPC ni wire JSON
implementados aún. La versión Rust vive en `x32-core`; estas estructuras
marcan la frontera de Fase 0, no acreditan funciones terminadas.

## Sobre, sesión y capacidades

Todo comando incluye `version: 1` y `requestId` (string opaco no vacío,
correlación, no credencial). `sessionId` es string opaco asignado por core al
conectar; `null` significa sin sesión. Nunca reutilizarlo al reconectar o pasar
de DEMO a Real. `channelId` es opaco, nunca una ruta OSC.
`Session` contiene `sessionId`, `mode` (`real|demo|null`), `connection`
(`disconnected|connecting|connected|unresponsive`) y `capabilities`.
Cada capacidad (`readState`, `writeMix`, `meters`, `physicalPreamp`) tiene
`pending|available|unsupported`. Todas pendientes en el shell; Rust usa flags
false. Ningún consumidor interpreta pendiente como permiso.

## Comandos y respuestas

- `connect`: `mode`, `endpoint: {host, port}|null`. En Real se requerirá host
  y puerto entero 1–65535; DEMO no usa destino real. Solo lectura al conectar.
- `disconnect|snapshot`: `sessionId` obligatorio y vigente.
- No se define escritura de mezcla todavía; no se expone una API genérica OSC.
- `request()` responde `Snapshot|TransportError`; `subscribe()` publica
  `Snapshot|Delta|TransportError` y devuelve cancelación idempotente.
  El adaptador actual devuelve `unavailable` (o `versionMismatch`), sin cola,
  red ni eventos inventados. Desconectar no necesita drenar órdenes.

`Snapshot`: `kind`, `version`, `session`, `revision`, `channels`.
`Delta`: `kind`, `version`, `sessionId`, `baseRevision`, `revision`, `channels`.
Revisiones enteras seguras no negativas, crecientes por sesión; delta exige
base igual a revisión local. Si hay salto, descartar delta y pedir snapshot,
sin repetir escrituras. Rechazar eventos de sesión vieja.
Cada canal contiene `channelId`, `faderDb: number|null`, `muted: boolean|null`
y `observation: observed|pending|unknown`. dB finitos; `null` desconocido, no
silencio. Un envío UDP no implica observado. Mínimo/off de fader y rangos por
capacidad quedan pendientes de core; no se inventa una escala en TypeScript.
No JSON con NaN/Infinity. Orden discreto separado de medidores latest-value.

Error: `kind:error`, `version`, `requestId`, `sessionId:string|null`, `code`,
`message` en español. Códigos: `versionMismatch`, `staleSession`, `unavailable`,
`invalidRequest`, `permissionDenied`. Rust validará versión, rango, sesión,
capacidad y permisos antes de cualquier efecto en los futuros adaptadores.

## Paquete de medidores propio v1 (reservado, sin productor todavía)

Nunca reenviar un blob OSC interpretándolo como f32. Core deberá decodificar
cada bloque OSC documentado, validar cantidad/unidades y emitir este paquete:

| Offset | Tipo little-endian | Contenido |
|---|---|---|
| 0 | 4 bytes ASCII | `X32M` |
| 4 | u16 | versión 1 |
| 6 | u16 | bloque semántico (catálogo pendiente, no número OSC) |
| 8 | u32 | longitud total bytes, exactamente 32 + 4 × count |
| 12 | u32 | secuencia por bloque, módulo 2^32 |
| 16 | u64 | token efímero de sesión (no credencial) |
| 24 | u16 | count, máximo 256 |
| 26 | u16 | unidad: 1 = dBFS, 2 = reducción dB, 3 = RTA dB |
| 28 | u32 | reservado, cero |
| 32 | count × f32 | valores finitos en unidad explícita |

El token se negociará con el adaptador y se asociará al `sessionId` vigente;
no se convierte un u64 a number JSON. Rechazar versión/unidad/bloque desconocidos,
longitud inválida, reservado distinto de cero, valores no finitos y token viejo.
No hay bloques habilitados ni floor de silencio definido: ambos pendientes de
documentación/capturas en Fase 1. No se envían paquetes parcialmente conocidos.
Este esquema no constituye hardware verificado.
# Ciclo de vida de RTA en UI

La vista RTA se abre explícitamente, renueva `set_rta` cada segundo mientras
está visible y solicita solo el bloque semántico 6. Cierre, suspensión o cambio
de sesión detienen la lectura; tras suspensión exige reanudar explícitamente.
Sin nueva secuencia en 2,5 s borra la imagen y los valores accesibles. Las 100
bandas se identifican por índice, sin inventar frecuencias centrales. Cambiar
fuente es una orden absoluta explícita basada en `rtaSources`/estado observado.
# Presentación física del procesado

Cada propiedad mantiene su `observed` normalizado, compatible con presets.
`physical` opcional contiene `value` (null sin observación), `minimum`, `maximum`
y `unit` (dB/Hz/ms/Q/%). `write_detail.command.physical=true` interpreta `value`
en esa unidad y core valida/convierta antes de codificar OSC. Por defecto es
false para clientes/presets anteriores. TypeScript no implementa conversiones.
No se anuncia una curva DSP exacta a partir de escalas de parámetros.
# Descubrimiento local

`discover` (IPC nativo únicamente) consulta `/xinfo` por broadcast durante un
segundo y devuelve hasta 32 `{endpoint,name,model,firmware}`. La dirección es
la del remitente UDP, no una IP anunciada dentro del payload. No conecta,
suscribe ni escribe mezcla y no altera la sesión actual. El usuario elige un
resultado y después conecta explícitamente. No se expone escaneo LAN por bridge.
# Emparejamientos simultáneos del bridge

El operador puede iniciar `--pair-iem N` (hasta 16 invitaciones adicionales).
Cada código aleatorio, temporal y de un uso fija el rol/bus en servidor; el
cliente no puede elegirlo en el JSON. FOH e IEM comparten sesión core pero
reciben proyecciones diferentes. Cinco códigos incorrectos bloquean nuevas
altas hasta reiniciar el bridge; no revocan clientes ya autenticados. Las
escrituras aceptadas se serializan en core, valores absolutos, último valor
observado prevalece; no hay sincronización cliente→cliente ni replay.
# QR de acceso

`pairing_info` devuelve `{origin,width,modules:boolean[]}` sin autenticación,
con comprobación de Host/Origin/versión. La matriz QR solo codifica el origen
público del bridge; no devuelve invitaciones ni cookies. Setup web presenta
QR y enlace equivalente accesible; el código de rol se introduce aparte.
`qrcode=0.14.1` sin features por defecto se añade únicamente para codificación
QR estándar, sin descargar servicios/imagenes ni añadir dominio a TypeScript.
# Caducidad de medidores

Core retira cada bloque tras 2,5 s sin una nueva medición (barrido de salud
cada 250 ms). Los clientes también caducan por secuencia, no por recepción
WS: retransmitir el mismo buffer no lo convierte en actual. La vista limpia
canvas y equivalentes accesibles como desconocidos una vez por caducidad.
No modifica estado discreto, gestos, ni inicia/reproduce escrituras.
# Binario IEM

Core proyecta únicamente el bus autorizado: bloque 8 = un nivel de salida
dBFS (unidad 1), bloque 9 = un GR de bus dB (unidad 2). Ambos tienen un f32 y
36 bytes totales; retienen sesión/secuencia de origen. `meterBindings` cambia
a esos bloques/índice 0. Bloque 1 sigue mostrando las 32 entradas de los envíos
del músico, etiquetadas como entrada, no como medición post-envío. No recibe
buffers de Main, matrices ni otros buses. No son bloques OSC adicionales.
# Errores de IPC y correlación

Tauri devuelve errores serializados `{code,message}` (`HostError`) con categorías
de core: versionMismatch/staleSession/unavailable/invalidRequest/permissionDenied.
El transporte añade requestId aleatorio de 128 bits, sesión solicitada y versión
al `TransportError` de presentación, encapsulado en `TransportFailure`. No infiere
permisos por mensajes. HTTP normaliza denegación 401/403 e inválido 400; conflictos
sin diagnóstico adicional permanecen unavailable, sin inventar un motivo.
Los invoke reciben requestId y HTTP lo envía en X-X32-Request-Id; no es credencial.
No usa randomUUID que exige contexto seguro: getRandomValues conserva HTTP LAN.
Una respuesta de error no produce retry ni replay de la orden.
HTTP tiene plazo de 3 s para respuesta/cuerpo; cambiar conexión o dispose aborta
peticiones locales. Abortar no deshace una orden ya aceptada: resultado puede
ser desconocido y requiere observar, nunca reenviar automáticamente.

El catálogo de procesado de canal incluye config.name (`kind:text`, máximo
12 caracteres sin controles) y config.color (entero 0–15). Se leen antes de
editar/aplicar; presets opcionales de identidad se prevalidan junto al resto.
TSV mantiene todas las columnas originales en legacyRows; bypass de banda
no acreditado no se convierte en clave activa al importar de nuevo. JSON
antiguo con claves no admitidas se rechaza antes del primer envío, sin borrarlo.
# Fin de pendientes sin eco

Control incorpora `outcome: Observed|Pending|Unknown|Rejected` (compatible con
el tipo existente ApplyOutcome). Tras 3 s sin eco coincidente, core retira el
pendiente y publica Unknown por el log ordenado; conserva el último observado,
no lo sustituye por el solicitado ni retransmite. Nueva observación real del
mismo control actualiza su estado; reconexión sigue descartando toda época.
UI distingue resultado desconocido de valor pendiente. Es recepción de estado,
no confirmación transaccional de entrega UDP ni verificación física por DEMO.
