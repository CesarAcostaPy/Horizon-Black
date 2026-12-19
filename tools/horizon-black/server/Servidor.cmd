@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
title Horizon Black - Servidor
set "ROOT=%CD%"
if not exist "Motor\horizon-client.exe" (
  echo Extrae el paquete completo junto a la carpeta Motor.
  goto fail
)
if not exist "Servidor" mkdir "Servidor"
if not exist "Servidor\eula.txt" echo eula=false>"Servidor\eula.txt"
findstr /ix /c:"eula=true" "Servidor\eula.txt" >nul || (
  echo Lee https://aka.ms/MinecraftEULA
  echo Si aceptas, cambia eula=false por eula=true en Servidor\eula.txt y vuelve a iniciar.
  goto fail
)
if not exist "Servidor\server.properties" (
  echo Falta Servidor\server.properties. Recupera la plantilla del ZIP.
  goto fail
)
set "RES=%ROOT%\data"
if not exist "%RES%\horizon-resources.json" set "RES=%ROOT%\data\Recursos"
if not exist "%RES%\horizon-resources.json" set "RES=%ROOT%\Motor\versions\black-26.3\.local\horizon-client\26.3"
if not exist "%RES%\horizon-resources.json" (
  echo Abre HorizonBlack.exe, prepara los recursos de Java 26.3 y vuelve a iniciar el servidor.
  goto fail
)
cd /d "%ROOT%\Servidor" || exit /b 1
set "HORIZON_HOME=%CD%\home"
set "HORIZON_LAUNCHER_HOME=%CD%\launcher"
set "XDG_CONFIG_HOME=%CD%\config"
set "XDG_DATA_HOME=%CD%\data"
set "HORIZON_LAUNCHER_NO_SELF_UPDATE=1"
set "HORIZON_NO_AUDIO=1"
echo Horizon Black - Servidor dedicado. Escribe stop para guardar y cerrar.
findstr /b /c:"server-ip=" /c:"server-port=" /c:"online-mode=" server.properties
"%ROOT%\Motor\horizon-client.exe" --resources "%RES%" --game-dir "%CD%" --dedicated --nogui --voice-chat true
if errorlevel 1 goto fail
exit /b 0
:fail
if not defined HB_TEST pause
exit /b 1
