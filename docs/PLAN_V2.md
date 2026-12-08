# X32 Control Desk v2 — plan de implementación

## Uso

AGENTS.md contiene todas las reglas comunes. No las repitas en cada fase. Ejecuta una fase/subfase, comprueba, commit + push y detente para revisión. Empieza por Fase 0 salvo que PROGRESO.md pruebe que ya terminó. No implementes todo este documento de una vez.

Objetivo: conservar y ampliar el control X32 Rack al migrar egui a Tauri v2 (Windows/Android), core Rust y web/iOS mediante bridge. La UI usa Bun + TypeScript Vanilla + HTML/CSS Fluent 2. El estado real del repo manda: el egui puede estar ya modularizado y sus fallos corregidos.

## Referencia visual y herramientas

`docs/design-reference/{index.html,x32.css,x32.js}` es la referencia visual entregada por el usuario: conserva navegación, jerarquía, tiras, Main, procesado y tokens Light/Dark. No hagas un rediseño genérico. Traduce textos, sustituye X32 Remote por X32 Control Desk y corrige accesibilidad/responsive/funciones simuladas. El original se conserva intacto; implementación en `ui/`. No copies tsconfig.tsbuildinfo, archivos Next.js ni el .gitignore del prototipo.

Bun sustituye Vite y herramientas redundantes. En Fase 0 fija una versión estable concreta y comprueba su CLI/documentación; usa:

- desarrollo: servidor HTML integrado de Bun, con host/puerto explícitos compatibles con Tauri; no backend Bun en producción;
- producción: bundling estático HTML/CSS/TS con Bun a `ui/dist`, target browser, rutas/recursos válidos en Tauri y bridge; copia recursos public/manifest solo si no los emite el bundler; sin incrustar variables de entorno indiscriminadamente;
- scripts de `package.json`: dev, typecheck, lint, test y build; tipos/lint integrados (`bun check`, `bun lint`) cuando estén acreditados por la versión fijada, `bun test` para lógica TS; no disfraces comandos ausentes con scripts vacíos;
- sin ESLint/tsc/Vitest/Jest/Node adicionales si Bun cubre la tarea; conserva tipos DOM/contrato y separación browser/herramientas Bun. Si falta una función nativa necesaria, informa la excepción mínima en vez de eliminar la comprobación;
- Tauri sigue siendo Rust; frontend dist es estático y bridge es axum. No cambies esas piezas para poder decir que «todo usa Bun».

### Cierre de fase

Usa las puertas de AGENTS.md. No se repiten aquí. «Implementado, pendiente de verificar en mesa real» es distinto de «verificado». Los controles de protocolo dudoso quedan deshabilitados y explicados. Commit y push no crean tags ni publican releases automáticamente.

## Fase 0 — Base de migración, referencia y Bun

1. Lee manifiestos, estado git, módulos actuales y documentación relevante una vez. Resume diferencias con este plan; no vuelvas al monolito antiguo ni deshagas correcciones existentes.
2. Conserva egui completo en `legacy/`: manifiesto, módulos, lockfile, recursos y comando de build. Ajusta BAT para seguir iniciándolo. No migres ni borres datos de usuario. Comprueba build mediante su manifest.
3. Workspace con core, cli, sim y bridge; legacy excluido. Paquetes mínimos con responsabilidades reales, sin dependencias de fases futuras. Tauri entra en Fase 3; evita ciclos core/sim en integración.
4. UI mínima Bun + TS strict, scripts reales y lockfile reproducible. Usa el HTML adjunto como base de shell conservando el original; la migración funcional está en Fase 2. Verifica dev y dist sin Vite y valida tipos/lint con un error temporal controlado, retirándolo antes del commit.
5. Crea ARCHITECTURE.md breve; CONTRACT.md inicial con conexión, identificadores, comandos, snapshots/deltas y esquema binario propio; PROTOCOLO.md y fixtures/README.md; PROGRESO.md con estado y matriz inicial de funciones actuales. Contrato TS espejo, capacidades futuras explícitamente pendientes.
6. CI de checks de UI con Bun fijado desde esta fase; conserva el build funcional de egui mientras esté en legacy. Ignora outputs/caches/secretos, no el proyecto Android futuro entero.

Aceptación específica: legacy compila, diseño referencia conservado, UI dev/dist/checks funcionales y workspace pasa sus puertas. Commit `Fase 0: Prepara migración y Bun`, push, PARAR.

## Fase 1 — Core asíncrono y pruebas de protocolo

