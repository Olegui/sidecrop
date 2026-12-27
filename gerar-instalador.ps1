# Compila e gera target\release\sidecrop-instalador.exe, o arquivo dos releases. Precisa do NSIS.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$nsis = @(
    (Get-Command makensis -ErrorAction SilentlyContinue).Source
    "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
    "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $nsis) { throw 'NSIS não encontrado. Instale com: winget install NSIS.NSIS' }

# Sem isto, o executável levaria o caminho da pasta do usuário.
cargo build --release --locked --config "build.rustflags=['--remap-path-prefix=$env:USERPROFILE=~']"
if ($LASTEXITCODE -ne 0) { throw 'A compilação falhou.' }

$versao = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages[0].version
$saida = 'target\release\sidecrop-instalador.exe'
& $nsis /V2 /WX /INPUTCHARSET UTF8 "/DVERSAO=$versao" "/DSAIDA=$saida" instalador.nsi
if ($LASTEXITCODE -ne 0) { throw 'O NSIS falhou.' }

# A assinatura vai no fim do arquivo; sem ela, o programa instalado recusa a atualização (ver src/atualizacao.rs).
$chave = "$env:USERPROFILE\.sidecrop\assinatura.key"
if (Test-Path $chave) {
    $cng = [Security.Cryptography.CngKey]::Import(
        [Convert]::FromBase64String([IO.File]::ReadAllText($chave)),
        [Security.Cryptography.CngKeyBlobFormat]::EccPrivateBlob)
    $ecdsa = New-Object Security.Cryptography.ECDsaCng $cng
    $arquivo = Join-Path $PSScriptRoot $saida
    [byte[]]$conteudo = [IO.File]::ReadAllBytes($arquivo)
    [byte[]]$mensagem = [Text.Encoding]::ASCII.GetBytes("Sidecrop $versao`n") + $conteudo
    [byte[]]$assinatura = $ecdsa.SignData($mensagem, [Security.Cryptography.HashAlgorithmName]::SHA256)
    [IO.File]::WriteAllBytes($arquivo, $conteudo + $assinatura + [Text.Encoding]::ASCII.GetBytes('SIDECROP'))
} else {
    Write-Warning "Sem ${chave}: o instalador não foi assinado e não serve para um release."
}
# O nome que as pessoas baixam; o outro é o que o programa instalado procura.
Copy-Item $saida target\release\Sidecrop_Win.exe
Write-Host "Gerado: $saida ($versao)"
