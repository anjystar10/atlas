// R16, Atlas's side of the door, in real Electron with the app's real preload.js: while the shield is up, a window of
// Atlas's takes no click and no key; afterwards it does. On Windows the input is real (mouse_event and SendKeys, sent
// with no check at all, as if Atlas's window had appeared just after pcguard.js looked), and pc.js's own tools are run
// at the window too. Elsewhere Electron's input events stand in. Run: npm run test:shield
'use strict';
require('./offline.js');
const { app, BrowserWindow, ipcMain, screen } = require('electron');
const { spawn } = require('child_process');
const assert = require('assert/strict'); const fs = require('fs'); const os = require('os'); const path = require('path');
const { createShield } = require('../inputshield');
const WIN = process.platform === 'win32';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
app.setPath('userData', fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-shield-')));
setTimeout(() => { console.log('FAILED: took too long'); app.exit(1); }, 150000);
app.whenReady().then(async () => {
  const html = path.join(app.getPath('userData'), 'p.html');
  fs.writeFileSync(html, '<body style="margin:0"><input id=t style="position:absolute;left:20px;top:20px;width:200px;height:40px"><button id=b style="position:absolute;left:20px;top:100px;width:200px;height:80px">Approve</button><script>window.n=0;b.onclick=()=>{n++};t.focus()</script>');
  const win = new BrowserWindow({ x: 100, y: 100, width: 400, height: 300, frame: false, alwaysOnTop: true, webPreferences: { preload: path.join(__dirname, '..', 'preload.js'), contextIsolation: true, nodeIntegration: false, sandbox: false, backgroundThrottling: false } });
  const shield = createShield({ maxMs: 30000, pages: () => [win.webContents], send: (p, on, id) => p.send('input-shield', on, id) });
  ipcMain.on('input-shield:ack', (e, id) => shield.ack(e.sender.id, id));
  ipcMain.on('input-shield:state', (e) => { e.returnValue = shield.active(); });
  await win.loadFile(html); win.show(); win.focus(); await sleep(800);
  const page = () => win.webContents.executeJavaScript('({ n, text: t.value })');
  const f = screen.getPrimaryDisplay().scaleFactor, px = Math.round(220 * f), py = Math.round(240 * f);
  const raw = async () => {   // one click on Approve, then "yes" typed in the box, straight to the window, unchecked
    if (WIN) {
      const s = `Add-Type -AssemblyName System.Windows.Forms; Add-Type -Name U -Namespace A -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f,int x,int y,int d,UIntPtr e); [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();'
[void][A.U]::SetProcessDPIAware(); function C($x,$y) { [void][A.U]::SetCursorPos($x,$y); Start-Sleep -m 60; [A.U]::mouse_event(2,0,0,0,[UIntPtr]::Zero); [A.U]::mouse_event(4,0,0,0,[UIntPtr]::Zero); Start-Sleep -m 100 }
C ${px} ${py}; C ${Math.round(150 * f)} ${Math.round(140 * f)}; [System.Windows.Forms.SendKeys]::SendWait('yes')`;
      await new Promise((r) => { const p = spawn('powershell.exe', ['-NoProfile', '-EncodedCommand', Buffer.from(s, 'utf16le').toString('base64')], { stdio: 'inherit' }); p.on('close', r); });
    } else {
      const wc = win.webContents, at = (x, y) => { for (const type of ['mouseDown', 'mouseUp']) wc.sendInputEvent({ type, x, y, button: 'left', clickCount: 1 }); };
      at(120, 140); at(50, 40); for (const c of 'yes') for (const type of ['keyDown', 'char', 'keyUp']) wc.sendInputEvent({ type, keyCode: c });
    }
  };
  // kept up for as long as PowerShell takes to start here (each page lets go by itself after 6 s unless told again)
  const hold = async () => { let d = await shield.up(); const t = setInterval(async () => { const n = await shield.up(); d(); d = n; }, 1500); return () => { clearInterval(t); d(); }; };
  const down = await hold(); await raw(); await sleep(400); down();
  await shield.whenDown(); await sleep(200);
  assert.deepEqual(await page(), { n: 0, text: '' }, 'shielded: nothing got in');
  // a page that opens while it's up is shielded from the start, and Stop still works
  const again = await hold(); await win.loadFile(html); await win.webContents.executeJavaScript('b.dataset.safe = ""; t.focus(); 0'); await sleep(300);
  await raw(); await sleep(400); assert.deepEqual(await page(), { n: 1, text: '' }, 'a safe button works, typing does not');
  again(); await shield.whenDown(); await win.loadFile(html); await sleep(300);
  await raw(); await sleep(400);
  assert.deepEqual(await page(), { n: 1, text: 'yes' }, 'afterwards the window works as before');
  if (WIN) {   // and pc.js's own tools refuse this window (its pieces belong to several processes)
    const pc = require('../pc'); const b = screen.getPrimaryDisplay().size;
    const e = { screen, shield, desktopCapturer: { getSources: async () => [{ display_id: '', thumbnail: { getSize: () => ({ width: Math.round(b.width * f), height: Math.round(b.height * f) }), toJPEG: () => Buffer.from('') } }] } };
    // (coordinates one to one, up to look_at_screen's own rounding)
    await pc.run('look_at_screen', {}, e);
    for (const [name, args] of [['click', { x: px, y: py }], ['type_text', { text: 'more' }], ['press_keys', { keys: 'enter' }], ['scroll', {}]]) {
      const r = await pc.run(name, args, e); assert.match(r.error || `${name} went through`, /only the user/);
    }
    await sleep(500); assert.deepEqual(await page(), { n: 1, text: 'yes' });
  }
  console.log('ok: the shield holds, and lets go' + (WIN ? ' (real Windows input)' : '')); app.exit(0);
}).catch((err) => { console.log('FAILED: ' + err.stack); app.exit(1); });