- Extrae OSC multargumento/blobs, modelo, matemáticas, parser, comandos tipados, sesión UDP y presets de los módulos reales. Sin reescritura indiscriminada.
- Corrige solo fallos presentes: sleeps/recv_timeout bloqueantes, sincronización bloqueante periódica, MG sin estado, recorridos por todas las rutas y errores no tipados. Parseo por segmentos e índice de entidad; no prometas complejidad O(1) para cadenas.
- Tokio con cancelación, pacing inicial y prioridad de acciones; xremote documentado, colas acotadas. Reconexión lee estado, invalida gestos/comandos anteriores y no reaplica valores locales. Distingue escrituras pendientes de valores observados.
- Verifica curvas X32, 0,75→0 dB/1→+10 dB, inversas/extremos, unidades/rangos EQ/Gate/Dinámica/FX. Capacidad de preamp/parcheo mínima antes de habilitar sus escrituras; si desconocida, bloqueo.
- Presets JSON versionados y escritura atómica con ruta inyectada. Migra formato existente sin pérdida, con importador TSV si realmente existe y originales conservados.
- Simulador en puerto efímero con pérdida/reordenación/duplicados y desconexión. CLI --probe solo lectura y captura explícita de fixtures; capturas reales separadas de simuladas. Tests del simulador fuera del core si evita dependencia circular.
- Separa protocolo OSC de transporte Rust→UI: cabecera binaria versionada, sesión/secuencia/tipo/longitud/endianness y muestras normalizadas por core. Investiga cada bloque de medidores y RTA, no supongas floats uniformes ni índices del plan original.

Aceptación específica: límites, paquetes inválidos, lectura sin escritura, MG on/off, último fader y reconexión sin replay; CLI contra simulador. Ausencia de fixtures reales declarada. Commit/push y PARAR.

## Fase 2 — Diseño adjunto funcional y adaptable

- Migra referencia a módulos TS: shell, store de presentación, transportes, componentes y vistas Mixer/Canal/FX/Routing/Show/Setup. Identidad X32 Control Desk y español. Corrige reglas duplicadas/textos pegados si existen; no reutilices modelo ficticio como protocolo.
- X32Transport con dispose, eventos, comandos y suscripciones; DEMO aislado y visible. Usa dominio core para escalas/simulación: adapta simulador mediante transporte local o proyección compartida; no añadas automáticamente otro proyecto WASM solo para pintar una demo. Si necesitas ejecutar dominio en navegador, resuelve y documenta esa dependencia mínima antes de duplicar fórmulas.
- Mezclador: 32 inputs, Aux/retornos según capacidad real, 16 buses, 8 DCA, 6 matrices y Main. Estado MG/DCA persistente al navegar; Main actualiza pomo/relleno/valor. Envios por bus separados y Sends on Fader indica claramente el destino. No deduzcas cantidad/tipos del array ficticio de la referencia.
- Fader normalizado, último valor al soltar, doble clic/doble toque 0 dB; pan al centro; teclado/rueda y tamaños de pista, botones, recorrido y pomo. Pointer IDs independientes, cancelación y desconexión sin saltos ni resets. Define reconciliación de cambios externos durante un gesto.
- Medidores/GR/RTA canvas con buffers latest-value; curva EQ real desde dominio (4 bandas de entrada/6 de bus donde corresponda), con controles DOM accesibles. Sin DOM global/innerHTML por delta; conserva foco/scroll/gestos. No 60 FPS permanentes ni datos DEMO presentados como reales.
- Phantom por preamp/canal conocido, confirmación y canales afectados; trim separado. Capacidad desconocida significa control deshabilitado.
- Responsive por espacio/DPI: grid/flex con min-height:0, alto restante para mezclador, scroll de tiras y panel de procesado alternativo cuando no cabe lateral. Conserva Main accesible sin comerse el ancho móvil, estado inferior y MUTE/SOLO visibles. Apariencia independiente; tamaños grandes no se «resuelven» reduciendo todo a escala.

Aceptación específica: comparar referencia y resultado, claro/oscuro, 720×560, 1280×720, 1920×1080, 4K y 360/390 CSS px; DPI 100/150/200 % cuando se pueda, zoom, orientación y controles máximos. Valida foco, scroll, Main/MG/envíos, panel cerrable y dos punteros; indica emulación frente a dispositivo físico. Commit/push y PARAR.

## Fase 3 — Windows Tauri y sesión real

- Añade Tauri v2 al workspace, capabilities mínimas, frontendDist y comandos dev/build Bun con cwd/puerto correctos. Entrada móvil compatible, shell sin dominio.
- TauriTransport: conexión, diagnóstico, eventos, presets y medidores IPC raw/ArrayBuffer comprobados; array JSON no cuenta como binario. Suscripciones liberables y sesiones Real/DEMO aisladas.
- Storage app_data_dir ya en Windows, inyectado en core. Conexión manual/descubrimiento/reconexión, capacidades y firmware reales. No envíes defaults al sincronizar ni preferencias visuales como parámetros de mesa.

Aceptación específica: build Windows y recorrido simulador a través de IPC. Si Rack 192.168.1.113 accesible, lectura primero; pruebas reversibles por acción explícita en canales de prueba para fader/mute/solo/MG/envíos/EQ/procesado/FX/rutas ya soportadas. No pruebes automáticamente phantom, oscilador, recall o routing. Sin mesa, declara pendiente. Commit/push y PARAR.

## Fase 4 — Completar funciones, una subfase por entrega

Cada subfase actualiza core, contrato/TS, simulador, transportes y UI en el mismo commit. Matriz de paridad en PROGRESO.md identifica implementado/verificado/pendiente por control, no «paridad total» genérica.

