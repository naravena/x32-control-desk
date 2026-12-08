# Aplicación egui conservada

Código y lockfile previos a migración v2, excluidos del workspace raíz.
No se han modificado reglas de mezcla, red, presets ni ajustes.

Desde la raíz:

```powershell
cargo build --manifest-path legacy/Cargo.toml --release --locked
cargo run --manifest-path legacy/Cargo.toml --release --locked
```

El BAT de la raíz conserva el lanzamiento. Los datos permanecen en la ruta
original de plataforma; mover código no migra ni borra datos.
