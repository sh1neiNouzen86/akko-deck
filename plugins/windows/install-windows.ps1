param(
    [switch]$InstallFlowPlugin,
    [switch]$BuildRelease
)

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..\..")
$InstallDir = Join-Path $env:LOCALAPPDATA "AkkoDeck\bin"

if ($BuildRelease) {
    Push-Location $RepoRoot
    cargo build --release --workspace
    Pop-Location
}

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

$ReleaseDir = Join-Path $RepoRoot "target\release"
if (-not (Test-Path (Join-Path $ReleaseDir "akko-deck.exe"))) {
    $ReleaseDir = Join-Path $RepoRoot "target\debug"
}

Copy-Item (Join-Path $ReleaseDir "akko-deck.exe") $InstallDir -Force
Copy-Item (Join-Path $ReleaseDir "akko-deck-win.exe") $InstallDir -Force

# Add to User PATH if not already present
$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($UserPath -notlike "*$InstallDir*") {
    [Environment]::SetEnvironmentVariable("Path", "$UserPath;$InstallDir", "User")
    Write-Host "Added $InstallDir to User PATH (restart terminal to pick up)."
}

if ($InstallFlowPlugin) {
    $FlowDir = Join-Path $env:APPDATA "FlowLauncher\Plugins\AkkoDeck"
    New-Item -ItemType Directory -Force -Path $FlowDir | Out-Null
    Copy-Item (Join-Path $PSScriptRoot "flow-launcher\*") $FlowDir -Force
    Write-Host "Installed Flow Launcher plugin to $FlowDir (restart Flow Launcher, type 'akko')."
}

Write-Host "Installed Akko Deck to $InstallDir"
Write-Host "  CLI / TUI : akko-deck"
Write-Host "  Win32 GUI : akko-deck-win (global hotkey: Ctrl+Alt+K)"
