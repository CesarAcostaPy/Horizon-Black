param([Parameter(Mandatory=$true)][string]$Engine,[Parameter(Mandatory=$true)][string]$Output)
$ErrorActionPreference="Stop"
$binary=(Resolve-Path -LiteralPath $Engine).Path
$dest=[IO.Path]::GetFullPath($Output)
$stamp=[IO.Path]::GetTempFileName()
try {
    (Get-FileHash -LiteralPath $binary -Algorithm SHA256).Hash | Set-Content -LiteralPath $stamp -Encoding ASCII
    & "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:exe /platform:x64 /codepage:65001 /r:System.Web.Extensions.dll /r:System.Windows.Forms.dll "/out:$dest" "/win32icon:$PSScriptRoot\..\Black.ico" "/resource:$binary,engine" "/resource:$stamp,engine.sha256" "/resource:$PSScriptRoot\server.properties,server.properties" "/resource:$PSScriptRoot\multiplayer.toml,multiplayer.toml" "$PSScriptRoot\BlackServer.cs"
    if($LASTEXITCODE){throw "No se pudo compilar el servidor."}
}finally{Remove-Item -LiteralPath $stamp}
