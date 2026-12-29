// Does Windows tell Atlas, inside Electron's main process, where a press came from? Printed as origins only. CI only.
'use strict';
const { app, BrowserWindow, dialog, screen } = require('electron');
const { spawn } = require('child_process'); const path = require('path');
const hand = require('../hand/build/atlas_hand.node');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.log('FAILED: too long'); app.exit(1); }, 240000);
let seq = 0;
const out = (args, fenced) => new Promise((r) => { const p = spawn('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(__dirname, 'outside.ps1'), ...args], { windowsHide: true }); if (fenced) console.log('  fenced', hand.fence(p.pid)); let o = ''; p.stdout.on('data', (d) => (o += d)); p.stderr.on('data', (d) => (o += String(d).slice(0, 300))); p.on('close', () => r(o.trim())); });
const fresh = () => { const n = hand.notes().filter((x) => x.seq > seq); if (n.length) seq = n[n.length - 1].seq; return n.map((x) => `${x.kind}/${x.key}:o${x.origin}d${x.device}b${x.box}${x.text ? '"' + x.text + '"' : ''}@${x.x},${x.y}`).join(' '); };
app.commandLine.appendSwitch('force-renderer-accessibility');
app.whenReady().then(async () => {
  app.setAccessibilitySupportEnabled(true);
  console.log('watching', hand.start(), 'far', hand.far(), 'scale', screen.getPrimaryDisplay().scaleFactor);
  const w = new BrowserWindow({ x: 100, y: 100, width: 400, height: 300, frame: false, alwaysOnTop: true });
  await w.loadURL('data:text/html,<body style="margin:0"><button id=b style="position:absolute;left:20px;top:100px;width:200px;height:80px">Probe</button><script>l=[];for(const n of ["mousedown","click","keydown"])addEventListener(n,e=>l.push(n+":"+e.isTrusted+":"+e.detail+":"+e.screenX+","+e.screenY),true);b.focus()</script>');
  w.show(); w.focus(); await sleep(1500);
  const h = w.getNativeWindowHandle().readBigInt64LE(0).toString(), at = ['-x', '220', '-y', '240', '-window', h];
  const page = () => w.webContents.executeJavaScript('l.splice(0).join(" ")');
  for (const [how, what, fenced] of [['acc', 'invoke'], ['acc', 'invoke', 1]]) {
    const r = await out(['-how', how, '-what', what, '-name', 'Probe', ...at], fenced); await sleep(400);
    console.log(`${how} ${what}${fenced ? ' fenced' : ''}: ${r} | notes ${fresh()} | page ${await page()}`);
  }
  // what the group costs a program he uses: an icon by the clock, the taskbar, handing a page to a browser that's open
  const gui = (fenced) => new Promise((r) => { const p = spawn('powershell.exe', ['-NoProfile', '-Command', "Start-Sleep -m 600; Add-Type -Name T -Namespace N -MemberDefinition '[DllImport(\"user32.dll\")] public static extern IntPtr FindWindow(string c, string t); [DllImport(\"user32.dll\")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l); [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct D { public int cb; public IntPtr h; public uint id, f, m; public IntPtr icon; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string tip; } [DllImport(\"shell32.dll\", CharSet = CharSet.Unicode)] public static extern bool Shell_NotifyIcon(uint a, ref D d);'; Add-Type -AssemblyName System.Windows.Forms, System.Drawing; $t = [N.T]::FindWindow('Shell_TrayWnd', $null); $f = New-Object System.Windows.Forms.Form; $h = $f.Handle; $d = New-Object N.T+D; $d.cb = [Runtime.InteropServices.Marshal]::SizeOf($d); $d.h = $h; $d.id = 1; $d.f = 2; $d.icon = [System.Drawing.SystemIcons]::Information.Handle; \"taskbar=$($t -ne 0) reach=$([N.T]::PostMessage($t, 0, 0, 0)) icon=$([N.T]::Shell_NotifyIcon(0, [ref]$d))\"; [void][N.T]::Shell_NotifyIcon(2, [ref]$d); $n = Start-Process notepad -PassThru; Start-Sleep 3; \"activate=$((New-Object -ComObject WScript.Shell).AppActivate('Atlas probe'))\"; Stop-Process -Id $n.Id"]); if (fenced) hand.fence(p.pid); let o = ''; p.stdout.on('data', (d) => (o += d)); p.stderr.on('data', (d) => (o += String(d).slice(0, 300))); p.on('close', () => r(o.trim().replace(/\s*\n/g, ' ; '))); });
  w.setTitle('Atlas probe'); console.log('GUI use, free: ' + await gui(false)); console.log('GUI use, fenced: ' + await gui(true));
  app.exit(0);
}).catch((e) => { console.log('FAILED ' + e.stack); app.exit(1); });
