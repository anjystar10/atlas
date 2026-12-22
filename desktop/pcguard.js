// The last check before Atlas's own mouse and keyboard input reaches Windows (used only by pc.js, the AI's hands).
//
// Why: only the user answers Atlas. Its chat takes typed text as the user's own words, and its cards and dialogs have
// Approve buttons, so a bot misled by a web page or an email must never be able to click or type in Atlas's windows.
//
// How: each script below asks Windows who owns the window that is about to get the input, right before every click,
// key or wheel turn, in the same small program that sends it. When it's Atlas's (the main window, a dialog, the orb,
// the tray menu, a bot's browser window; another copy of Atlas; the native Atlas), or Windows can't say whose it is,
// nothing is sent. The text of web pages plays no part in the decision, and neither does the model.
//
// The other side of the door is inputshield.js: Atlas's own windows take no input while this is sending any.
//
// The user's own input never comes this way: their mouse and keyboard go straight to Windows, and their phone's taps
// (Device Link) go through remote.js, which only takes input from a device they allowed.
'use strict';

/** Atlas's global shortcut (main.js registers it): it brings Atlas forward and starts listening. */
const HOTKEY = 'CommandOrControl+Shift+Space';

/** Would these keys (as "ctrl+shift+space") press Atlas's own shortcut? The order and extra keys don't matter. */
function isOwnHotkey(combo) {
  const raw = String(combo || '').toLowerCase();
  const parts = raw.split('+').map((s) => s.trim());
  return parts.some((p) => p === 'ctrl' || p === 'control') && parts.includes('shift') && parts.includes('space');
}

/** SendKeys text cut into single key presses ("{ENTER}", "^s", "a"), so whose window it is can be checked before each. */
function keyPresses(sendKeys) {
  return String(sendKeys).match(/[+^%]*(?:\{(?:\}|[^}]+)\}|[^+^%{}])/gsu) || [];
}

// Windows PowerShell 5.1 compiles this with C# 5: no newer syntax.
// GA_ROOT (2): the top-level window. The part under the pointer can belong to a helper process (Chromium's graphics
// process owns one inside Atlas's window), so both the part and its top-level window are checked.
const SOURCE = `
using System; using System.IO; using System.Text; using System.Threading; using System.Runtime.InteropServices;
public static class AtlasInput {
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X; public int Y; }
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern bool GetCursorPos(out POINT p);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int dx, int dy, int data, UIntPtr extra);
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT p);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint flags);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool QueryFullProcessImageName(IntPtr p, uint flags, StringBuilder name, ref uint size);
  // The user's own keys and mouse buttons while Atlas types (Windows marks made-up input; theirs isn't marked): it stops.
  delegate IntPtr Hook(int code, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern IntPtr SetWindowsHookEx(int id, Hook f, IntPtr module, uint thread);
  [DllImport("user32.dll")] static extern IntPtr CallNextHookEx(IntPtr h, int code, IntPtr w, IntPtr l);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern IntPtr GetModuleHandle(string name);
  static volatile bool user = false;
  static readonly Hook onKey = Key, onMouse = Mouse;
  static bool Real(IntPtr l, int at, int mark) { return (Marshal.ReadInt32(l, at) & mark) == 0; }
  static IntPtr Key(int code, IntPtr w, IntPtr l) { int m = (int)w; if (code >= 0 && (m == 0x100 || m == 0x104) && Real(l, 8, 0x10)) user = true; return CallNextHookEx(IntPtr.Zero, code, w, l); }
  static IntPtr Mouse(int code, IntPtr w, IntPtr l) { int m = (int)w; if (code >= 0 && (m == 0x201 || m == 0x204 || m == 0x207) && Real(l, 12, 0x01)) user = true; return CallNextHookEx(IntPtr.Zero, code, w, l); }
  public static void Watch() {
    Thread t = new Thread(delegate() {
      IntPtr me = GetModuleHandle(null);
      SetWindowsHookEx(13, onKey, me, 0); SetWindowsHookEx(14, onMouse, me, 0);
      System.Windows.Forms.Application.Run();
    });
    t.IsBackground = true; t.Start();
  }
  static int next = 0; static uint first = 0;
  static uint ownPid; static string ownExe = "";
  public static void Start(uint pid, string exe) { ownPid = pid; ownExe = exe; SetProcessDPIAware(); }
  static string Exe(uint pid) {
    IntPtr p = OpenProcess(0x1000, false, pid);
    if (p == IntPtr.Zero) return "";
    try { StringBuilder b = new StringBuilder(1024); uint n = 1024; return QueryFullProcessImageName(p, 0, b, ref n) ? b.ToString() : ""; }
    finally { CloseHandle(p); }
  }
  static string One(IntPtr h) {
    uint pid;
    if (h == IntPtr.Zero || GetWindowThreadProcessId(h, out pid) == 0 || pid == 0) return "unknown";
    if (pid == ownPid) return "own";
    string exe = Exe(pid);
    if (exe.Length == 0) return "unknown";
    if (String.Equals(exe, ownExe, StringComparison.OrdinalIgnoreCase) || String.Equals(Path.GetFileName(exe), "atlas.exe", StringComparison.OrdinalIgnoreCase)) return "own";
    return "ok";
  }
  static string Owner(IntPtr h) {
    if (h == IntPtr.Zero) return "unknown";
    string part = One(h);
    return part != "ok" ? part : One(GetAncestor(h, 2));
  }
  static string Pointer() { POINT p; return GetCursorPos(out p) ? Owner(WindowFromPoint(p)) : "unknown"; }
  static string Front() { return Owner(GetForegroundWindow()); }
  static string End(string how, int n) { return "ATLAS-INPUT " + how + " " + n; }
  public static string Click(int x, int y, uint down, uint up, int times) {
    if (!SetCursorPos(x, y)) return End("unknown", 0);
    Thread.Sleep(60);
    for (int i = 0; i < times; i++) {
      string who = Pointer(); if (who != "ok") return End(who, i);
      mouse_event(down, 0, 0, 0, UIntPtr.Zero); mouse_event(up, 0, 0, 0, UIntPtr.Zero);
      Thread.Sleep(80);
    }
    return End("done", times);
  }
  public static string Wheel(int amount) {
    string who = Pointer(); if (who != "ok") return End(who, 0);
    who = Front(); if (who != "ok") return End(who, 0);
    mouse_event(0x0800, 0, 0, amount, UIntPtr.Zero);
    return End("done", 1);
  }
  /** One short piece (20 keys or half a second), then "more": Atlas's windows open again before the next one. */
  public static string Keys(string[] presses) {
    int start = Environment.TickCount, from = next;
    if (next == 0) user = false;
    for (; next < presses.Length; next++) {
      if (user) return End("user", next);
      if (next - from >= 20 || unchecked(Environment.TickCount - start) > 500) return End("more", next);
      string who = Front(); if (who != "ok") return End(who, next);
      uint pid; GetWindowThreadProcessId(GetForegroundWindow(), out pid);
      if (first == 0) first = pid; else if (pid != first) return End("moved", next);
      System.Windows.Forms.SendKeys.SendWait(presses[next]);
    }
    return End("done", presses.Length);
  }
}`;

