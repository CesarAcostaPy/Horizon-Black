@echo off
setlocal
pushd "%~dp0"
"%WINDIR%\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /platform:x64 /codepage:65001 /win32icon:Black.ico /resource:Valle.png /resource:Required26.gz /r:System.Web.Extensions.dll /r:System.Net.Http.dll /out:HorizonBlack.exe HorizonBlack.cs BlackDownloads.cs
set "result=%ERRORLEVEL%"
popd
exit /b %result%
