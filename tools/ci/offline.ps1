# On a Windows CI machine: from here on the programs the tests use and start can't leave it (Windows' firewall; connections within the machine aren't touched by it). It covers what
# a guard inside the code can't: helper programs, raw sockets, anything new (docs/rewrite/netguard.md). Download everything first. It fails if the door isn't really shut.
$ErrorActionPreference = 'Stop'
# only on a machine GitHub lends for one job, by several signs: on his PC these rules would stay, and cut off Node, Python and his own Atlas
$signs = @{ 'GITHUB_ACTIONS' = ($env:GITHUB_ACTIONS -eq 'true'); 'github-hosted' = ($env:RUNNER_ENVIRONMENT -eq 'github-hosted'); 'a run' = [bool]$env:GITHUB_RUN_ID; 'its work folder' = ($env:RUNNER_TEMP -and (Test-Path $env:RUNNER_TEMP)); 'its user' = ($env:USERNAME -eq 'runneradmin'); 'its tools' = (Test-Path 'C:\hostedtoolcache') }
$missing = @($signs.Keys | Where-Object { -not $signs[$_] }); if ($missing.Count) { throw "not a GitHub machine ($($missing -join ', ')): nothing was changed" }
Set-NetFirewallProfile -All -Enabled True -DefaultOutboundAction Allow
$root = Split-Path (Split-Path $PSScriptRoot)
$programs = @((Get-Command node, python, powershell, pwsh, curl.exe, gh, git -ErrorAction SilentlyContinue).Source)
$programs += Get-ChildItem "$root\desktop\node_modules\electron\dist\electron.exe", "$root\desktop\dist\win-unpacked\*.exe", "$env:LOCALAPPDATA\Programs\*\Atlas.exe" -ErrorAction SilentlyContinue | ForEach-Object FullName
$programs += "$env:LOCALAPPDATA\Programs\atlas-desktop\Atlas.exe", "$env:LOCALAPPDATA\Programs\Atlas\Atlas.exe"   # (where the installer puts it, later)
foreach ($p in $programs | Where-Object { $_ } | Sort-Object -Unique) { New-NetFirewallRule -DisplayName "tests stay here: $p" -Direction Outbound -Action Block -Profile Any -Program $p | Out-Null; "shut: $p" }
$try = "const net=require('net');const t=(h,p)=>new Promise(r=>{const s=net.connect(p,h);s.setTimeout(6000,()=>{s.destroy();r('no answer')});s.on('connect',()=>{s.destroy();r('through')});s.on('error',e=>r(e.code))});" +
  "(async()=>{const s=net.createServer(c=>c.end()).listen(0,'127.0.0.1');await new Promise(r=>s.on('listening',r));const here=await t('127.0.0.1',s.address().port),out=await t('1.1.1.1',443);console.log('this machine: '+here+', the internet: '+out);process.exit(here==='through'&&out!=='through'?0:1)})()"
node -e $try
if ($LASTEXITCODE -ne 0) { throw 'the door is not shut (or this machine is out of reach too)' }
