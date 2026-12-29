// Does Windows tell Atlas, inside Electron's main process, where a press came from? Printed as origins only. CI only.
'use strict';
const { app, BrowserWindow, dialog, screen } = require('electron');
const { spawn } = require('child_process'); const path = require('path');
const hand = require('../hand/build/Release/atlas_hand.node');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.log('FAILED: too long'); app.exit(1); }, 240000);
let seq = 0;
const out = (args, fenced) => new Promise((r) => { const p = spawn('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(__dirname, 'outside.ps1'), ...args], { windowsHide: true }); if (fenced) console.log('  fenced', hand.fence(p.pid)); let o = ''; p.stdout.on('data', (d) => (o += d)); p.stderr.on('data', (d) => (o += String(d).slice(0, 300))); p.on('close', () => r(o.trim())); });
const fresh = () => { const n = hand.notes().filter((x) => x.seq > seq); if (n.length) seq = n[n.length - 1].seq; return n.map((x) => `${x.kind}/${x.key}:o${x.origin}d${x.device}b${x.box}${x.text ? '"' + x.text + '"' : ''}@${x.x},${x.y}`).join(' '); };
app.whenReady().then(async () => {
  app.setAccessibilitySupportEnabled(true);
  console.log('watching', hand.start(), 'far', hand.far(), 'scale', screen.getPrimaryDisplay().scaleFactor);
  const w = new BrowserWindow({ x: 100, y: 100, width: 400, height: 300, frame: false, alwaysOnTop: true });
  await w.loadURL('data:text/html,<body style="margin:0"><button id=b style="position:absolute;left:20px;top:100px;width:200px;height:80px">Probe</button><script>l=[];for(const n of ["mousedown","click","keydown"])addEventListener(n,e=>l.push(n+":"+e.isTrusted+":"+e.detail+":"+e.screenX+","+e.screenY),true);b.focus()</script>');
  w.show(); w.focus(); await sleep(1500);
  const h = w.getNativeWindowHandle().readBigInt64LE(0).toString(), at = ['-x', '220', '-y', '240', '-window', h];
  const page = () => w.webContents.executeJavaScript('l.splice(0).join(" ")');
  for (const [how, what, fenced] of [['made', 'click'], ['made', 'enter'], ['posted', 'click'], ['posted-child', 'click'], ['posted', 'enter'], ['posted-child', 'enter'], ['sent', 'click'], ['sent-child', 'click'], ['sent', 'enter'], ['tree', 'invoke'], ['made', 'click', 1], ['posted', 'click', 1], ['sent', 'enter', 1], ['tree', 'invoke', 1]]) {
    const r = await out(['-how', how, '-what', what, '-name', 'Probe', ...at], fenced); await sleep(400);
    console.log(`${how} ${what}${fenced ? ' fenced' : ''}: ${r} | notes ${fresh()} | page ${await page()}`);
  }
  for (const [how, what] of [['made', 'enter'], ['made', 'click'], ['tree', 'invoke']]) {
    let done = false; const q = dialog.showMessageBox(w, { type: 'warning', buttons: ['Probe Yes', 'Cancel'], defaultId: 0, cancelId: 1, title: 'ProbeBox', message: 'Probe?' }).then((r) => { done = true; return r; });
    let n = 0; for (let i = 0; i < 40 && !n; i++) { await sleep(50); n = hand.watchBoxes(); }
    await sleep(700); console.log('boxes', n);
    const find = `Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes; Add-Type -Name D -Namespace X -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); [DllImport("user32.dll")] public static extern IntPtr FindWindow(string c, string t);'; [void][X.D]::SetProcessDPIAware(); $h = [X.D]::FindWindow('#32770', 'ProbeBox'); $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), 'Probe Yes'; $b = [System.Windows.Automation.AutomationElement]::FromHandle($h).FindFirst('Descendants', $c); $r = $b.Current.BoundingRectangle; "$h $([int]($r.X + $r.Width / 2)) $([int]($r.Y + $r.Height / 2)) $($b.Current.ClassName)"`;
    const f = await new Promise((r) => { const p = spawn('powershell.exe', ['-NoProfile', '-Command', find]); let o = ''; p.stdout.on('data', (d) => (o += d)); p.stderr.on('data', (d) => (o += d)); p.on('close', () => r(o.trim())); });
    const [bh, bx, by] = f.split(' '); const r = await out(['-how', how, '-what', what, '-name', 'Probe Yes', '-x', bx, '-y', by, '-window', bh]); await sleep(500);
    console.log(`box ${f.slice(0, 200)} | ${how} ${what}: ${r} | answered ${done} | notes ${fresh()}`);
    if (!done) { await out(['-how', 'tree', '-what', 'invoke', '-name', 'Cancel', '-window', bh]); } console.log('response', (await q).response);
  }
  // what a fenced program can still do
  const gui = await new Promise((r) => { const p = spawn('powershell.exe', ['-NoProfile', '-Command', "Start-Sleep -m 500; 'clip' | Set-Clipboard; \"clip=$(Get-Clipboard)\"; $n = Start-Process notepad -PassThru; Start-Sleep 4; $n.Refresh(); \"notepad window=$($n.MainWindowHandle -ne 0) windows seen=$(@(Get-Process | ? MainWindowTitle).Count)\"; Stop-Process -Id $n.Id; node -v; cmd /c start /b /wait cmd /c echo nested; python -c \"import tkinter as t; r=t.Tk(); r.update(); print('tk ok'); r.destroy()\"; (New-Object -ComObject Shell.Application).Windows().Count"]); console.log('fenced', hand.fence(p.pid)); let o = ''; p.stdout.on('data', (d) => (o += d)); p.stderr.on('data', (d) => (o += String(d).slice(0, 400))); p.on('close', () => r(o.trim())); });
  console.log('GUI use when fenced: ' + gui.replace(/\s*\n/g, ' ; '));
  app.exit(0);
}).catch((e) => { console.log('FAILED ' + e.stack); app.exit(1); });
