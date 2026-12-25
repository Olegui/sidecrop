# Compila e instala o Sidecrop para o usuário atual, sem precisar de administrador.
# Rodar de novo atualiza a versão instalada.
$ErrorActionPreference = 'Stop'

$pasta = Join-Path $env:LOCALAPPDATA 'Programs\Sidecrop'
$exe = Join-Path $pasta 'sidecrop.exe'

# O Windows não deixa substituir um executável aberto.
Get-Process sidecrop -ErrorAction SilentlyContinue | Stop-Process -PassThru | Wait-Process

cargo build --release --locked --manifest-path (Join-Path $PSScriptRoot 'Cargo.toml')
if ($LASTEXITCODE -ne 0) { throw 'A compilação falhou; nada foi instalado.' }

New-Item -ItemType Directory -Force $pasta | Out-Null
Copy-Item (Join-Path $PSScriptRoot 'target\release\sidecrop.exe') $exe -Force

$atalho = (New-Object -ComObject WScript.Shell).CreateShortcut(
    (Join-Path ([Environment]::GetFolderPath('Programs')) 'Sidecrop.lnk'))
$atalho.TargetPath = $exe
$atalho.Save()

# Se já abria com o Windows, passa a abrir a versão instalada.
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
if ((Get-Item $run).GetValue('Sidecrop')) {
    Set-ItemProperty $run -Name Sidecrop -Value "`"$exe`""
}

Start-Process $exe
Write-Host "Sidecrop instalado em $pasta e aberto na bandeja."
