@echo off
rem Compila GuionCraft como programa (GuionCraft.exe) y crea un acceso directo en el escritorio.
rem Se puede volver a correr cada vez que cambies el codigo: actualiza el .exe y el acceso directo.
setlocal
cd /d "%~dp0"

echo Compilando GuionCraft... (la primera vez tarda varios minutos)
cargo build --release -p guioncraft
if errorlevel 1 (
    echo.
    echo Error al compilar. Copia el mensaje de arriba y pegalo en el chat.
    pause
    exit /b 1
)

if not exist "dist" mkdir "dist"
copy /y "target\release\guioncraft.exe" "dist\GuionCraft.exe" >nul
if errorlevel 1 (
    echo.
    echo No se pudo copiar el programa. Cierra GuionCraft si esta abierto y vuelve a correr compilar.bat.
    pause
    exit /b 1
)

set "EXE=%~dp0dist\GuionCraft.exe"
set "CARPETA=%~dp0dist"
rem El icono se copia junto al programa para que el acceso directo lo use.
copy /y "%~dp0icono\guion.ico" "%~dp0dist\guion.ico" >nul
powershell -NoProfile -Command "$d=[Environment]::GetFolderPath('Desktop'); $s=(New-Object -ComObject WScript.Shell).CreateShortcut($d+'\GuionCraft.lnk'); $s.TargetPath='%EXE%'; $s.WorkingDirectory='%CARPETA%'; $s.IconLocation='%CARPETA%\guion.ico'; $s.Description='GuionCraft'; $s.Save()"
if errorlevel 1 (
    echo.
    echo El programa se compilo, pero no se pudo crear el acceso directo.
    echo Puedes abrirlo desde: %EXE%
    pause
    exit /b 1
)

echo.
echo Listo. Programa: %EXE%
echo Acceso directo "GuionCraft" creado en el escritorio.
pause
