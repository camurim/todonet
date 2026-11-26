# NetTodo Windows Installer / Uninstaller (PowerShell)
# Supports both User-level (default, no Admin) and System-level (Admin) installation.

param(
    [ValidateSet("User", "System")]
    [string]$Scope = "User",
    [switch]$Uninstall,
    [switch]$DesktopShortcut
)

$ErrorActionPreference = "Stop"

$AppName = "NetTodo"
$ExeName = "nettodo.exe"
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path

if ($Scope -eq "System") {
    $IsAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
        [Security.Principal.WindowsBuiltInRole]::Administrator
    )
    if (-not $IsAdmin) {
        throw "System-wide installation requires an elevated (Administrator) PowerShell."
    }
    $InstallDir = Join-Path $env:ProgramFiles $AppName
    $StartMenuDir = Join-Path $env:ProgramData "Microsoft\Windows\Start Menu\Programs"
    $DesktopDir = [Environment]::GetFolderPath("CommonDesktopDirectory")
    $PathTarget = "Machine"
} else {
    $InstallDir = Join-Path $env:LOCALAPPDATA "Programs\$AppName"
    $StartMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
    $DesktopDir = [Environment]::GetFolderPath("Desktop")
    $PathTarget = "User"
}

$StartMenuLink = Join-Path $StartMenuDir "$AppName.lnk"
$DesktopLink = Join-Path $DesktopDir "$AppName.lnk"

function Update-PathEntry([string]$Dir, [string]$Target, [bool]$Remove) {
    $Current = [Environment]::GetEnvironmentVariable("Path", $Target)
    $Parts = @()
    if ($Current) {
        $Parts = $Current.Split(";") | Where-Object { $_ -and $_.Trim() -ne "" }
    }
    $Filtered = $Parts | Where-Object { $_.TrimEnd("\") -ine $Dir.TrimEnd("\") }
    if (-not $Remove) {
        $Filtered = @($Filtered) + $Dir
    }
    [Environment]::SetEnvironmentVariable("Path", ($Filtered -join ";"), $Target)
}

function New-Shortcut([string]$LinkPath, [string]$TargetExe, [string]$IconPath) {
    $Shell = New-Object -ComObject WScript.Shell
    $Shortcut = $Shell.CreateShortcut($LinkPath)
    $Shortcut.TargetPath = $TargetExe
    $Shortcut.WorkingDirectory = Split-Path -Parent $TargetExe
    $Shortcut.Description = "Portable retro Todo.txt manager inspired by The Net (1995)"
    if (Test-Path $IconPath) {
        $Shortcut.IconLocation = $IconPath
    }
    $Shortcut.Save()
}

if ($Uninstall) {
    Write-Host "==> Uninstalling $AppName ($Scope scope)..."
    if (Test-Path $StartMenuLink) { Remove-Item $StartMenuLink -Force }
    if (Test-Path $DesktopLink) { Remove-Item $DesktopLink -Force }
    if (Test-Path $InstallDir) { Remove-Item $InstallDir -Recurse -Force }
    Update-PathEntry -Dir $InstallDir -Target $PathTarget -Remove $true
    Write-Host "==> $AppName removed."
    exit 0
}

$SrcExe = Join-Path $ScriptDir "dist\nettodo-windows-x64.exe"
if (-not (Test-Path $SrcExe)) {
    $AltExe = Join-Path $ScriptDir "target\x86_64-pc-windows-msvc\release\nettodo.exe"
    if (Test-Path $AltExe) {
        $SrcExe = $AltExe
    } else {
        Write-Host "==> Windows binary not found. Running .\build.ps1..."
        & (Join-Path $ScriptDir "build.ps1")
    }
}

$SrcIcon = Join-Path $ScriptDir "assets\icon.ico"

Write-Host "==> Installing $AppName ($Scope scope) into $InstallDir..."
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
$TargetExe = Join-Path $InstallDir $ExeName
$TargetIcon = Join-Path $InstallDir "icon.ico"

Copy-Item $SrcExe $TargetExe -Force
if (Test-Path $SrcIcon) {
    Copy-Item $SrcIcon $TargetIcon -Force
}

New-Shortcut -LinkPath $StartMenuLink -TargetExe $TargetExe -IconPath $TargetIcon
if ($DesktopShortcut) {
    New-Shortcut -LinkPath $DesktopLink -TargetExe $TargetExe -IconPath $TargetIcon
}

Update-PathEntry -Dir $InstallDir -Target $PathTarget -Remove $false

Write-Host "    Binary:     $TargetExe"
Write-Host "    Start Menu: $StartMenuLink"
if ($DesktopShortcut) {
    Write-Host "    Desktop:    $DesktopLink"
}
Write-Host "==> $AppName installed successfully!"
