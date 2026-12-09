# Progreso de X32 Control Desk

## Migración v2 — estado actual

Estado actual: Fase 0 completa; core/mezclador/envíos/procesado/RTA/presets, IPC Windows, bridge FOH/IEM y APK Android debug implementados y comprobados según el registro. **No hay aceptación total de v2**: curva DSP exacta y funciones avanzadas 4A–4D siguen limitadas por contratos/catálogo no acreditados; faltan verificaciones físicas, firma de producción y Safari/TLS. Legacy, BAT original, diseño y datos se conservan; simulación no acredita hardware.

| Fase v2 | Estado |
|---|---|
| 0 — Base, referencia y Bun | Completada en c2ab07e |
| 1 — Core asíncrono | Implementado: protocolo/estado/eventos, presets no destructivos, medidores y pendientes con caducidad; capturas físicas pendientes |
| 2 — Interfaz adjunta | Mezclador/envíos/procesado físico/RTA/gestos; QA Edge emulada correcta; curva DSP exacta y aceptación física pendientes |
| 3 — Tauri Windows | IPC/binario/descubrimiento implementados; GUI nativa instalada y hardware pendientes |
| 4A — Headamp/routing | Guardas implementadas; bloqueada activación por mapa de firmware/fuente física desconocido |
| 4B — FX | Parámetros flotantes conocidos FX 1–4; catálogo ampliado/5–8/inserts pendiente |
| 4C — Monitor/utilidades | Monitor y configuración Talkback; activación/destinos y utilidades no acreditadas bloqueadas |
| 4D — Show Control | Lectura manual implementada; operaciones por firmware no acreditadas bloqueadas |
| 5 — Bridge/web/iOS | Bridge autenticado, IEM con binario aislado, multicliente y QR; Safari/TLS/PWA completa pendientes |
| 6 — Android/CI | Windows/Android arm64 debug compilan; CI APK añadido; firma producción y aceptación física pendientes |

HEAD base de esta continuación: `c2ab07e`. Cierres: F1 `e542c52`, F2 `0369f77`, F3 `e77d0a2`, 4A `e483d08`, 4B `78495b7`, 4C `9d27e4d`, 4D `d4318b7`, F5 `1b3254a`; F6 `1bb266d` y presets adicionales F1 `6200360`, con push verificado. El cierre adicional F2 es el commit que contiene su entrada (consultar git log). Rama: `agents/lee-agents-md-y-el-apartado-migracio-n`.
### Autorización de continuidad (usuario, 2026-12-08)

El usuario autoriza ejecutar **todas las fases pendientes en orden**, incluidas
4A–4D como entregas independientes, comprobando, haciendo commit y push por fase
y continuando automáticamente sin aprobación intermedia. Esta autorización
sustituye las pausas de AGENTS.md y PLAN_V2.md y persiste tras interrupciones.
Conservar cambios ajenos, legacy y BAT; sin escrituras de prueba sobre hardware,
tags ni releases. Si falla push, conservar commits y continuar localmente sin
reintentar sin información nueva. Registrar verificaciones físicas, firmas y
credenciales pendientes y continuar trabajo independiente. No declarar completas
fases que solo tengan fronteras o placeholders. Siguiente acción: acreditar contratos/catálogos avanzados por firmware (4A–4D y curva DSP), sin habilitar rutas dudosas; después realizar aceptación Windows/Android/iOS con hardware y TLS/firma de prueba identificados. Presets editables, procesado/envíos, eventos, RTA y Android ya no son pendientes de preparación. No se revoca la autorización de continuidad.

Comprobaciones Fase 0: frozen install, typecheck (browser y herramientas separados),
lint, build y test UI correctos (1 prueba, 6 aserciones); error temporal de tipo
y `debugger` rechazados por las puertas y retirados. `cargo fmt --check`,
clippy workspace con warnings como errores y tests workspace correctos (2 pruebas).
Build release de egui por `legacy/Cargo.toml --locked` correcto. Blobs de todos
los módulos, manifiesto y lockfile legacy idénticos al HEAD base; referencia sin
cambios. Dev en 127.0.0.1:1420 y recursos HTTP 200; recursos de dist resueltos.
CI Windows incorpora las mismas puertas y build legacy; ejecución remota pendiente.

Excepción acreditada: Bun 1.4.5 ofrece `bun check`, pero no `bun lint`;
Oxlint 1.97.0 fijado para lint real (ver ARCHITECTURE.md). Contrato inicial v1
documentado junto con su espejo TS y paquete binario reservado, sin productor.
No se han añadido rutas OSC activas. No se han leído/escrito datos de usuario,
ejecutado la GUI ni tocado hardware. Pendientes: paridad funcional v2, pruebas
de hardware, lector de pantalla, DPI/zoom y plataformas, según fases posteriores.

### Registro v2 (los pendientes históricos resueltos se indican en la entrega posterior)

### Resumen de esta continuación — 2026-12-09

HEAD de código: `549939d`; rama original conservada, pushes verificados en cada
entrega. Commits de la continuación: `bf4d323`, `7067fc6`, `5703362`, `778ca23`,
`21b864e`, `0c4ddf1`, `b6080ba`, `d7e0007`, `d7c1199`, `87b3c6d`, `ee38fe3`,
`e7e2cfb`, `549939d`. Este registro documental no cambia el binario.
Puertas vigentes: typecheck/lint/build Bun y 10 tests/30 aserciones; fmt,
clippy workspace/all-targets con -D warnings y tests workspace correctos.
QA Edge: seis tamaños, claro/oscuro, dos punteros, doble toque, foco/scroll,
Main, controles máximos, DPI 150/200 % y orientación emulados; QR, RTA,
procesado e IEM con cookies/contextos separados. No es Safari/Windows DPI físico.
CI `48193402227` (e7e2cfb) completó UI/core/Windows/Android y adjuntó artefactos.
CI `48193982617` (549939d): UI/core/Windows/Android correctos; artefactos dist, Windows sin firma y APK debug presentes con checksums.
APK local limpio, código 549939d: 150673139 bytes,
SHA256 `8dd904987ab064297c699847f78c3ab16f27c09aad5a4ff06989089df559e130`;
firma debug verificada, min24/target37/arm64. Rehecho desde salida Android limpia
para evitar huecos de empaquetado incremental. No hay firma de producción.
Legacy/referencia/BAT original sin modificaciones; el BAT nuevo de Gradle es
solo parte del proyecto Android generado. Datos/filas y generaciones anteriores
no se sobrescriben. Ninguna prueba escribe en la mesa física.

