@echo off
cd /d "%~dp0"
if exist "target\release\x32-control-desk.exe" (
  start "" "target\release\x32-control-desk.exe"
) else (
  cargo run --release
)
