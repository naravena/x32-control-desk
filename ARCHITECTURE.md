# Arquitectura v2 — Fase 0

## Estado real y límites

El punto de partida era egui modularizado (no un monolito), con OSC, red,
modelos, ajustes, presets, tema y vistas separados. Se conserva sin modificar
en [legacy](legacy/), incluido su manifiesto y lockfile. No había UI web,
Tauri, core independiente, simulador ni bridge. Las fases históricas no cuentan
como avance v2. La referencia original permanece intacta en
[design-reference](docs/design-reference/).

- `x32-core`: dominio autoritativo futuro. Hoy define versión y capacidades
  deshabilitadas; no implementa OSC ni conectividad todavía.
- `x32-cli`: ejecutable de diagnóstico sin red en esta fase. El probe funcional
  existente permanece en legacy; no se copia protocolo a otro crate.
- `x32-sim`: frontera DEMO aislada, capacidades no implementadas. Depende de
  core; core nunca depende de sim.
- `x32-bridge`: ejecutable apagado, sin socket ni escucha LAN. Axum,
  autenticación y origen se implementarán en Fase 5, no son dependencias ahora.
- `ui`: shell del HTML de referencia, TypeScript strict, tokens Fluent originales,
  tema claro/oscuro y controles de mezcla inactivos. Ninguna importación de
  `x32.js`. La UI funcional y accesibilidad completa llegan en Fase 2.
- `X32Transport`: única frontera futura para datos/comandos de UI. El adaptador
  actual rechaza peticiones sin abrir sesión, guardar órdenes ni usar la red.
- Tauri/IPC/almacenamiento de plataforma entran en Fase 3. No hay backend Bun
  de producción. El bridge será Rust/axum y dist será contenido estático.

## Herramientas reproducibles

Bun **1.4.5**, comprobado con `--version`, `--help`, `check --help` y
`lint --help`. Fuentes oficiales: [instalación](https://bun.sh/docs/installation),
[tipos](https://bun.com/docs/runtime/check),
[servidor HTML](https://bun.sh/docs/bundler/fullstack).
`bun check` está disponible y se usa en los dos proyectos strict separados:
browser con DOM y sin tipos Bun; herramientas/tests con tipos Bun.
`bun lint` no existe en esta versión ("Script not found"). Excepción mínima:
**Oxlint 1.97.0**, ejecutado por Bun con warnings como errores. No se añade
Node, ESLint, tsc, Vite ni un runner alternativo. `@types/bun` 1.4.5 solo aporta
tipos a herramientas/tests; dependencias transitivas fijadas en el lockfile.

Desde `ui`: `bun install --frozen-lockfile`, `bun run dev` (solo
127.0.0.1:1420), `bun run typecheck`, `bun run lint`, `bun run test`,
`bun run build`. El bundle HTML/CSS/TS es estático en `ui/dist`, target browser,
sin variables de entorno incrustadas ni recursos públicos que copiar.
CI fija Bun desde `.bun-version` y conserva el build de legacy.

## Aplicación conservada y datos

`cargo build --manifest-path legacy/Cargo.toml --release --locked`;
`cargo run --manifest-path legacy/Cargo.toml --release --locked`.
El BAT sigue lanzando egui desde la raíz; busca su ejecutable en
`legacy/target/release`. No se altera el directorio de trabajo ni las rutas
de ajustes/presets: `%APPDATA%/X32 Control Desk` (fallback `%LOCALAPPDATA%`).
No se ejecuta la GUI ni el probe durante comprobaciones para evitar tocar
datos o hardware. No hay migración de datos en esta fase.