**Límites restantes, no fases aceptadas:** fuente/medición de curva EQ DSP;
mapa físico de preamp/compartición y routing por firmware (4A); catálogo/unidades
FX ampliado, slots 5–8 e inserts (4B); liberación Talkback/destinos y utilidades
no acreditadas (4C); operaciones Show/safes/Undo por firmware (4D). Permanecen
deshabilitados, no se sustituyen con simulación. Aceptación Windows instalada,
lector de pantalla, Android Wi-Fi sin PC/permiso denegado/cambios de red y Safari
con TLS confiable requieren los dispositivos/entorno correspondientes.
Siguiente acción técnica: acreditar esas capacidades con fuente/firmware y
capturas reproducibles antes de habilitarlas; seguir la autorización vigente,
sin escrituras de prueba automáticas ni borrar legacy. Las tablas históricas
de abajo conservan sus pendientes de entonces; esta matriz es el estado actual.

**Desincronización:** UDP no confirma aplicación, ecos pueden perderse o llegar
reordenados; pendientes sin eco caducan Unknown, no se recrean tras reconectar.
Medidores sin nuevas secuencias caducan. Abortar HTTP no revierte una orden
aceptada; no se reenvía. No prometer transacciones de presets. JSON antiguo con
claves dudosas exige revisión/reimportación conservando el original. APK/CI
deben usarse por SHA; una firma debug no sustituye validación de dispositivo.

### Corrección Fase 1 — pendientes sin eco

IPC/presets `e7e2cfb`, push verificado. Un eco no coincidente podía dejar un
control pendiente indefinidamente (p. ej. cuantización/pérdida). Ahora caduca
en 3 s a resultado Unknown y conserva observado; publica el cambio ordenado,
sin reenvío. Test comprueba que mute solicitado no reemplaza el observado y
que el siguiente barrido no genera acciones/eventos duplicados.

### Cierre adicional Fase 3 — errores IPC tipados

Gestos/extremos F2 `ee38fe3`, push verificado. Errores nativos dejan de perder
categoría al convertirse en strings; core aporta Info/code y UI conserva
sesión/requestId/versión. Prueba IPC real del mock exige staleSession, no solo
un rechazo genérico. HTTP sin diagnóstico conserva unavailable; no inventa
motivos ni permisos por texto. Generación de requestId compatible con HTTP LAN.
Corregida aplicación de identidad opcional de presets: config.name/color se
leen/validan con los demás campos. Importar TSV ya no activa el bypass de banda
sin respaldo; sus columnas se conservan exactas en legacyRows. JSON anteriores
no se reescriben y sus claves desconocidas se rechazan antes de escribir; para
usarlas hay que revisarlas o reimportar el TSV conservado. Sim verifica
prevalidación, confirmación y aplicación de umbral/nombre/color juntos.

### Cierre adicional Fase 2 — doble toque y extremos

IEM binario `87b3c6d`, push verificado. Doble toque táctil a 0 dB explícito,
sin depender del dblclick sintetizado por navegador; arrastrar/cancelar no
cuenta como toque. Un segundo puntero en la misma pista no reemplaza al
activo. QA amplía a controles máximos y DPI/orientación emulados; no sustituye
Windows/Safari/tablet físicos. CI Android corregido sigue en ejecución.

### Cierre adicional Fase 5 — medidores IEM aislados

Caducidad `d7e0007` y bootstrap CI `d7c1199`, ambos con push verificado.
Core proyecta nivel/GR de un único bus a bloques binarios propios 8/9 de una
muestra. WS IEM recibe solo esos buffers y niveles de las entradas de sus
envíos, nunca salidas Main/matrices/otros buses. Metadatos asignados por core,
sin índices de mesa en TS. Prueba usa valores diferentes en cada bus para
detectar filtraciones. No se acredita como medición física.
QA Edge con contextos/cookies independientes FOH e IEM: invitación del bus 2,
32 envíos del músico por defecto, sin espacio/controles Main y un único bus
con nivel binario visible. QR/RTA/unidades físicas también pasan en ese recorrido.

### Corrección Fase 6 — bootstrap Android en CI

El job Android de `48190731285` falló antes de compilar: setup-android@v3
intenta instalar el paquete retirado `tools` por defecto. Log autenticado
confirma «Failed to find package 'tools'». Se fija CLI 15859902 y se limita
bootstrap a platform-tools; SDK/NDK explícitos permanecen. No se suprime una
puerta ni se presenta el APK local como CI correcto. Medidores corregidos en
la entrega anterior; siguiente acción verificar el nuevo job y sus artefactos.

### Corrección Fase 5 — buffers sin mediciones recientes

APK/CI F6 `b6080ba`, push verificado; nuevo job Android en ejecución. Detectado
riesgo de mostrar vivo un último buffer mientras xinfo mantiene conexión:
core caduca bloques tras 2,5 s sin medición y UI cuenta cambios de secuencia,
no retransmisiones WS. Canvas/DOM pasan a desconocido sin repintar cada frame.
No cambia mezcla ni comandos; prueba cubre retransmisión, expiración y vuelta.

