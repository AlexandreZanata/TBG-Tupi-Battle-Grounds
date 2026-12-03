# Embed the Origins multi-resolution application icon in the MSVC release binary.
$ErrorActionPreference = "Stop"
$Root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$SdkBins = Join-Path ${env:ProgramFiles(x86)} "Windows Kits\10\bin"
$Rc = Get-ChildItem (Join-Path $SdkBins "*\x64\rc.exe") |
    Sort-Object { [version]$_.Directory.Parent.Name } -Descending |
    Select-Object -First 1
if (-not $Rc) { throw "Install the Windows 10 or 11 SDK resource compiler." }

$TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $Root "target" }
$ResourceDir = New-Item -ItemType Directory -Force (Join-Path $TargetDir "origins-brand")
# Cargo fingerprints the link argument. Change its path when the icon changes.
$IconHash = (Get-FileHash (Join-Path $PSScriptRoot "tbg-origins.ico") -Algorithm SHA256).Hash
$Resource = Join-Path $ResourceDir.FullName "tbg-origins-$IconHash.res"
Push-Location $PSScriptRoot
try {
    & $Rc.FullName /nologo /fo $Resource tbg-origins.rc
    if ($LASTEXITCODE -ne 0) { throw "Failed to compile the Origins icon resource." }
    cargo rustc --locked --release -p tbg-world-client --bin tbg-world-client -- "-Clink-arg=$Resource"
    if ($LASTEXITCODE -ne 0) { throw "Failed to build the Windows release binary." }
} finally {
    Pop-Location
}
