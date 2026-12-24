# Windows' own voices read lines into WAV files (no sound is played). Used by prepare.py.
param([string]$Lines, [string]$Out)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer
$voices = @($s.GetInstalledVoices() | Where-Object { $_.Enabled -and $_.VoiceInfo.Culture.Name -like 'en*' } | ForEach-Object { $_.VoiceInfo.Name })
if (-not $voices) { exit 3 }
$f = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(16000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)
$n = 0
foreach ($r in Get-Content -LiteralPath $Lines -Encoding UTF8) {
    $i, $t = $r -split "`t", 2
    $s.SelectVoice($voices[$n % $voices.Count]); $s.Rate = ($n % 5) - 2
    $s.SetOutputToWaveFile((Join-Path $Out "$i.other.wav"), $f)
    $s.Speak($t); $n++
}
$s.SetOutputToNull(); $s.Dispose()
