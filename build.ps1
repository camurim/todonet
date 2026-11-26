# NetTodo Portable Windows Build Script (PowerShell)
# Produces a standalone single-file executable (dist\nettodo-windows-x64.exe)
# with statically linked CRT and embedded fonts (zero external DLLs or asset folders).

$ErrorActionPreference = "Stop"

$DistDir = "dist"
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

$RequiredAssets = @(
    "assets\fonts\LiberationSans-Bold.ttf",
    "assets\fonts\DejaVuSansMono-Bold.ttf",
    "assets\icon.png"
)
foreach ($asset in $RequiredAssets) {
    if (-not (Test-Path $asset)) {
        throw "Missing embedded asset: $asset"
    }
}

Write-Host "==> Building portable Windows x64 binary (nettodo-windows-x64.exe)..."
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo build --release --target x86_64-pc-windows-msvc

Copy-Item "target\x86_64-pc-windows-msvc\release\nettodo.exe" "$DistDir\nettodo-windows-x64.exe" -Force
$SizeMB = [math]::Round((Get-Item "$DistDir\nettodo-windows-x64.exe").Length / 1MB, 2)
Write-Host "    Created: $DistDir\nettodo-windows-x64.exe ($SizeMB MB)"