### Cierre adicional Fase 6 — APK real de prueba

QR F5 `0c4ddf1` con push y CI UI/core/Windows correctos (`48189105202`).
Resuelto el bloqueo de SDK con herramientas oficiales, checksum CLI
90ae805d20434428bffcb699c290860f19bb5f66a67e6b330067e3de801fb04a.
Proyecto generado con Tauri 2.13.0; SDK 37.0/build-tools 37.0.0/NDK
29.0.14206865/JDK17, target arm64. Launcher Gradle Bun sin rutas personales;
wrapper Gradle 9.9.2 con checksum oficial. APK debug compilado: 149315071 bytes,
SHA256 f154a352afd4a96f97491f5586d7b4ace8cc625fc1f66481daa3dad3a4c6cd08.
apksigner verifica esquema v2 y aapt acredita min24/target37/arm64. No se
instaló ni conectó hardware. Permiso LAN declarado/solicitado en Android17;
INTERNET, sin permisos de almacenamiento/cámara/location ni AndroidTV.
Fuente: https://developer.android.com/privacy-and-security/local-network-permission
PNG requerido por Android convertido del ICO existente, sin rediseñar UI.
CI APK debug/arm64 reutiliza dist del mismo SHA, cachés Cargo/Gradle y checksums;
ejecución del nuevo job pendiente tras push. Firma de producción, Android sin
PC y permiso denegado/revocado requieren dispositivo. No se modifican claves,
legacy, BAT ni datos. Gradle/Tauri generan advertencias de API deprecada para
Gradle10; se conserva la combinación generada, sin ocultarlas.

### Cierre adicional Fase 5 — QR sin credenciales

Multicliente `21b864e`, push verificado. Setup web muestra QR de acceso al
origen público y enlace accesible; el operador facilita aparte el código de
un uso de su rol/bus. No hay secretos en QR/URL ni endpoint que los revele.
Dependencia Rust qrcode 0.14.1 exacta, sin features por defecto, justificada
para codificación estándar sin servicios externos ni implementación ad hoc.
Manifest/safe areas presentes; instalación y Safari reales pendientes de
HTTPS confiable y dispositivos. No se cachean comandos ni estado con SW.

### Cierre adicional Fase 5 — clientes simultáneos

Descubrimiento F3 `778ca23`, push verificado. El operador puede añadir hasta
16 invitaciones temporales `--pair-iem N`, de un uso y con rol/bus fijados en
servidor. FOH y varios IEM comparten sesión, sin escalar permisos con JSON ni
filtrar Main/otro bus. Test sim comprueba tres clientes simultáneos, proyección
y rechazo de reutilización. Cinco intentos erróneos bloquean nuevas altas,
no clientes existentes. Sin reintentos de mezcla; último valor observado manda.

### Cierre adicional Fase 3 — descubrimiento explícito

Escalas físicas F2 `5703362`, push verificado. Descubrimiento local mediante
xinfo de solo lectura y plazo/catálogo acotados, sin conexión automática ni
alterar sesión. UI nativa permite elegir endpoint y conectar aparte. Prueba
loopback verifica respuesta, cero escrituras y cancelación. No se ejecutó
broadcast contra red/hardware durante pruebas. Windows/firewall y mesas
físicas siguen pendientes; la IP manual se conserva como alternativa.

### Cierre adicional Fase 2 — escalas físicas

RTA anterior `7067fc6`, push verificado. Procesado muestra/edita unidades
físicas mediante core; presets conservan valores normalizados. Revisión Maillot
detectó bypass individual de banda heredado sin respaldo: se excluye en v2,
con duda registrada en PROTOCOLO.md; no se modifica legacy. Curva DSP exacta
no acreditada por escalas ni por la curva estimada histórica: pendiente de
fuente/medición, no se presenta una curva inventada como respuesta real.

### Cierre adicional Fase 2 — RTA visible

Entrega anterior F2 `bf4d323`, push verificado. RTA canvas + tabla accesible de
100 bandas; fuente tipada del core, sin fórmulas de mezcla ni frecuencias
inventadas. Lease renovada solo con diálogo visible; cierre/suspensión/sesión
distinta detienen y borran datos. Reanudar es explícito, sin replay de órdenes.
Datos sin nueva secuencia durante 2,5 s pasan a desconocidos. QA en DEMO por
bridge comprueba recepción, cambio de fuente y cierre; no valida hardware.
Siguiente acción: unidades/curva EQ acreditada y cierre de paridad restante.

### Cierre adicional Fase 2 — envíos y tiras

Último cierre: eventos discretos ordenados con log 256, cursor decimal u64,
snapshot coherente y resync explícito; consumidos por IPC/bridge sin coalescer
mute on/off. Prueba sim verifica ambas transiciones en orden. Presets ahora
aplican con confirmación, prevalidación completa y revalidación por campo;
resultado UDP Pending/Unknown/Rejected, sin reintentos ni transacción fingida.
Medidores/GR/Main/salidas asignados solo por core y bloque propio 7; clave UI
canónica corrige orden de propiedades JSON que impedía pintar por bridge.
Edge headless aislado: pairing y DEMO reales, niveles binarios visibles, seis
viewports (720×560,1280×720,1920×1080,3840×2160,360×780,390×844), tema claro,
dos punteros/último valor y foco/scroll correctos. Detectados y corregidos
MUTE fuera de vista y desbordamiento de elemento accesible. Esto es emulación,
no hardware, DPI físico ni Safari. Script QA reutilizable sin descargar browser.
Puertas finales: UI typecheck/lint/build, 8 tests/21 aserciones; fmt/clippy y tests workspace correctos; QA Edge repetida contra bridge recompilado. Backend RTA con lease 3 s listo e inactivo por defecto; vista pendiente siguiente.

