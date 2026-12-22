# Checks the laptop for what building Atlas needs. By default it only looks; -Install installs what is missing.
#   powershell -ExecutionPolicy Bypass -File tools\setup-windows.ps1 [-Install]
param([switch]$Install)

$tools = @(
    @{ Name = 'Git';        Cmd = 'git';    Id = 'Git.Git' },
    @{ Name = 'GitHub CLI'; Cmd = 'gh';     Id = 'GitHub.cli' },
    @{ Name = 'Node.js 22'; Cmd = 'node';   Id = 'OpenJS.NodeJS.22' },
    @{ Name = 'Rust';       Cmd = 'rustup'; Id = 'Rustlang.Rustup' }
)
$missing = @()
foreach ($t in $tools) {
    if (Get-Command $t.Cmd -ErrorAction SilentlyContinue) { Write-Host "ok       $($t.Name)" }
    else { Write-Host "MISSING  $($t.Name)"; $missing += $t }
}

# Rust on Windows links with Microsoft's C++ tools
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$cpp = $null
if (Test-Path $vswhere) {
    $cpp = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
}
if ($cpp) { Write-Host 'ok       Visual Studio C++ build tools' } else { Write-Host 'MISSING  Visual Studio C++ build tools' }

# This copy of Atlas: Windows line endings break some of its tests
$repo = Split-Path $PSScriptRoot -Parent
if (Get-Command git -ErrorAction SilentlyContinue) {
    $endings = & git -C $repo config --get core.autocrlf
    if ($endings -eq 'false') { Write-Host 'ok       line endings' }
    else { Write-Host 'WRONG    line endings: clone again with  git clone -c core.autocrlf=false https://github.com/anjystar10/atlas' }
}
if (Get-Command gh -ErrorAction SilentlyContinue) {
    & cmd /c 'gh auth status >nul 2>&1'
    if ($LASTEXITCODE -eq 0) { Write-Host 'ok       signed in to GitHub' } else { Write-Host 'MISSING  GitHub sign-in: run  gh auth login' }
}

$ram = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)
$drive = (Get-Item $repo).PSDrive
$free = [math]::Round($drive.Free / 1GB)
Write-Host "`nRAM: $ram GB   Free on $($drive.Name): $free GB (60 GB or more is comfortable for several builders)"

if (-not $Install) {
    if ($missing.Count -or -not $cpp) { Write-Host "`nNothing was changed. Run again with -Install to install what is missing." }
    exit 0
}
foreach ($t in $missing) {
    winget install --exact --id $t.Id --source winget --accept-package-agreements --accept-source-agreements
    if ($LASTEXITCODE -ne 0) { Write-Host "FAILED   $($t.Name): install it by hand" }
}
if (-not $cpp) {
    winget install --exact --id Microsoft.VisualStudio.2022.BuildTools --source winget --accept-package-agreements --accept-source-agreements --override '--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended'
    if ($LASTEXITCODE -ne 0) { Write-Host 'FAILED   Visual Studio C++ build tools: install them by hand' }
}
Write-Host "`nClose this window, open a new one, and run the check again."
exit 0
