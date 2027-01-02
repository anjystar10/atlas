# Packs Atlas Native for Windows with Velopack (ARCHITECTURE.md §4.5): a per-user installer (no admin prompt) into
# %LOCALAPPDATA%\AtlasNative, a Start-menu entry "Atlas Native", an uninstall entry, and the full package the
# updater applies. Every name differs from the Electron app's (src/platform/identity.rs), so both install side by
# side. Needs the vpk tool (dotnet tool install -g vpk, pinned by the workflow).
#
#   pack-windows.ps1 -Version 0.13.0 -AppDir <folder with atlas.exe> -Out <folder>
param(
  [Parameter(Mandatory)] [string] $Version,
  [Parameter(Mandatory)] [string] $AppDir,
  [Parameter(Mandatory)] [string] $Out
)
$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^\d+\.\d+(\.\d+)?$') { throw "Not a plain version: $Version" }
$icon = Join-Path $PSScriptRoot '..\..\..\..\desktop\build\icon.ico'
New-Item -ItemType Directory -Force $Out | Out-Null
vpk pack `
  --packId AtlasNative `
  --packVersion $Version `
  --packDir $AppDir `
  --mainExe atlas.exe `
  --packTitle 'Atlas Native' `
  --packAuthors 'King Anjy' `
  --icon $icon `
  --channel win `
  --runtime win-x64 `
  --outputDir $Out
if ($LASTEXITCODE -ne 0) { throw "vpk pack failed ($LASTEXITCODE)" }
Get-ChildItem $Out | Format-Table Name, Length