512 envíos canal→bus separados de mezcla principal, fader/mute tipados con
guardas de estado/rango, simulador y permisos IEM por bus. UI indica siempre
destino en Envíos en fader y conserva Main separado. Pan de entrada con reset
al centro, nombres y colores editables observados. No se repite barrido inicial
a mitad al renovar heartbeat. Eco f32 con tolerancia mínima y medidores se
limpian al desconectar. Pruebas cubren último envío, Main intacto y otro bus
forjado. Procesado EQ/Gate/Dinámica visible sigue pendiente de integración;
las funciones originales permanecen en legacy, no se deshabilitan allí.
Procesado ahora integrado por catálogo core bajo demanda: EQ 4/6 bandas,
HPF, trim digital/polaridad, grupos, Gate y Dinámica. Sim, IPC, bridge FOH y
UI se actualizan juntos; tipo/rango/observación individual y destino se
revalidan. No contiene rutas nuevas inventadas ni preamp físico. Unidades
normalizadas explícitas; unidades físicas de presentación y curva DSP
acreditada siguen pendientes. IEM no recibe ni escribe procesado. Prueba de
integración verifica lectura sin defaults y rechazo tras cambiar canal.
Modelo/firmware llegan de xinfo válido; capacidad de escritura bloqueada hasta
modelo X32/M32 reconocido, revalidada para cada orden. Proyección sintética
centralizada en core; sim solo transporta e inyecta fallos. CI de Fase 6
`48124753129` completó UI/core/Windows correctamente y adjuntó dist y binarios
Windows x64 sin firma con checksums; el job Android solo informa el bloqueo,
no significa APK compilado. Los commits suplementarios aún requieren su CI.

### Cierre adicional Fase 1 — presets editables

Importador convierte los formatos TSV reales de 24/49/51 columnas a valores
editables, sin perder filas inválidas ni nombres repetidos/originales. JSON
se guarda por generaciones append-only con lock y rename, conserva archivos
anteriores y fallback del formato inicial. UI nativa importa/edita/exporta y
confirma nueva versión sin tocar mezcla. Prueba verifica originales intactos,
duplicados y lectura de última generación. Quedan aplicación de presets al
procesado y canal discreto ordenado; no se declara F1 totalmente aceptada.

### Fase 6 — cadena de plataforma y CI

CLI Tauri 2.13.0 fijado con Bun/lockfile y scripts desktop/android. Build Windows
mediante CLI correcto; custom-protocol declarado explícitamente para embebido
estático de producción. Android init --ci --skip-targets-install falla con
«Android SDK not found», sin ANDROID_HOME/NDK_HOME ni target Android instalado.
No se fabrica proyecto Android/permiso/APK sin SDK. Java 17 y adb existen, no
equivalen a SDK/NDK. Firma y prueba Android sin PC/Rack siguen bloqueadas.
Guardas móviles cierran sesión al suspender; no se promete segundo plano.
Preferencias visuales versionadas solo en localStorage, sin credenciales;
esquema separado de DOM y comprobado ante datos no finitos. Presentación no
escribe mezcla; gestos cancelados al ocultar y snapshot fresco al volver.
CI separa UI y core Linux en paralelo, Windows depende de dist del mismo SHA;
cachés Bun por SO/arquitectura/versión/lock y Cargo por toolchain/target/lock.
Builds Windows/bridge/legacy sin publicar, checksums y duración medida en CI;
no APK anunciado. Workflow remoto y artefactos reales todavía por comprobar.
Docs de plataformas actualizados, legacy/BAT y datos conservados. No tags/releases.
Puertas locales: frozen install, tipos browser/herramientas, lint, build y 7
pruebas Bun (18 aserciones) correctas; fmt/clippy workspace y todas las pruebas
Rust correctas. CLI Windows debug y build custom-protocol estático correctos.
YAML parseado con Bun; jobs y dependencia dist presentes. CI remota de F5
consultada por API GitHub en curso (herramienta conectada sin respuesta), no
se afirma éxito remoto antes de comprobarlo. Se continúa cerrando faltantes
de software independientes; las fases parciales no se declaran completas.

### Fase 5 — bridge y web

Axum standalone/embebible apagado sin --serve; loopback y LAN explícita con
Origin/Host exactos, cuerpo 16 KiB, pairing temporal de uso único, cookie
HttpOnly/SameSite Strict con caducidad; sin credenciales permanentes/URL.
FOH e IEM(bus) aplicados en servidor a órdenes y snapshots; IEM no puede Main,
otro bus, FX, Show, preamp/routing ni cambiar conexión. --mixer permite al
operador iniciar sesión antes de emparejar IEM; envíos IEM aún pendientes.
WS snapshots y binario latest FOH con timeout de backpressure; cliente no
reproduce acciones al reconectar. Misma dist, manifest/icono/safe areas; sin SW
ni caché de estado. Contexto seguro comprobado en navegador, HTTP LAN marcado
como limitado. Pairing por código, QR/multirrol concurrente pendientes.
Completada publicación latest core de medidores 1/2, IPC raw y binario WS,
validación de paquete/sesión en TS y canvas entradas visible a máximo 30 FPS.
GR/salidas/RTA visible y eventos discretos ordenados aún pendientes. Sim no
acredita hardware. Safari/iOS, bloqueo/reanudación y TLS confiable pendientes
de entorno real; no certificados autofirmados aceptados silenciosamente.
Siguiente: Fase 6 y cierre de dependencias comprobables.

### Fase 4D — Show de solo lectura

Parser de escenas extraído del módulo real, X32node procesado solo en core,
consulta manual por sesión y datos de escenas/fila resaltada separados de
escena activa desconocida. Sim sintético, IPC, contrato y UI actualizados.
Load/Save/Go Next/snippets/cues/safes/Undo no habilitados: falta contrato por
firmware para operaciones sensibles; no se sustituye Undo con restauración.
Siguiente: Fase 5, bridge seguro y web, conservando límites explícitos.

