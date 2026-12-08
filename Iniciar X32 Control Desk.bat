@echo off
cd /d "%~dp0"
if exist "legacy\target\release\x32-control-desk.exe" (
  start "" "legacy\target\release\x32-control-desk.exe"
) else (
  cargo run --manifest-path legacy\Cargo.toml --release --locked
)
