@echo off
rem Compila (si hace falta) y abre GuionCraft.
cd /d "%~dp0"
cargo run --release -p guioncraft
pause