### Fase 4C — Monitor y configuración Talkback

Core/sim/contrato/transporte/UI comparten controles observados individuales
Monitor level/dim/mono/mute y Talkback A/B level/dim/latch, con rangos/tipos
validados sin comandos OSC genéricos. Controles de utilidad quedan deshabilitados
al perder sesión. Activación mantener/fijo y destinos Talkback no expuestos:
contrato de liberación segura/destmap no acreditado. Oscilador/USB/tarjeta
requieren documentación/firmware; no se inventa driver ni DAW. Legacy intacto.
Siguiente: 4D, lectura de Show sin recalls dudosos.

### Fase 1 — sesión asíncrona y protocolo

Extraídos modelo y funciones puras EQ/Gate/Dinámica/FX desde legacy sin tocarlo.
Codec OSC estricto multargumento/blobs, estado de controles indexado, comandos
absolutos y rechazo de desconocidos/rangos/sesión. Tokio select/cancelación,
cola 64, lectura inicial pautada, heartbeat xremote, renovación de sesión y
limpieza sin replay. Sim loopback efímero con pérdida/duplicados/reordenación.
CLI probe solo lectura, captura explícita create_new. JSON de presets v1 y
archivo TSV preservado sin pérdida con rutas inyectadas y destino nuevo atómico.
Decodificación medidores 1/2 y RTA 15 y paquete propio finito; publicación
latest y eventos discretos ordenados aún pendientes de integración, no simulados.
La importación conserva todas las filas TSV pero falta convertirlas a presets
editables; no se declara paridad de presets. Curvas de fader y paquetes inválidos,
MG, último canal, desconexión/sesión vieja y CLI-sim cubiertos por pruebas.
Hardware/capturas reales ausentes. Sin rutas nuevas activas ni preamp físico.
Puertas UI y Rust correctas; clippy autocorrección requirió corrección manual
de as_chunks y fue validado de nuevo. Continúa Fase 2 con límites explícitos;
la Fase 1 no se marca totalmente aceptada por integración pendiente.

### Fase 2 — presentación y gestos

Navegación española, transporte único IPC/bridge (sin fórmulas ni simulador TS),
store con revisión, tiras derivadas del catálogo core, Main separado y MG,
faders accesibles nativos, mute/solo absolutos sobre observado, captura por
pointer ID y reconciliación sin sobrescribir un gesto. Throttle 33 ms,
una escritura en vuelo y último valor garantizado; cancelación descarta cola.
Apariencia modal no desplaza mezcla. No se repinta DOM por snapshot ordinario.
Pruebas Bun: 4 correctas (9 aserciones), tipos/lint/build correctos. Rust no
cambia: se conservan puertas correctas de Fase 1. Referencia intacta.
Pendientes: comparativa visual multipantalla/DPI, dos punteros en navegador,
doble toque, envíos, medidores canvas, curva EQ y vistas avanzadas. No se
presentan pantallas pendientes como funcionales ni DEMO como conectada sin core.
Siguiente: Fase 3, conexión IPC para probar el mezclador contra core/sim.

### Fase 3 — host Windows

Tauri v2 en workspace, lib móvil y ejecutable Windows, capabilities locales
mínimas, CSP y comandos Bun/devUrl/frontendDist. Host no contiene dominio;
conecta/desconecta Real o sim loopback DEMO cerrando sesión anterior. Presets
usan app_data_dir inyectado; no migración automática ni acceso a datos legacy.
Build Windows correcto; icono local mínimo requerido por tauri-build.
Nuevo puerto UDP en cada reconexión para aislar respuestas de época anterior.
Prueba IPC mock: iniciar DEMO, snapshot, rechazo de sesión antigua, desconexión.
No se ejecuta prueba física sobre Rack; firmware y descubrimiento automáticos
no integrados todavía. Pendientes: medidores IPC raw, eventos discretos ordenados,
errores IPC tipados y recorrido GUI real. Son límites de implementación, no
validación física. Siguiente entrega: Fase 4A con los límites de core explícitos.

### Fase 4A — guardas de preamp y routing

Resolución/confirmación tipadas, canales compartidos y revisión de routing;
pruebas invalidan confirmación por cambio de destino/sesión/canales. Sin
comando sensible habilitado en transportes ni simulador: desconocido es bloqueo,
no valor por defecto. UI explica bloqueos de gain/phantom/AES50/Card/User/XLR.
La referencia legacy `/outputs/main` no acredita correspondencia XLR física:
falta mapa por firmware y origen→destino verificado. Activación 4A bloqueada
por esa dependencia; no se inventan rutas. Se continúa con 4B independiente.

### Fase 4B — FX conocido

Rack de ocho slots con estado desconocido explícito; FX 1–4 consulta algoritmo
y parámetros conocidos de Hall/Plate/Delay/Chorus extraídos del dominio legacy.
Escritura normalizada 0–1 solo con valor/algoritmo observados, sesión vigente y
rango validado en core. Cambio de algoritmo invalida parámetros. Sim refleja
parámetros; IPC/transport/UI actualizados juntos y mantienen inputs/foco.
No se amplía a GEQ/compresores, 5–8, inserts/bypass o enums sin catálogo
acreditado; esa parte de 4B queda pendiente de documentación, no acreditada por
el sim. Curvas físicas preservadas en core, UI no inventa unidades.

### Matriz actual por control (ninguno verificado físicamente aquí)

