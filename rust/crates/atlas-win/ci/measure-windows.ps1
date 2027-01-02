# Measures the native app on Windows: RAM (private working set and working set), CPU (TotalProcessorTime over a
# window) with the window shown, then after it hides to the tray (--hide-after), plus the first frame (written by
# the app itself through ATLAS_MEASURE). Same steps as measure-linux.sh.
#
# usage: measure-windows.ps1 <atlas.exe> <out dir> [extra app args...]
param([string]$Bin, [string]$Out, [Parameter(ValueFromRemainingArguments = $true)][string[]]$Extra)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$settle = 8; $window = 10; $hideAt = $settle + $window + 2
$first = Join-Path $Out 'first-frame.jsonl'
Remove-Item $first -ErrorAction SilentlyContinue
$env:ATLAS_MEASURE = $first
$env:ATLAS_LAUNCH_NS = [string]([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() * 1000000)
# with COVER=1 a black window over the whole screen covers it instead of it hiding; the "hidden" numbers are the
# covered ones. (Not Notepad: started from a script it doesn't open maximised.)
$hide = if ($env:COVER) { @() } else { @('--hide-after', "$hideAt") }
$p = Start-Process -FilePath (Resolve-Path $Bin) -ArgumentList (@('--ephemeral') + $hide + $Extra) -PassThru
function Mem($p) { $p.Refresh(); # by process number: a name would also find another Atlas (R14-R2)
  $c = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($p.Id)"
  if (-not $c) { throw "Windows has no memory counter for process $($p.Id)" }
  $priv = $c.WorkingSetPrivate / 1MB
  return @([math]::Round($priv, 1), [math]::Round($p.WorkingSet64 / 1MB, 1)) }
function Cpu($p, $s) { $p.Refresh(); $a = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep -Seconds $s; $p.Refresh()
  $b = $p.TotalProcessorTime.TotalMilliseconds; return [math]::Round(($b - $a) / ($s * 10), 2) }
# what is on top of Atlas, for the log: one line per visible window from the top down to Atlas's own
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class Z {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; }
  [DllImport("user32.dll")] public static extern IntPtr GetTopWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint c);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
}
'@
function Windows-Above($id) {
  $h = [Z]::GetTopWindow([IntPtr]::Zero)
  while ($h -ne [IntPtr]::Zero) {
    if ([Z]::IsWindowVisible($h)) {
      $r = New-Object Z+R; [void][Z]::GetWindowRect($h, [ref]$r); $o = 0; [void][Z]::GetWindowThreadProcessId($h, [ref]$o)
      $n = New-Object Text.StringBuilder 100; [void][Z]::GetClassName($h, $n, 100)
      "window: $n pid $o ex-style 0x$([Z]::GetWindowLong($h, -20).ToString('X')) at $($r.L),$($r.T) to $($r.Rt),$($r.B)$(if ($o -eq $id) {'  <- Atlas'})"
      if ($o -eq $id) { return }
    }
    $h = [Z]::GetWindow($h, 2)
  }
}
Start-Sleep -Seconds $settle
$m1 = Mem $p; $c1 = Cpu $p $window
$cover = if ($env:COVER) {
  $form = "Add-Type -AssemblyName System.Windows.Forms; `$f = New-Object Windows.Forms.Form; `$f.FormBorderStyle = 'None'; " +
    "`$f.BackColor = 'Black'; `$f.WindowState = 'Maximized'; `$f.TopMost = `$true; [void]`$f.ShowDialog()"
  Start-Process powershell -ArgumentList '-NoProfile', '-Command', "`"$form`"" -PassThru; Start-Sleep -Seconds 8
  Windows-Above $p.Id | ForEach-Object { Write-Host $_ }
}
Start-Sleep -Seconds ($hideAt - $settle - $window + 3)
$m2 = Mem $p; $c2 = Cpu $p $window
$threads = (Get-Process -Id $p.Id).Threads.Count
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
if ($cover) { Stop-Process -Id $cover.Id -Force -ErrorAction SilentlyContinue }
$ff = if (Test-Path $first) { Get-Content $first -TotalCount 1 } else { '{}' }
$json = "{`"os`":`"windows`",`"private_ws_shown_mb`":$($m1[0]),`"ws_shown_mb`":$($m1[1]),`"cpu_shown_pct`":$c1,`"private_ws_hidden_mb`":$($m2[0]),`"ws_hidden_mb`":$($m2[1]),`"cpu_hidden_pct`":$c2,`"threads`":$threads,`"first_frame`":$ff}"
Set-Content -Path (Join-Path $Out 'measure.json') -Value $json
Write-Output $json
