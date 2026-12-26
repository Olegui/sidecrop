# Compila e gera target\release\sidecrop-instalador.exe, o arquivo dos releases. Precisa do NSIS.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$nsis = @(
    (Get-Command makensis -ErrorAction SilentlyContinue).Source
    "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
    "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $nsis) { throw 'NSIS não encontrado. Instale com: winget install NSIS.NSIS' }

cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw 'A compilação falhou.' }

$versao = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages[0].version
$saida = 'target\release\sidecrop-instalador.exe'
& $nsis /V2 /WX /INPUTCHARSET UTF8 "/DVERSAO=$versao" "/DSAIDA=$saida" instalador.nsi
if ($LASTEXITCODE -ne 0) { throw 'O NSIS falhou.' }
Write-Host "Gerado: $saida ($versao)"