| Control | Implementado v2 | Pendiente |
|---|---|---|
| Conexión manual/DEMO y CLI probe | Sí, Tokio/IPC/bridge | Descubrimiento, firmware UI y GUI real |
| Fader/mute/solo, Main, MG y DCA | Sí, estado individual y absoluto | Dos punteros en navegador/dispositivo |
| Envios/pan/EQ/Gate/Dinámica | Envios/pan y procesado bajo demanda integrados | Unidades físicas UI y curva EQ acreditada |
| Nombres/colores | Core/edición UI observada | Validación visual/mesa |
| Medidores | Latest 1/2, IPC raw, WS y canvas entradas | GR/salidas/RTA visible, pico/clip |
| FX | Parámetros flotantes conocidos 1–4 | Enums/catálogo 5–8/inserts/bypass y unidades físicas UI |
| Monitor/Talkback | Monitor + configuración A/B | Activación/destinos y utilidades no acreditadas |
| Show | Lectura manual | Operaciones sensibles por firmware |
| Headamp/routing | Guardas sin escritura sensible | Mapa físico/firmware acreditado |
| Presets | JSON por generaciones, TSV editable/import-export nativo | Aplicación confirmada a procesado |
| Preferencias | Tema/tamaños/reducción persistentes | Visual/DPI/accesibilidad |
| Plataformas | Windows build/IPC, bridge x64 | Android SDK/NDK/proyecto/APK, Safari iOS, firmas |

## Histórico de la versión egui

## Estado general

Trabajo local en la rama `master`; no se ha hecho push. Las fases 0-11 tienen commit individual. La compilación de release termina sin errores ni warnings nuevos. No se conectó a la X32 Rack real durante esta ejecución.

## Plan por fases

| Fase | Estado | Plan |
|---|---|---|
| 0 | Hecha | Separar OSC, red, modelos, ajustes, tema, presets y vistas sin cambiar el comportamiento. |
| 1 | Hecha | Corregir fader final/reset, mute groups, estado MUTE y altura de tiras. |
| 2 | Hecha | Centralizar tema, añadir claro/oscuro, escala de texto y reducción de animaciones. |
| 3 | Hecha | Añadir atajos, medidores con pico/clip y control global de solo. |
| 4 | Hecha | Ventanas flotantes de canal, gate, dinamica y EQ reutilizadas dentro del panel fijo derecho con pestañas; EQ de bus conserva su ventana propia. |
| 5 | Hecha | Editar nombre y color de canales; presets completos pueden incluir nombre y color. |
| 6 | Hecha | Buscar mesas por broadcast, guardar IP, detectar pérdida de respuesta, reconectar y mostrar modelo/firmware. |
| 7 | Parcial | AccessKit, nombres accesibles para controles clave, foco visible y gestos EQ; falta validación con lector de pantalla Windows. |
| 8 | Parcial | Monitor y parámetros de configuración Talkback confirmados; activación momentánea y destinos por bus siguen bloqueados. |
| 9 | Parcial | Listar y navegar escenas con `/showdump`; la escena activa no se puede afirmar porque la mesa solo documenta el índice resaltado. |
| 10 | Hecha | Barras GR de canales/buses/Main y RTA de 100 bandas con decodificación documentada; falta validar en mesa real. |
| 11 | Hecha | Roles semánticos, contraste de color de canal, transiciones, barra fija, resaltado de cambios externos y rueda con pasos Shift/Ctrl en todos los sliders numéricos. |

## Rutas nuevas previstas y fuente

Referencia consultada: protocolo no oficial X32/M32 de Patrick-Gilles Maillot, https://github.com/pmaillot/X32-Behringer y https://sites.google.com/site/patrickmaillot/x32. No se activan controles con rutas o formatos dudosos.