**4A — Headamp/routing.** Resolución de preamps compartidos y stageboxes, control confirmado de gain/+48; bloques y User Routing según firmware, AES50 A/B, Card, XLR, Aux y P16. Vista origen→destino y confirmación de cambios masivos; indica resultado parcial/desconocido ante fallo UDP, sin simular transacciones.

**4B — FX.** Ocho slots, catálogo y parámetros específicos acreditados: reverbs, delays, modulaciones, GEQ, compresores; send-return/inserts/bypass según slot/algoritmo. Unidades/rangos, presets conservados y controles no compatibles deshabilitados.

**4C — Monitor/utilidades.** Monitor, Talkback A/B mantener/fijo y destinos, oscilador, grabador USB frontal e interfaz/tarjeta. Activación mantener requiere contrato y liberación segura ante cancelación/pérdida de cliente; si no puedes garantizarla, deshabilítala. Configurar tarjeta no equivale a implementar driver/DAW. Integración DAW requiere especificación aparte, nunca controles decorativos.

**4D — Show Control.** Lectura primero, luego escenas/snippets/cues y recall safes con operaciones/slots reales por firmware. Load/Save/Go Next y sobrescrituras confirmados; Undo solo si existe contrato acreditado, nunca restauración masiva presentada como Undo nativo. Rutas dudosas deshabilitadas.

Aceptación específica por subfase: límites, estado desconocido, confirmación invalidada por cambio de destino y fallo parcial. Prueba física separada, sin afirmar que simulador acredita compatibilidad. Commit/push y PARAR después de cada 4A–4D.

## Fase 5 — Bridge y web/iOS

- axum embebible/standalone con sesión core compartida. JSON para estado y binario propio para medidores, backpressure, límites y suscripciones liberables.
- Bridge apagado/loopback por defecto; activar LAN explícitamente. Autenticación con emparejamiento temporal, sin secretos persistentes en URLs/logs; valida Origin/Host. Permisos FOH/IEM por bus en servidor, incluidos comandos forjados y snapshots; músico no controla Main/preamp/routing/otro bus.
- WebSocketTransport con heartbeat, recuperación tras suspensión y snapshot nuevo sin replay. Concurrencia entre clientes definida, sin ecos infinitos.
- Sirve el mismo dist estático. Manifest/iconos/safe areas y QR de emparejamiento en Setup. Web HTTP LAN y PWA completa tienen capacidades distintas: documenta HTTPS/WSS confiable para contexto seguro, no saltar certificados. iOS requiere bridge encendido/accesible.
- Si hay service worker, solo shell/recursos; no cachea comandos ni presenta estado antiguo como vivo. Actualizaciones compatibles/visibles sin recarga durante gesto.

Aceptación específica: permisos, comandos falsificados, binario y reconexión; Safari real si disponible, dos faders y bloqueo/reanudación. Declara lo emulado. Commit/push y PARAR.

## Fase 6 — Android y CI/CD

- Proyecto Android Tauri generado con permisos mínimos exigidos por SDK real. Versiona configuración necesaria, ignora outputs/secretos. UDP directo por Wi-Fi, sin PC; cambios de red/suspensión/reanudación sin replay y sin prometer segundo plano persistente.
- Reutiliza storage nativo y presets; preferencias visuales web en localStorage, sin credenciales permanentes. Import/export y migración sin pérdida.
- GitHub Actions: Bun exacto con oven-sh/setup-bun, frozen lockfile y caché de descargas por SO/arquitectura/versión/lockfile; no node_modules compartido. Cachés Cargo/Gradle por target/toolchain/configuración. Tests simulador sin mesa en CI.
- Paraleliza jobs independientes; Tauri necesita dist. Reutiliza dist del mismo commit solo si es idéntico por target y evita recompilarlo con beforeBuildCommand. Core checks pueden ir en paralelo con UI; workspace con Tauri requiere UI. No borres needs necesarios.
- Push/PR: checks y artefactos de prueba. Builds Windows, APK y bridge para targets documentados; publicación exige todas las puertas y tag/release autorizado. Conserva claves existentes; firma de prueba/producción identificada y sin secretos versionados. Incluye checksums y mide duración por etapa, sin prometer ahorro sin datos.
- Actualiza LEEME/FUNCIONES_X32/PROGRESO con soporte por plataforma. Retirar legacy/BAT necesita aceptación explícita, datos migrados y Windows/Android/iOS comprobados; si falta un dispositivo, se conservan.

Aceptación específica: workflow y artefactos válidos; Windows instalado, Android con PC apagado conectando a Rack, bridge en target anunciado e iOS. Firma/dispositivos ausentes se declaran bloqueos. Commit/push y PARAR.

## Mensaje breve para iniciar o continuar

«Lee AGENTS.md y el resumen de PROGRESO.md. Ejecuta únicamente la fase pendiente de docs/PLAN_V2.md. Conserva el diseño de docs/design-reference. Al terminar sus comprobaciones, haz commit y push según AGENTS.md, informa brevemente y detente. Si no hay progreso registrado, empieza por Fase 0.»