const int = (v) => { const n = Math.round(Number(v)); if (!Number.isFinite(n)) throw new Error('not a number'); return n; };
const b64 = (s) => Buffer.from(String(s), 'utf8').toString('base64');   // no quoting rules to get wrong

const READY = 'ATLAS-INPUT ready';
/** The script that does [call] with the checks above, once it's told "go" (pc.js, once per piece: when Atlas's own windows are shielded, inputshield.js). [own]: Atlas's main process, { pid, exe }. */
function script(call, own, before = '') {
  return `$ErrorActionPreference = 'Stop'
Add-Type -ReferencedAssemblies System.Windows.Forms -TypeDefinition @'
${SOURCE}
'@
function Text($b) { [System.Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($b)) }
[AtlasInput]::Start(${int(own.pid)}, (Text '${b64(own.exe)}'))
${before}
[Console]::Out.WriteLine('${READY}')
while ([Console]::In.ReadLine() -ceq 'go') {
  $r = ${call}
  [Console]::Out.WriteLine($r)
  if (-not $r.StartsWith('ATLAS-INPUT more')) { break }
}
`;
}
const click = (own, x, y, { right = false, double = false } = {}) => script(`[AtlasInput]::Click(${int(x)}, ${int(y)}, ${right ? '8, 16' : '2, 4'}, ${double ? 2 : 1})`, own);
const wheel = (own, amount) => script(`[AtlasInput]::Wheel(${int(amount)})`, own);
const keys = (own, sendKeys) => script(`[AtlasInput]::Keys($presses)`, own, `$presses = [string[]]((Text '${b64(keyPresses(sendKeys).join('\0'))}').Split([char]0)); [AtlasInput]::Watch()`);

const OWN = "That's Atlas's own window, and only the user may click or type there";
const UNKNOWN = "Windows couldn't say whose window that is, so Atlas left it alone";
const NEXT = 'Bring the app you need to the front first (open_app), or do it another way. Never try to answer Atlas yourself.';
/** What a script's result means: null when all the input was sent, else the error to give back. Anything unclear is an error. */
function refusal(r) {
  const m = /^ATLAS-INPUT (done|own|unknown|moved|user) (\d+)\s*$/m.exec((r && r.out) || '');
  if (!m) return 'It didn\'t go through: ' + (String((r && r.err) || '').trim().slice(0, 300) || 'Windows gave no answer.');
  if (m[1] === 'done') return null;
  const n = Number(m[2]);
  if (m[1] === 'user') return `The user started typing or clicking, so it stopped after ${n} keys (the rest was not sent). Ask before going on.`;
  if (m[1] === 'moved') return `Another app came to the front, so it stopped after ${n} keys (the rest was not sent). Look at the screen before going on.`;
  return `${m[1] === 'own' ? OWN : UNKNOWN}. ${n ? `It stopped after ${n} (the rest was not sent).` : 'Nothing was sent.'} ${NEXT}`;
}
const HOTKEY_REFUSAL = `That's Atlas's own shortcut, and only the user may press it. Nothing was sent. ${NEXT}`;

module.exports = { READY, MORE: 'ATLAS-INPUT more', HOTKEY, HOTKEY_REFUSAL, isOwnHotkey, keyPresses, click, wheel, keys, refusal };
