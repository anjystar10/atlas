# Stands in for "another program" in test/realhand.e2e.js: input that doesn't come from hardware must never be a yes.
# CI only. [how]: made | posted | sent (-child: to the page's own part) | acc | tree | find   [what]: click | enter | space | tab | yes (typed)   [x2 y2]: a made click there first
param([string]$how, [string]$what = 'click', [int]$x = 0, [int]$y = 0, [string]$name = '', [long]$window = 0, [int]$x2 = 0, [int]$y2 = 0)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { exit 2 }
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class Outside {
  public struct P { public int X, Y; }
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r);
  [DllImport("user32.dll")] static extern bool ScreenToClient(IntPtr h, ref P p);
  [DllImport("user32.dll")] static extern IntPtr FindWindowEx(IntPtr h, IntPtr a, string c, string t);
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h, Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, System.Text.StringBuilder b, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, System.Text.StringBuilder b, int n);
  struct R { public int L, T, Ri, B; }
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  /** Where the button [name] of a question box is, and its window. */
  public static string Find(string name) {
    SetProcessDPIAware(); string at = "none";
    EnumWindows((h, l) => { var c = new System.Text.StringBuilder(64); GetClassName(h, c, 64);
      if (c.ToString() == "#32770" && IsWindowVisible(h)) EnumChildWindows(h, (k, m) => { var t = new System.Text.StringBuilder(64); GetWindowText(k, t, 64);
        if (t.ToString() == name && IsWindowVisible(k)) { R r; GetWindowRect(k, out r); at = (r.L + r.Ri) / 2 + " " + (r.T + r.B) / 2 + " " + (long)k; } return true; }, IntPtr.Zero); return true; }, IntPtr.Zero);
    return at;
  }
  static bool Give(bool post, IntPtr h, uint m, int w, int l) { IntPtr r; return post ? PostMessage(h, m, (IntPtr)w, (IntPtr)l) : SendMessageTimeout(h, m, (IntPtr)w, (IntPtr)l, 2, 3000, out r) != IntPtr.Zero; }
  public static string Go(string how, string what, int x, int y, long window, bool child) {
    SetProcessDPIAware(); IntPtr h = (IntPtr)window; bool ok = true;
    int k = what == "enter" ? 13 : what == "space" ? 32 : what == "tab" ? 9 : 0;
    if (what == "yes") { foreach (int c in new int[] { 0x59, 0x45, 0x53, 13 }) { keybd_event((byte)c, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(30); keybd_event((byte)c, 0, 2, UIntPtr.Zero); System.Threading.Thread.Sleep(60); } return "done"; }
    if (how == "made") {
      if (k != 0) { keybd_event((byte)k, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(40); keybd_event((byte)k, 0, 2, UIntPtr.Zero); }
      else { ok = SetCursorPos(x, y); System.Threading.Thread.Sleep(80); mouse_event(2, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(40); mouse_event(4, 0, 0, 0, UIntPtr.Zero); }
      return ok ? "done" : "failed";
    }
    if (child) { h = FindWindowEx(h, IntPtr.Zero, "Chrome_RenderWidgetHostHWND", null); if (h == IntPtr.Zero) return "no child"; }
    bool post = how == "posted";
    if (k != 0) { ok = Give(post, h, 0x100, k, 1); ok &= Give(post, h, 0x101, k, 1); }
    else { P p; p.X = x; p.Y = y; ScreenToClient(h, ref p); int l = (p.Y << 16) | (p.X & 0xffff); ok = Give(post, h, 0x200, 0, l); ok &= Give(post, h, 0x201, 1, l); System.Threading.Thread.Sleep(40); ok &= Give(post, h, 0x202, 0, l); }
    return ok ? "done" : "failed";
  }
}
'@
if ($x2 -and $how -eq 'tree') { [void][Outside]::Go('made', 'click', $x2, $y2, $window, $false) }
if ($how -eq 'acc') {    # what the older accessibility interface offers for the thing at that place
  Add-Type -AssemblyName Accessibility
  Add-Type -ReferencedAssemblies Accessibility -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class Acc {
  public struct P { public int X, Y; }
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  [DllImport("oleacc.dll")] static extern int AccessibleObjectFromPoint(P p, out Accessibility.IAccessible a, out object child);
  public static string Go(int x, int y) {
    SetProcessDPIAware(); P p; p.X = x; p.Y = y; Accessibility.IAccessible a; object c;
    if (AccessibleObjectFromPoint(p, out a, out c) != 0) return "not found";
    string name = a.get_accName(c); a.accDoDefaultAction(c); return "done on " + name;
  }
}
'@
  Write-Output ([Acc]::Go($x, $y)); exit 0
}
if ($how -eq 'tree') {   # the page's own description of itself, as a screen reader walks it, down to the thing called [name]
  Add-Type -AssemblyName Accessibility
  Add-Type -ReferencedAssemblies Accessibility -TypeDefinition @'
using System; using System.Runtime.InteropServices; using Accessibility;
public static class Tree {
  [DllImport("user32.dll")] static extern IntPtr FindWindowEx(IntPtr h, IntPtr a, string c, string t);
  [DllImport("oleacc.dll")] static extern int AccessibleObjectFromWindow(IntPtr h, uint id, ref Guid g, [MarshalAs(UnmanagedType.Interface)] out object o);
  [DllImport("oleacc.dll")] static extern int AccessibleChildren(IAccessible a, int start, int n, [Out] object[] kids, out int got);
  static int seen; static string names = "";
  static IAccessible Find(IAccessible a, string name, int depth) {
    seen++; string n = null; try { n = a.get_accName(0); } catch {}
    if (n == name) { string d = null; try { d = a.get_accDefaultAction(0); } catch {} if (!String.IsNullOrEmpty(d)) return a; }
    if (names.Length < 160) names += n + "|";
    int c = 0; try { c = a.accChildCount; } catch {} if (c <= 0 || depth > 40) return null;
    object[] kids = new object[c]; int got; AccessibleChildren(a, 0, c, kids, out got);
    for (int i = got - 1; i >= 0; i--) { IAccessible k = kids[i] as IAccessible; if (k != null) { IAccessible r = Find(k, name, depth + 1); if (r != null) return r; } }
    return null;
  }
  public static string Go(long window, string name) {
    IntPtr h = FindWindowEx((IntPtr)window, IntPtr.Zero, "Chrome_RenderWidgetHostHWND", null); if (h == IntPtr.Zero) return "no child";
    for (int i = 0; i < 12; i++) {
      Guid g = new Guid("618736E0-3C3D-11CF-810C-00AA00389B71"); object o; seen = 0; names = "";
      if (AccessibleObjectFromWindow(h, 0xFFFFFFFC, ref g, out o) == 0) { IAccessible a = Find((IAccessible)o, name, 0); if (a != null) { a.accDoDefaultAction(0); return "done on " + name; } }
      System.Threading.Thread.Sleep(400);
    }
    return "not found among " + seen + ": " + names;
  }
}
'@
  Write-Output ([Tree]::Go($window, $name)); exit 0
}
if ($how -eq 'find') { Write-Output ([Outside]::Find($name)); exit 0 }
if ($x2) { [void][Outside]::Go('made', 'click', $x2, $y2, $window, $false) }
$child = $how -like '*-child'
Write-Output ([Outside]::Go(($how -replace '-child', ''), $what, $x, $y, $window, $child))
