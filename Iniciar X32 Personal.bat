@echo off
cd /d "%~dp0"
start "Panel X32" http://127.0.0.1:47832
node server.js
pause
