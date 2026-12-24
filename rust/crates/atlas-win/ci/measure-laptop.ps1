# What does the HUD cost on this PC, drawn by the graphics chip and by the processor? (REVIEW.md P7-R2, R14-R1)
#
# Six runs: each renderer with the HUD as it is, holding still (less motion), and without its three rings. In each, one
# reading a second of memory and processor time, always of the process started here, by its number: an installed Atlas is
# never what gets measured. Each run is its own Atlas with stand-in data (--ephemeral): it saves nothing and doesn't
# touch your settings.
#
# Before: plug the laptop in, close what you can, and leave the mouse alone. The Atlas window has to stay in view: a
# covered window stops drawing, and then the run says it doesn't count.
#
#   powershell -ExecutionPolicy Bypass -File measure-laptop.ps1 <path to atlas.exe> [-Seconds 60] [-Out <folder>]
param(
  [Parameter(Mandatory = $true)][string]$Bin,
  [int]$Seconds = 60,
  [string]$Out = (Join-Path $env:TEMP 'atlas-measure'),
  [string[]]$Renderers = @('gpu', 'cpu'),
  # fail if the HUD as it is holds this many MB more at the end than after 5 s (P7-R2: new outlines every frame did)
  [int]$MaxGrowth = 0
)
$ErrorActionPreference = 'Stop'
$Bin = (Resolve-Path $Bin).Path
New-Item -ItemType Directory -Force -Path $Out | Out-Null
Remove-Item Env:SLINT_BACKEND -ErrorAction SilentlyContinue   # it would override --renderer

$cases = @(
  @{ name = 'as it is'; args = @() },
  @{ name = 'less motion'; args = @('--less-motion') },
  @{ name = 'no rings'; args = @('--no-rings') }
)

# Private memory actually in RAM: only this counter has it, looked up by process number, never by name.
function Get-PrivateInRam([int]$Id) {
  $row = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$Id"
  if (-not $row) { throw "Windows has no memory counter for process $Id" }
  [math]::Round($row.WorkingSetPrivate / 1MB, 1)
}

# What the process holds on the graphics chip (dedicated and shared). A PC without the counter gives nothing.
function Get-OnChip([int]$Id) {
  try {
    $c = Get-Counter "\GPU Process Memory(pid_$($Id)_*)\Local Usage" -ErrorAction Stop
    [math]::Round(($c.CounterSamples | Measure-Object CookedValue -Sum).Sum / 1MB, 1)
  } catch { $null }
}

$script:grew = @()
$rows = foreach ($renderer in $Renderers) {
  foreach ($case in $cases) {
    $label = "$renderer, $($case.name)"
    $slug = "$renderer-$($case.name -replace ' ', '-')"
    $frames = Join-Path $Out "$slug.frames.txt"
    Remove-Item $frames -ErrorAction SilentlyContinue
    $env:ATLAS_FRAMES = $frames
    $p = Start-Process -FilePath $Bin -ArgumentList (@('--ephemeral', '--hud', '--demo', '--renderer', $renderer) + $case.args) -PassThru
    [void]$p.Handle   # keeps the process number ours, and its times readable, even if it ends early
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $samples = New-Object Collections.Generic.List[object]
    try {
      foreach ($s in 1..$Seconds) {
        $wait = $s * 1000 - $clock.ElapsedMilliseconds
        if ($wait -gt 0) { Start-Sleep -Milliseconds $wait }
        $p.Refresh()
        if ($p.HasExited) { throw "${label}: Atlas ended by itself after $s s (exit code $($p.ExitCode))" }
        $samples.Add([pscustomobject]@{
          second = [math]::Round($clock.Elapsed.TotalSeconds, 2)
          committed_mb = [math]::Round($p.PrivateMemorySize64 / 1MB, 1)
          in_ram_mb = [math]::Round($p.WorkingSet64 / 1MB, 1)
          processor_ms = [math]::Round($p.TotalProcessorTime.TotalMilliseconds)
        })
      }
      $private = Get-PrivateInRam $p.Id
      $chip = Get-OnChip $p.Id
    } finally {
      Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
      $env:ATLAS_FRAMES = $null
    }
    $samples | Export-Csv -NoTypeInformation -Path (Join-Path $Out "$slug.csv")

    # processor use after the first five seconds (starting up is another question), in % of one core
    $from = $samples | Where-Object second -ge ([math]::Min(5, $Seconds / 2)) | Select-Object -First 1
    $to = $samples[$samples.Count - 1]
    $cpu = if ($to.second -gt $from.second) { ($to.processor_ms - $from.processor_ms) / (($to.second - $from.second) * 10) } else { 0 }
    # one line for each second in view, with the frames drawn so far
    $seen = @(if (Test-Path $frames) { Get-Content $frames | ForEach-Object { [int64]$_ } })
    $drawn = if ($seen.Count -gt 1) { ($seen[-1] - $seen[0]) / ($seen.Count - 1) } else { 0 }
    $still = $case.args -contains '--less-motion'
    $counts = ($seen.Count -ge ($Seconds - 4) * 0.8) -and ($still -or $drawn -ge 5)
    $growth = $to.committed_mb - $from.committed_mb
    if ($MaxGrowth -gt 0 -and $growth -gt $MaxGrowth) { $script:grew += "${label}: $growth MB more than after 5 s (limit $MaxGrowth)" }
    $mid = $samples[[int][math]::Floor($samples.Count / 2)]
    [pscustomobject]@{
      run = $label
      'MB committed, first' = $samples[0].committed_mb
      'halfway' = $mid.committed_mb
      'last' = $to.committed_mb
      'MB private in RAM' = $private
      'MB on the chip' = if ($null -eq $chip) { '-' } else { $chip }
      '% of one core' = [math]::Round($cpu, 1)
      'frames a second' = [math]::Round($drawn, 1)
      'counts' = if ($counts) { 'yes' } else { "NO: in view only $($seen.Count) of $Seconds s, or not moving" }
    }
  }
}
$rows | Export-Csv -NoTypeInformation -Path (Join-Path $Out 'summary.csv')
$rows | Format-Table -AutoSize | Out-String -Width 220 | Write-Host
Write-Host "One reading a second for each run: $Out"
if ($rows | Where-Object counts -ne 'yes') { Write-Host 'Some runs do not count: Atlas was covered, hidden or not moving. Run it again with its window in view.' }
if ($script:grew) { throw "The HUD's memory grows: $($script:grew -join '; ')" }
