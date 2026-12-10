# Build the TBG Origins Windows x86_64 release folder and ZIP archive.
param(
    [Parameter(Mandatory = $true)][string]$Binary,
    [Parameter(Mandatory = $true)][string]$OutputDir,
    [Parameter(Mandatory = $true)][string]$VersionTag
)

$ErrorActionPreference = "Stop"

$Root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
python (Join-Path $Root "tools/audio/dialogue/publish.py") check-release
if ($LASTEXITCODE -ne 0) { throw "The NPC dialogue package failed validation." }
$StageName = "tbg-origins-$VersionTag-windows-x86_64"
$StageDir = Join-Path $OutputDir $StageName

if (Test-Path $StageDir) {
    Remove-Item -Recurse -Force $StageDir
}
New-Item -ItemType Directory -Force -Path (Join-Path $StageDir "bin") | Out-Null
New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null

Copy-Item -Path $Binary -Destination (Join-Path $StageDir "bin\tbg-world-client.exe") -Force
Copy-Item -Path (Join-Path $Root "assets") -Destination (Join-Path $StageDir "assets") -Recurse -Force

$BatContent = @"
@echo off
cd /d "%~dp0"
start "" "%~dp0bin\tbg-world-client.exe" --launcher %*
"@
Set-Content -Path (Join-Path $StageDir "Play TBG Origins.bat") -Value $BatContent -Encoding ASCII

$ReadmeContent = @"
TBG Origins $VersionTag - Windows x86_64

PT-BR - Inicio rapido
1. Execute "Play TBG Origins.bat" para jogar online.
2. Entre ou crie sua conta no aplicativo. Escolha um personagem durante o cadastro. Use o link ou o codigo recebido por e-mail para verificar a conta ou redefinir a senha.
3. Controles principais:
   WASD / Clique direito : Mover
   Espaco                : Atirar (arma equipada + mordida dupla montado)
   E                     : Golpe corpo a corpo da montaria
   F                     : Montar / Desmontar
   B                     : Abrir/Fechar Bolsa de Cacador (troca armas com 1 a 6)
   G                     : Abrir Casa da Montaria (proximo ao estabulo do Explorer Outpost)
   O                     : Configuracoes (Idioma Portugues/English e Volumes de Audio)
   H                     : Ajuda rapida no jogo

EN-US - Quick start
1. Launch "Play TBG Origins.bat" to play online.
2. Sign in or create an account in the app. Choose your character at registration. Paste the emailed link or code to verify your address or reset your password.
3. Keys: WASD/Right-click Move | Space Shoot/Dual Attack | E Melee | F Mount | B Hunter Bag, 1-6 equip | G Stable | O Settings | H Help.
"@
Set-Content -Path (Join-Path $StageDir "README.txt") -Value $ReadmeContent -Encoding UTF8

$Rev = (git -C $Root rev-parse HEAD).Trim()
Set-Content -Path (Join-Path $StageDir "VERSION") -Value "version $VersionTag`nsource $Rev`n" -Encoding UTF8

Set-Content -Path (Join-Path $StageDir "RELEASE") -Value $VersionTag -Encoding ASCII

$StageRootNorm = (Resolve-Path $StageDir).Path.TrimEnd('\') + '\'
$HashLines = Get-ChildItem -Path $StageDir -Recurse -File |
    Where-Object { $_.Name -ne "SHA256SUMS.txt" } |
    Sort-Object FullName |
    ForEach-Object {
        $Rel = $_.FullName.Substring($StageRootNorm.Length).Replace('\', '/')
        $Hash = (Get-FileHash -Algorithm SHA256 -Path $_.FullName).Hash.ToLowerInvariant()
        "$Hash  $Rel"
    }
Set-Content -Path (Join-Path $StageDir "SHA256SUMS.txt") -Value ($HashLines -join "`n") -Encoding UTF8

$ZipName = "$StageName.zip"
$ZipPath = Join-Path $OutputDir $ZipName
if (Test-Path $ZipPath) {
    Remove-Item -Force $ZipPath
}
Compress-Archive -Path $StageDir -DestinationPath $ZipPath -CompressionLevel Optimal

$ZipHash = (Get-FileHash -Algorithm SHA256 -Path $ZipPath).Hash.ToLowerInvariant()
Set-Content -Path "$ZipPath.sha256" -Value "$ZipHash  $ZipName" -Encoding ASCII

Write-Output $ZipPath
