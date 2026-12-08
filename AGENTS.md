# X32 Control Desk — instrucciones del agente

## Alcance y estructura

Implementa solo la fase solicitada de `docs/PLAN_V2.md`. El plan describe el destino: inspecciona el repo real antes de mover código. UI en español, identificadores en inglés.

- `crates/x32-core`: dominio autoritativo, capacidades, OSC, estado, matemáticas y presets.
- `crates/x32-{cli,sim,bridge}`: diagnóstico solo lectura, simulador y puente axum/WebSocket.
- `src-tauri`: IPC, almacenamiento y ciclo de vida Windows/Android, sin lógica de mezcla.
- `ui`: TypeScript Vanilla + HTML/CSS Fluent 2; solo se comunica mediante X32Transport.
- `legacy`: aplicación egui completa, excluida del workspace y conservada durante la transición.
- `docs/design-reference`: diseño original de referencia; no importar su JS simulado en producción.

## Reglas permanentes

1. Solo core conoce rutas OSC y reglas de mezcla. Fuente: documentación Maillot y capturas reales. Registra únicamente rutas nuevas/dudosas en `PROTOCOLO.md`, con tipo/unidad/fuente. Lo dudoso queda «por verificar», deshabilitado. Simulador no equivale a hardware verificado.
2. Conexión, lectura, montaje, suscripción y reconexión no escriben mezcla. Deshabilita escritura sin estado/capacidad conocidos y nunca reproduzcas pendientes tras reconectar o pasar de DEMO a Real. Enviar UDP no confirma aplicación; distingue observado/pendiente/desconocido. Usa valores absolutos, no toggles sobre estado desconocido.
3. Rust valida rango, sesión, capacidades y permisos. +48 V/ganancia analógica solo con preamp físico resuelto y confirmación; muestra preamp y canales afectados, revalida antes de escribir. Confirma recalls, sobrescrituras y routing masivo. Sin reintentos automáticos de acciones discretas sensibles.
4. Sin unwrap/expect/panic en producción. Errores tipados, tokio::select!, cancelación y colas acotadas; sin sleeps bloqueantes ni ciclos de dependencia core/sim.
5. Contrato tipado y versionado en CONTRACT.md + ui/src/types/contract.ts, actualizado en el mismo commit: sesión, petición, snapshot/delta, capacidades y errores. Unidades explícitas; no Infinity/NaN en JSON. Core decodifica OSC a un paquete binario propio documentado, no reenvía blobs suponiendo f32.
6. Medidores latest-value por bloque + canvas; estado discreto ordenado. Sin reconstruir DOM por paquete: conserva foco, scroll y gestos. Pointer Events multitáctiles con captura y cancelación; throttling de fader y último valor garantizado al soltar. Canvas/controles personalizados necesitan equivalentes accesibles.
7. Conserva el diseño adjunto, tokens claro/oscuro, texto ≥12 CSS px y contraste ≥4,5:1. Adapta al espacio/DPI/zoom; MUTE/SOLO/estado accesibles y Apariencia no desplaza faders. Sin transform:scale global. Animaciones reducidas y repintado solo con trabajo visible, 30 FPS por defecto.
8. DEMO siempre identificado y aislado. No presenta simulación como hardware ni duplica en TS las reglas de core. Presets/preferencias con migraciones no destructivas y rutas de plataforma inyectadas.
9. Bridge apagado por defecto; exposición LAN explícita, autenticación, permisos por servidor y validación de origen. Sin credenciales permanentes en URLs/logs. PWA completa necesita contexto seguro comprobado.

## Herramientas

Bun gestiona instalación, scripts, servidor de desarrollo, bundling HTML/CSS/TS, pruebas unitarias JS/TS y comprobaciones integradas disponibles en su versión estable fijada. Sin Vite, Webpack, React, Tailwind ni Next.js. Verifica comandos nativos de tipos/lint antes de eliminar sus herramientas anteriores; si no existen en la versión fijada, comunica el bloqueo concreto. No sustituyas calidad por transpilar sin comprobar tipos. Mantén TypeScript como lenguaje y contrato, no como bundler. Rust/Cargo/Tauri y SDK Android conservan sus responsabilidades.

Fija versión exacta en `.bun-version` raíz y `ui/package.json#packageManager`; versiona `ui/bun.lock`. Frozen install en CI, migración de lockfiles sin actualizaciones incidentales. Dependencias adicionales solo justificadas; no añadas Node/ESLint/tsc/Vitest/Jest si Bun cubre la función comprobada. Sin descargas arbitrarias con bunx, env secretos incrustados ni trustedDependencies globales.

## Trabajo, comprobación y Git

- Al iniciar: lee este archivo, resumen de PROGRESO.md y solo la fase activa. Inspecciona git status, rama/remoto y archivos implicados. Usa búsquedas acotadas; no releas todo el repo ni todas las fases cada turno. No delegues por defecto.
- Ejecuta comprobaciones dirigidas mientras editas. Antes del commit de una fase con código: desde ui, frozen install si cambió lockfile/entorno, `bun run typecheck`, `bun run lint`, `bun run build` y tests relevantes; después `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. UI primero si Tauri necesita dist. Ejecuta cada puerta final una vez; repite solo lo afectado por cambios/fallos posteriores. No instales ni recompiles por cambios exclusivamente documentales.
- Añade pruebas de riesgos reales: protocolo, permisos, pérdida de red, reconexión y gestos. No tests espejo ni suites masivas sin justificación. No manipules hardware automáticamente; sin dispositivo, registra pendiente real.
- PROGRESO.md: resumen actual, fase/subfase, HEAD, siguiente acción y pendientes; matriz breve de paridad. Documenta solo cambios de contrato/protocolo de la fase, sin repetir informes anteriores.
- Está autorizado hacer commit y push al terminar cada fase/subfase que supere sus puertas. Incluye solo archivos propios de la fase: `Fase N: <título>` o `Fase 4A: <título>`. Empuja la rama de trabajo a su remoto configurado y verifica HEAD remoto. No cambies de rama ni crees ramas por fase sin necesidad; conserva el historial.
- Si push falla, conserva el commit, informa causa y comando pendiente. Sin force push, reset destructivo, staging de cambios ajenos ni reintentos indefinidos. Integrar divergencias solo sin sobrescribir trabajo ajeno; si requiere decisión, detente. Los tags y releases requieren orden explícita.
- Después del push, PARAR para revisión antes de la siguiente fase. Informe máximo 10 líneas: resultado, archivos/commit/rama, checks, push y pendientes. No pegues logs completos salvo el error relevante. Resuelve decisiones reversibles conservadoras; pregunta solo por bloqueos reales.
- Conserva legacy y el BAT hasta aceptación explícita y plataformas/datos validados; alcanzar Fase 6 no autoriza borrarlos.