- `/xinfo`: consulta de identificación documentada en el código de referencia de Patrick-Gilles Maillot. El descubrimiento interpreta la respuesta OSC `,ssss` como IP, nombre, modelo y firmware; se usa solo para consultar y reconectar.
- `/config/mute/[1..6]`: ruta documentada; lectura inicial y alternancia local implementadas, pendientes de probar en la Rack.
- `/config/solo/{level,dim,mono,mute}` y `/config/talk/{A|B}/{level,dim,latch,destmap}`: rutas de configuración de Monitor/Talkback documentadas en la referencia OSC de Patrick-Gilles Maillot. Se consultan al conectar; nivel (`Float`) y conmutadores (`Int`) se habilitan solo tras recibir estado y se escriben solo tras una acción explícita. `destmap` solo se consulta; el significado de sus bits sigue por verificar.
- `/-stat/talk/{A|B}`: activación de Talkback candidata; valor de pulsación/liberación y seguridad del modo mantener pulsado por verificar. No se usa ni se habilita.
- `/showdump`: consulta de solo lectura documentada; devuelve metadatos del show mediante mensajes X32node. El contenedor X32node no es OSC estándar, pero el formato `node` + string se describe en la referencia; se añade un decodificador dedicado. Fuente: [protocolo no oficial X32/M32 de Patrick-Gilles Maillot](https://08488297638989341201.googlegroups.com/attach/41df62b558a0e/X32-OSC.pdf?part=0.1).
- `/-show/prepos/current`: consulta `Int` documentada; representa el elemento resaltado en la vista Scenes, no necesariamente la escena cargada. La escena activa queda por verificar/no disponible.
- `/-show/showfile/scene/NNN`: solo se interpreta como ruta de metadatos dentro del texto de respuesta X32node (`nombre`, `notas`, safes, hasdata); no se envía como comando.
- `/meters/1`: bloque documentado de 96 `Float`: 32 niveles, 32 ganancias de gate y 32 ganancias de compresión de los canales 1-32. Las ganancias se convierten a dB con `20·log10(ratio)` para representar reducción.
- `/meters/2`: bloque documentado de 49 `Float`: niveles de buses/matrices/Main y valores GR en posiciones 25-48. Se usa para las barras de compresión de buses, matrices y Main.
- `/meters/15`: bloque documentado de 50 palabras de 32 bits que empaquetan 100 enteros `i16` little-endian; cada banda se convierte a dB dividiendo por 256. La referencia incluye los 100 centros de frecuencia logarítmicos (20 Hz-18,66 kHz). Solo se renueva la suscripción mientras está abierta la vista RTA; al cerrarla deja de renovarse y la suscripción temporal de la mesa expira en un máximo aproximado de 10 s.
- `/-prefs/rta/source`: `Int` documentado; se lee al conectar. La UI ofrece CH01-32 (2-33), Bus01-16 (50-65) y Main L/R (72). Se escribe solo al elegir otra fuente en la UI; cambia la preferencia del analizador, no el ruteo de audio.
- `/meters/16`: no se usa. GR se decodifica de `/meters/1` y `/meters/2`; se evita el bloque especial de comp/automix que requiere decodificación diferente.
- `/ch/NN/config/color`, `/auxin/NN/config/color`, `/fxrtn/NN/config/color`, `/bus/NN/config/color`, `/dca/N/config/color`, `/mtx/NN/config/color`, `/main/st/config/color`, `/main/m/config/color`: documentadas en la referencia OSC no oficial de Patrick-Gilles Maillot como enum `Int` de 0 a 15; ya se consultan al conectar y solo se escriben al elegir color o aplicar un preset con identidad. Confirmar lectura/escritura en X32 Rack real.
- El gesto Q del EQ reutiliza la ruta existente `/ch/NN/eq/N/q` o `/bus/NN/eq/N/q`; no se ha introducido una ruta OSC nueva.

## Registro por fase

### Fase 0 - modularización

Separados `model.rs`, `settings.rs`, `network.rs`, `osc.rs`, `presets.rs`, `theme.rs` y `ui/`. `main.rs` queda como punto de entrada. Compila en release.

### Fase 1 - fallos de mezcla

Se conserva el límite de envío del fader y el envío al soltar/resetear; grupos MG con estado y alternancia; etiqueta MUTE estable con rojo al silenciar; menos espacio reservado para permitir más altura de fader. Las rutas MG aún requieren verificación en hardware.

### Fase 2 - tema y legibilidad

Theme centraliza los colores; oscuro predeterminado y claro alternativo. Texto mínimo 12 px, escala persistente y ajuste manual Reducir animaciones. No se lee la preferencia de animación de Windows.

### Fase 3 - teclado y medidores

Flechas para canal/fader, M, S, 1-9 y Esc; se ignoran atajos al editar texto. Medidores con escala, suavizado por delta temporal, pico de 1,5 s y clip reconocible. No se verificaron unidades ni decodificación de medidores en la Rack.

### Fase 4 - panel fijo

Hecha. Canal, Gate, Dinamica y EQ de canal comparten un panel lateral derecho con selector de canal, pestañas y boton Cerrar. El panel reserva espacio de layout; no tapa las tiras, y el scroll horizontal del mezclador sigue disponible en la ventana minima de 720x560. El contenido y las rutas OSC existentes se reutilizaron; no se añadieron comandos OSC. EQ de bus conserva su ventana independiente. `cargo build --release` termina correctamente. No se pudo comprobar el aspecto ni el flujo con ventana estrecha en esta sesion; revisar la distribucion del EQ y el cambio entre pestañas/canales.
### Fase 5 - identidad de canal

Hecha. Edición de nombre por doble clic, Enter confirma, Esc cancela y límite 12; elipsis y tooltip para modo compacto. El selector ofrece los 16 valores de color y la UI lee/escribe el estado documentado. Los presets completos mantienen compatibilidad con el formato antiguo y, con la casilla "Incluir nombre y color", guardan también la identidad de canal. Al aplicar un preset, esos campos solo se escriben como parte del clic explícito en "Aplicar al canal". `cargo build --release` termina sin errores ni warnings. No probado en mesa real; verificar primero que leer no modifica nada y luego color/nombre con una tira no crítica.

### Fase 6 - conexión

Hecha. Última IP persistente; botón Buscar mesas usa broadcast UDP `255.255.255.255:10023` durante 2 s y recoge respuestas `/xinfo`, mostrando IP/nombre/modelo/firmware para rellenar la IP al elegir una mesa. El parser exige la dirección `/xinfo`, tags `,ssss`, IP de origen IPv4 y modelo/firmware no vacíos. La cabecera muestra modelo y firmware tras conectar. Banner offline; Sin respuesta a los 5 s y nuevo `/xinfo` cada 3 s; cuando llega respuesta se solicita de nuevo el estado y los medidores. `cargo build --release` termina sin errores ni warnings. No probado en mesa real ni en una LAN con varias tarjetas/firewall; verificar descubrimiento, IP, nombre/modelo/firmware y desconexión/reconexión.

### Fase 7 - accesibilidad

Activada la característica `accesskit` de eframe 0.38 y confirmada con compilación release. Etiquetas explícitas para fader, mute, solo, EQ, mute groups y campos IP/UDP; los demás sliders, botones y campos conservan sus etiquetas visibles. El foco usa contorno de 2 px con color del tema. La zona de selección alrededor de cada punto EQ tiene 44 px de diámetro; rueda cambia Q y doble clic restablece ganancia a 0 dB. El orden Tab depende del orden de widgets de egui. `cargo build --release` termina sin errores ni warnings. Queda pendiente comprobar navegación y nombres con lector de pantalla en Windows y contrastes con inspección visual real.

### Fase 8 - Monitor/Talkback

Parcial. La vista Monitor ofrece nivel, Dim, Mono y Mute; Talkback A/B ofrece nivel, atenuación y modo fijo (latch). Se consultan `/config/solo/{level,dim,mono,mute}` y `/config/talk/{A|B}/{level,dim,latch,destmap}` al conectar. Nivel se interpreta como `Float` normalizado 0..1 y los estados como `Int` 0/1 según la referencia OSC; cada control queda deshabilitado hasta recibir su lectura. Los cambios se envían únicamente cuando el usuario manipula un control ya habilitado. Activación mantener/fijo y selección de destinos por bus permanecen deshabilitadas: el comando de pulsación/liberación y el mapa de bits de destino requieren verificación antes de poder abrir audio con seguridad. `cargo build --release` termina sin errores ni warnings nuevos. No probado en X32 Rack real: comprobar lecturas, rango de nivel y efecto de Dim/Mono/Mute a volumen bajo antes de uso en directo.

### Fase 9 - escenas

Parcial. La pestaña Escenas consulta `/showdump` solo cuando el usuario pulsa Leer escenas o entra en la pestaña. El hilo de red decodifica el sobre X32node y la UI muestra slots, nombre y notas; la selección de una fila es local y no carga ni escribe nada en la mesa. `/-show/prepos/current` se presenta únicamente como índice resaltado, tal como lo define la referencia; no se etiqueta como escena activa. La escena activa no está confirmada y puede no reportarse (incluido un posible `-1`). La respuesta puede generar muchos datagramas y sufrir pérdidas por UDP, por lo que la lectura no se ejecuta automáticamente al conectar y se recomienda Ethernet. `cargo build --release` termina sin errores ni warnings nuevos. No probado en mesa real: comprobar que la Rack responde al `/showdump`, que nombre/notas se interpretan correctamente y que la lista llega completa.

### Fase 10 - GR/RTA

Hecha. Se muestran dos barras GR (gate y compresor) en las tiras de canales; buses, matrices y Main usan sus posiciones documentadas en `/meters/2`. `/meters/1` tiene 96 floats (niveles, gate, comp de 32 canales); `/meters/2` tiene 49 floats (niveles y GR de buses, matrices y Main). Las relaciones lineales se convierten a reducción en dB. La vista RTA selecciona canales, buses o Main mediante `/-prefs/rta/source` y dibuja 100 valores de `/meters/15` sobre una escala logarítmica con los centros de frecuencia de la referencia. El decodificador trata `/meters/15` como 50 palabras de 32 bits, cada una con dos `i16` little-endian divididos por 256; rechaza longitudes/cuentas distintas. La suscripción RTA solo se inicia/renueva al mostrar la vista; al salir deja de renovarse (la petición existente expira en unos 10 s). El repintado online está limitado a 30 FPS. `cargo build --release` termina sin errores ni warnings nuevos. No probado en X32 Rack real: validar valores de GR con gate/comp activados, selección de fuente y datos/escala RTA antes de confiar en ellos.

### Fase 11 - interacción y presentación

Hecha. Theme mantiene roles semánticos danger/warning/success/selection/neutral. El oscuro usa tres superficies, bordes de 1 px y sin sombras; el color de canal se usa en nombre, curva y puntos del EQ con texto ajustado para contraste. La barra inferior fija informa conexión, solos y capa. Mute, solo, selección y capas tienen transición de 120 ms, instantánea con Reducir animaciones. Todos los sliders numéricos admiten rueda; Shift usa pasos finos y Ctrl pasos amplios. Incluye niveles y parámetros de fader, panorama, preamp digital, Gate, Dinámica, EQ de canal/bus, FX, monitor/Talkback y ajustes visuales. Los controles logarítmicos ajustan por factor. Doble clic restablece fader, panorama y ganancia de banda EQ según la fase.

Se añadió resaltado breve azul de fader, mute, solo y banda EQ cuando cambia un valor desde la mesa. La red etiqueta como eco local los mensajes que coinciden por ruta/valor con una escritura enviada en los últimos 750 ms y suprime los cambios externos durante sincronización inicial y resincronización periódica. Es una heurística: sin confirmación de protocolo/hardware, una respuesta cuantizada o retrasada podría resaltarse como externa o una modificación física coincidente podría confundirse con un eco. El ajuste por rueda solo funciona al pasar el puntero por un control habilitado y las escrituras conservan la lógica de cambio explícito existente. `cargo build --release` termina sin errores ni warnings nuevos.

No probado en X32 Rack real: validar colores y fuente, comportamiento visual de transiciones/cambios externos, que las escrituras locales no generen falsos resaltados y que las operaciones físicas se reflejen en el control correcto.

### Ajuste de interfaz - adaptación a pantalla

Hecho. La ventana principal reserva la mayor parte del alto visible para las tiras, limita el encabezado a una zona desplazable y adapta el ancho/etiquetas de las pestañas al ancho disponible. Monitor, Escenas y RTA se mantienen en una fila. Apariencia abre en una ventana flotante redimensionable con scroll, por lo que sus controles no desplazan los faders. Comprobado visualmente en una ventana de escritorio de 1450×870; `cargo build --release` termina correctamente. No se pudo comprobar en la pantalla/resolución física del usuario ni en la X32 conectada.

## Verificación pendiente en mesa real

No se probó ninguna comunicación con la X32 en esta sesión; la prueba `--probe` anterior tampoco obtuvo respuesta UDP desde este entorno. Revisar por riesgo: primero mute/fader/envíos/routing con salidas monitorizadas a volumen bajo; después mute groups/solo/EQ/procesado; luego reconexión, escenas solo lectura, RTA/GR, Talkback/Monitor y accesibilidad. El parser de modelo/firmware existe y también requiere confirmación en la Rack.
### Prueba de red de esta ejecucion

Se ejecuto `target/release/x32-control-desk.exe --probe 192.168.1.113` en modo de solo lectura. No hubo respuesta UDP en 3 segundos. La prueba solo consulta estado y solicita medidores; no envia parametros de mezcla. No se puede confirmar si el timeout se debe a la mesa apagada, la red o el firewall de este entorno. Repetir desde el PC que comparte red con la Rack y comprobar permiso de entrada UDP en Firewall de Windows.
