@echo off
rem Instala el servidor MCP de GuionCraft (comando: guioncraft-mcp).
cd /d "%~dp0"

python -m pip install -e .
if errorlevel 1 (
    echo.
    echo No se pudo instalar. Revisa que Python 3.10 o mas nuevo este instalado.
    pause
    exit /b 1
)

echo.
echo Listo. Ruta del comando (por si tu IA no lo encuentra solo):
where guioncraft-mcp
echo.
echo En tu IA registralo asi:
echo   Comando: guioncraft-mcp
echo   Variable de entorno: GUIONCRAFT_MCP_PORT = 9878
echo.
echo En GuionCraft: pestana IA ^> Activar.
pause
