// Diagnosis only, never merge: how long a PowerShell takes here, for a script this PC has and hasn't seen. Nothing is clicked or typed.
'use strict';
const { spawnSync } = require('child_process'), fs = require('fs'), path = require('path');
const t = (name, s) => {
  const at = Date.now(), r = spawnSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-EncodedCommand', Buffer.from(`$ProgressPreference='SilentlyContinue'; $b=Get-Date; ${s}; 'inside ' + [int]((Get-Date)-$b).TotalMilliseconds + ' began ' + [int64]($b.ToUniversalTime()-[datetime]'1970-01-01').TotalMilliseconds`, 'utf16le').toString('base64')], { encoding: 'utf8', timeout: 120000 });
  const began = Number((/began (\d+)/.exec(r.stdout) || [])[1]); console.log(`${name.padEnd(34)} ${String(Date.now() - at).padStart(6)} ms; first line after ${began - at} ms; ${(/inside \d+/.exec(r.stdout) || ['?'])[0]} ms ${r.error || ''} ${String(r.stderr).slice(0, 200)}`);
  return Date.now() - at;
};
let n = 0; const u = () => `T${process.pid}x${++n}`, type = (k) => `Add-Type -TypeDefinition 'public static class ${k} { public static int A() { return 1; } }'`;
const all = [];
all.push(t('plain, new text', `$x='${u()}'`)); const same = type(u());
all.push(t('compiles, new text', same), t('the same again', same), t('compiles, new text 2', type(u())), t('Forms, new text', `Add-Type -AssemblyName System.Windows.Forms; '${u()}'`), t('plain, new text 2', `$x='${u()}'`));
const guard = fs.readFileSync(path.join(__dirname, '..', 'pcguard.js'), 'utf8'), source = /const SOURCE = `([\s\S]*?)`;/.exec(guard)[1].replace(/\\\\/g, '\\');
for (const i of [1, 2]) all.push(t('pcguard\'s class, compiled only ' + i, `$s=@'\n${source}// ${u()}\n'@\ntry { Add-Type -TypeDefinition $s } catch { 'no' }`));
console.log(all.some((x) => x > 15000) ? 'SLOW MACHINE' : 'quick machine');
