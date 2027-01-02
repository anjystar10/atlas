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

# On a PC without Atlas the installer itself crashes now and then with this very code, before it writes anything (electron-builder's own code, docs/rewrite/v127.md):
# then, and only then, it is run again. Anything else it ends with, or a crash that left something behind, is a fault. $run runs it once and gives what it ended
# with; $there says whether Atlas is installed. Gives the number of tries.
$knownCrash = -1073741819; $mostTries = 6
function Install-Atlas([scriptblock]$run, [scriptblock]$there) {
  foreach ($try in 1..$mostTries) {
    $code = & $run
    if ($code -eq 0) { return $try }
    if ($code -ne $knownCrash) { throw "the installer ended with $code (try $try)" }
    if (& $there) { throw "the installer crashed after it had begun to install (try $try)" }
    Write-Host "::warning::try ${try}: the installer crashed as it is known to on a PC without Atlas ($code)"
  }
  throw "the installer crashed $mostTries times"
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
  # and the installer's tries: [what it ends with, each time], is something installed after a crash, the tries it takes (0: it must fail)
  foreach ($c in @(@(@(0), $false, 1), @(@($knownCrash, $knownCrash, 0), $false, 3), @(@(1, 0), $false, 0), @(@(-1073740791, 0), $false, 0), @(@($knownCrash, 0), $true, 0), @((@($knownCrash) * 9), $false, 0))) {
    $script:ends = [System.Collections.Generic.Queue[int]]::new([int[]]$c[0]); $installed = $c[1]
    $tries = try { Install-Atlas { $script:ends.Dequeue() } { $installed } } catch { 0 }
    if ($tries -ne $c[2]) { throw "an installer that ends with $($c[0] -join ', ') took $tries tries, not $($c[2])" }
  }
  Write-Host 'ok: only the known crash, with nothing installed, is tried again'
}

if ($Setup) {
  $programs = "$env:LOCALAPPDATA\Programs"
  function Find-Atlas { Get-ChildItem $programs -Recurse -Filter Atlas.exe -ErrorAction SilentlyContinue | Select-Object -First 1 }
  if (Find-Atlas) { throw 'Atlas is installed here already, so this would prove nothing' }
  $before = @(Get-ChildItem $programs -ErrorAction SilentlyContinue).Count
  # (after a crash it waits a moment: an installer can end before Windows shows its files)
  $tries = Install-Atlas { (Start-Process $Setup '/S' -Wait -PassThru).ExitCode } { Start-Sleep 8; @(Get-ChildItem $programs -ErrorAction SilentlyContinue).Count -ne $before }
  $said = "The installer: $tries $(if ($tries -eq 1) { 'try' } else { 'tries' }) (only the known crash, with nothing installed, is tried again; at most $mostTries)`n"
  if ($env:GITHUB_STEP_SUMMARY) { $said | Out-File -Append -Encoding utf8 $env:GITHUB_STEP_SUMMARY }
  Write-Host $said
  foreach ($n in 1..60) { $exe = Find-Atlas; if ($exe) { break }; Start-Sleep 1 }
  if (-not $exe) { throw 'it did not install' }
  if ((Get-FileHash (Join-Path $exe.DirectoryName $inApp)).Hash -ne (Get-FileHash (Join-Path $packed $inApp)).Hash) { throw 'another part was installed' }
  Assert-Rust $exe.FullName 'the installed app'
}
