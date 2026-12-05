@echo off
cd /d "%~dp0"
if exist "target\release\x32-personalizada.exe" (
  start "" "target\release\x32-personalizada.exe"
) else (
  cargo run --release
)
