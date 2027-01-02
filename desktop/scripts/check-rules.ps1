# Does the packed app answer the shared rules from Rust? And the same app as its installer puts it on a PC? For desktop.yml, before anything is published,
# and for pc-rules.yml. Anything else ends in an error, which stops the job: nothing is published. Run in desktop/, after electron-builder.
#   -Setup <file>   also install this installer (silently, on GitHub's machine) and ask the installed app
#   -Breaks         also take the part away, and break it: the app must open, and this check must notice
param([string]$Setup = '', [switch]$Breaks)
$ErrorActionPreference = 'Stop'
$inApp = 'resources\app.asar.unpacked\rulecore\build\atlas_rules.node'; $packed = 'dist\win-unpacked'; $shots = Join-Path $env:RUNNER_TEMP 'rules-shots'
# what the PC's JavaScript answers, as the cases to hold the app to
$cases = Join-Path $env:RUNNER_TEMP 'rules-cases.jsonl'; node --no-warnings test/rulecases.mjs 120 $cases; if ($LASTEXITCODE -ne 0) { throw 'the cases could not be made' }
$env:ATLAS_RULES = ''; $env:ATLAS_STEPS = ''; $env:ATLAS_PCTEST = ''; $env:ATLAS_SHOT = Join-Path $shots 'shot.png'; $env:ATLAS_RULES_CHECK = $cases

function Start-Atlas($exe, $how) {
  Remove-Item -Recurse -Force $shots -ErrorAction SilentlyContinue; New-Item -ItemType Directory $shots | Out-Null
  $env:ATLAS_DATA = Join-Path $env:RUNNER_TEMP "atlas-rules-$($how -replace ' ', '-')"; New-Item -ItemType Directory -Force $env:ATLAS_DATA | Out-Null; Set-Content (Join-Path $env:ATLAS_DATA 'MADE-UP-DATA') ''   # (the mark without which the installed app won't start on other data: netguard.js)
  $p = Start-Process $exe -PassThru -RedirectStandardOutput "$shots\out.txt" -RedirectStandardError "$shots\err.txt"
  if (-not $p.WaitForExit(120000)) { Stop-Process -Id $p.Id -Force; throw "$how`: it did not finish" }
  if (-not (Test-Path "$shots\shot-0.png")) { Get-Content "$shots\*.txt" | Out-Host; throw "$how`: the page never opened" }
  $found = @{}
  foreach ($l in Get-Content "$shots\out.txt") { if ($l -match '^\[rules\] (main|page) (\{.*\})$') { $found[$Matches[1]] = $Matches[2] | ConvertFrom-Json; Write-Host "$how $l" } }
  $found
}
# Rust answered every case, the same as the JavaScript, and never had to be stood in for
function Test-Rust($r) { foreach ($w in 'main', 'page') { $s = $r[$w]; if (-not $s -or -not $s.loaded -or $s.cases -lt 1000 -or $s.answered -ne $s.cases -or $s.wrong -ne 0 -or $s.fallbacks -ne 0 -or $s.differed -ne 0) { return $false } }; $true }
function Assert-Rust($exe, $how) {
  if (-not (Test-Path (Join-Path (Split-Path $exe) $inApp))) { throw "$how`: the Rust rules are not in it" }
  $r = Start-Atlas $exe $how
  if (-not (Test-Rust $r)) { throw "$how did not answer from Rust" }
  # the page used Rust by itself too, before anyone asked: more answers than there were cases
  if ($r['page'].rust -le $r['page'].cases) { throw "$how`: the page never used Rust on its own" }
  $s = "### The Rust rules in $how`: Rust answered`n| | main | page |`n|---|---|---|`n| loaded in | $([math]::Round($r['main'].loadMs,1)) ms | $([math]::Round($r['page'].loadMs,1)) ms |`n| one answer, on average | $($r['main'].usEach) us | $($r['page'].usEach) us |`n| cases, all the same | $($r['main'].cases) | $($r['page'].cases) |`n`nThe part: $([math]::Round((Get-Item (Join-Path (Split-Path $exe) $inApp)).Length/1MB,2)) MB`n"
  if ($env:GITHUB_STEP_SUMMARY) { $s | Out-File -Append -Encoding utf8 $env:GITHUB_STEP_SUMMARY }
  Write-Host $s
}

Assert-Rust (Join-Path $packed 'Atlas.exe') 'the packed app'

if ($Breaks) {
  $part = Join-Path $packed $inApp; $keep = Join-Path $env:RUNNER_TEMP 'keep.node'; Copy-Item $part $keep -Force
  foreach ($how in 'missing', 'broken') {
    if ($how -eq 'missing') { Remove-Item $part } else { Set-Content $part 'not a program' }
    $r = Start-Atlas (Join-Path $packed 'Atlas.exe') $how
    if (Test-Rust $r) { throw "$how`: the check did not notice" }
    if ($r['page'].loaded -or $r['main'].loaded -or $r['page'].js -lt 1) { throw "$how`: it doesn't say that the JavaScript answered" }
    Write-Host "ok: $how is noticed"
  }
  Copy-Item $keep $part -Force
}

if ($Setup) {
  # (on a PC without Atlas the installer itself crashes now and then, before it writes anything: electron-builder's own code, docs/rewrite/v127.md)
  foreach ($try in 1..6) {
    $i = Start-Process $Setup '/S' -Wait -PassThru; Write-Host "try ${try}: the installer ended with $($i.ExitCode)"
    if ($i.ExitCode -eq 0) { break }
    Write-Host "::warning::try ${try}: the installer crashed ($($i.ExitCode))"; Start-Sleep 8
  }
  if ($i.ExitCode -ne 0) { throw 'the installer never ended well' }
  foreach ($n in 1..60) { $exe = Get-ChildItem "$env:LOCALAPPDATA\Programs" -Recurse -Filter Atlas.exe -ErrorAction SilentlyContinue | Select-Object -First 1; if ($exe) { break }; Start-Sleep 1 }
  if (-not $exe) { throw 'it did not install' }
  if ((Get-FileHash (Join-Path $exe.DirectoryName $inApp)).Hash -ne (Get-FileHash (Join-Path $packed $inApp)).Hash) { throw 'another part was installed' }
  Assert-Rust $exe.FullName 'the installed app'
}
