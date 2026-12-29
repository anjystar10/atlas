// Where a press came from, as Windows itself says it (Windows only; the rules are in ../realhand.js).
//
// A web page can't tell a finger from a program: both look the same to it. Windows can. While a program handles an input
// message, GetCurrentInputMessageSource says whether it came from hardware, was made by another program, or has no source
// at all (a message that is no input). It answers only on the thread that is handling the message, at that moment, so
// this has to run inside Atlas: a hook on Atlas's own window thread, called for each message it takes from its queue. It
// writes down each press, with its source, before the window (and the page) hears of it. Atlas's own question boxes run
// on threads of their own; watchBoxes() puts the same hook there.
//
// It sees only what is sent to Atlas's own windows: no other program's keys, and nothing is stored or sent anywhere. Of a
// key it keeps which one it was only when that matters for a yes (Enter, Space, Tab); any other is just "a key".
// It decides nothing. If it can't start, nothing is noted, and realhand.js takes no yes.
#include <windows.h>
#include <math.h>
#include <delayimp.h>
#include <node_api.h>

/** The Node functions live in the program that loads this: Atlas.exe, not node.exe. */
static FARPROC WINAPI host(unsigned int what, PDelayLoadInfo info) {
  return what == dliNotePreLoadLibrary && !lstrcmpiA(info->szDll, "node.exe") ? (FARPROC)GetModuleHandleW(NULL) : NULL;
}
const PfnDliHook __pfnDliNotifyHook2 = host;

enum { DOWN = 1, UP, KEYDOWN, KEYUP, COMMAND };
enum { SENT = 100 };   // [origin] of a message another thread or program sent straight to the window: never input
typedef struct { LONGLONG seq; ULONGLONG t; int kind, key, x, y, origin, device, box; HWND root; WCHAR text[64]; } NOTE;
#define NOTES 128
static NOTE notes[NOTES]; static LONGLONG count; static SRWLOCK lock = SRWLOCK_INIT;
static ULONGLONG strangeAt;   // the last press that was not real input
static DWORD uiThread; static HHOOK uiHooks[2]; static HMODULE self;
#define BOXES 32
static DWORD boxThreads[BOXES]; static HHOOK boxHooks[BOXES][2];

static int kindOf(UINT m) {
  switch (m) {
    case WM_LBUTTONDOWN: case WM_LBUTTONDBLCLK: case WM_NCLBUTTONDOWN: case WM_POINTERDOWN: return DOWN;
    case WM_LBUTTONUP: case WM_NCLBUTTONUP: case WM_POINTERUP: return UP;
    case WM_KEYDOWN: case WM_SYSKEYDOWN: return KEYDOWN;
    case WM_KEYUP: case WM_SYSKEYUP: return KEYUP;
  }
  return 0;
}
static void note(HWND h, UINT m, WPARAM w, LPARAM l, int kind, int origin, int device) {
  NOTE n; ZeroMemory(&n, sizeof n);
  n.t = GetTickCount64(); n.kind = kind; n.origin = origin; n.device = device; n.root = GetAncestor(h, GA_ROOT);
  if (kind == DOWN || kind == UP) {
    POINT p; p.x = (short)LOWORD(l); p.y = (short)HIWORD(l);   // the message's own place, not the pointer's
    if (m == WM_LBUTTONDOWN || m == WM_LBUTTONDBLCLK || m == WM_LBUTTONUP) ClientToScreen(h, &p);
    if (n.root) ScreenToClient(n.root, &p);   // as the page counts: from the window's own corner
    n.x = p.x; n.y = p.y;
  } else if (kind != COMMAND) n.key = (w == VK_RETURN || w == VK_SPACE || w == VK_TAB) ? (int)w : 1;
  if (GetCurrentThreadId() != uiThread) {   // one of Atlas's question boxes: which button
    WCHAR c[16]; n.box = 1;
    if (GetClassNameW(h, c, 16) && !lstrcmpiW(c, L"Button")) InternalGetWindowText(h, n.text, 64);
  }
  AcquireSRWLockExclusive(&lock); if (!n.box && origin != IMO_HARDWARE && origin != IMO_SYSTEM) strangeAt = n.t;
  n.seq = ++count; notes[n.seq % NOTES] = n; ReleaseSRWLockExclusive(&lock);
}
/** A message taken from the queue: all real input comes this way. */
static LRESULT CALLBACK taken(int code, WPARAM removed, LPARAM l) {
  if (code == HC_ACTION && removed == PM_REMOVE) {
    MSG *m = (MSG *)l; int k = kindOf(m->message);
    if (k) {
      INPUT_MESSAGE_SOURCE s; s.deviceType = IMDT_UNAVAILABLE; s.originId = IMO_UNAVAILABLE;
      if (!GetCurrentInputMessageSource(&s)) s.originId = IMO_UNAVAILABLE;
      note(m->hwnd, m->message, m->wParam, m->lParam, k, (int)s.originId, (int)s.deviceType);
    }
  }
  return CallNextHookEx(NULL, code, removed, l);
}
/** A message given straight to a window, past the queue: real input never comes this way. */
static LRESULT CALLBACK given(int code, WPARAM w, LPARAM l) {
  if (code == HC_ACTION) {
    CWPSTRUCT *m = (CWPSTRUCT *)l; int k = kindOf(m->message);
    if (!k && GetCurrentThreadId() != uiThread && (m->message == BM_CLICK || m->message == WM_USER + 102)) k = COMMAND;
    if (k && (InSendMessageEx(NULL) & (ISMEX_SEND | ISMEX_NOTIFY | ISMEX_CALLBACK))) note(m->hwnd, m->message, m->wParam, m->lParam, k, SENT, 0);
  }
  return CallNextHookEx(NULL, code, w, l);
}
static BOOL hook(DWORD thread, HHOOK out[2]) {
  out[0] = SetWindowsHookExW(WH_GETMESSAGE, taken, self, thread);
  out[1] = out[0] ? SetWindowsHookExW(WH_CALLWNDPROC, given, self, thread) : NULL;
  if (out[0] && !out[1]) { UnhookWindowsHookEx(out[0]); out[0] = NULL; }
  return out[1] != NULL;
}

static napi_value num(napi_env e, double v) { napi_value r; napi_create_double(e, v, &r); return r; }
static napi_value yes(napi_env e, BOOL v) { napi_value r; napi_get_boolean(e, !!v, &r); return r; }
static void set(napi_env e, napi_value o, const char *k, double v) { napi_set_named_property(e, o, k, num(e, v)); }

/** start(): true when Atlas's window thread (the caller's) is being watched. */
static napi_value Start(napi_env e, napi_callback_info i) {
  (void)i;
  if (!uiHooks[1]) { uiThread = GetCurrentThreadId(); hook(uiThread, uiHooks); }
  return yes(e, uiHooks[1] != NULL);
}
static BOOL CALLBACK eachWindow(HWND h, LPARAM l) {
  DWORD pid = 0, tid = GetWindowThreadProcessId(h, &pid); WCHAR c[16]; int i, empty = -1;
  if (pid != GetCurrentProcessId() || tid == uiThread || !IsWindowVisible(h)) return TRUE;
  if (!GetClassNameW(h, c, 16) || lstrcmpW(c, L"#32770")) return TRUE;
  for (i = 0; i < BOXES; i++) { if (boxThreads[i] == tid) { ++*(int *)l; return TRUE; } if (!boxThreads[i] && empty < 0) empty = i; }
  if (empty >= 0 && hook(tid, boxHooks[empty])) { boxThreads[empty] = tid; ++*(int *)l; }
  return TRUE;
}
/** watchBoxes(): watches every question box of Atlas's that is open; how many are. */
static napi_value WatchBoxes(napi_env e, napi_callback_info info) {
  int i, n = 0; (void)info;
  for (i = 0; i < BOXES; i++) if (boxThreads[i]) {   // a thread that has ended took its hooks with it
    HANDLE t = OpenThread(SYNCHRONIZE, FALSE, boxThreads[i]);
    if (!t || WaitForSingleObject(t, 0) == WAIT_OBJECT_0) { UnhookWindowsHookEx(boxHooks[i][0]); UnhookWindowsHookEx(boxHooks[i][1]); boxThreads[i] = 0; }
    if (t) CloseHandle(t);
  }
  EnumWindows(eachWindow, (LPARAM)&n); return num(e, n);
}
/** notes(): the last presses, oldest first; [ago] in ms. */
static napi_value Notes(napi_env e, napi_callback_info info) {
  static NOTE copy[NOTES]; LONGLONG to, from, i; ULONGLONG now; napi_value out; (void)info;
  AcquireSRWLockShared(&lock); CopyMemory(copy, notes, sizeof copy); to = count; ReleaseSRWLockShared(&lock);
  now = GetTickCount64(); from = to > NOTES ? to - NOTES + 1 : 1; napi_create_array(e, &out);
  for (i = from; i <= to; i++) {
    NOTE *n = &copy[i % NOTES]; napi_value o, t; napi_create_object(e, &o);
    set(e, o, "seq", (double)n->seq); set(e, o, "ago", (double)(now - n->t)); set(e, o, "kind", n->kind); set(e, o, "key", n->key);
    set(e, o, "x", n->x); set(e, o, "y", n->y); set(e, o, "origin", n->origin); set(e, o, "device", n->device); set(e, o, "box", n->box);
    set(e, o, "root", (double)(ULONG_PTR)n->root);
    napi_create_string_utf16(e, (const char16_t *)n->text, NAPI_AUTO_LENGTH, &t); napi_set_named_property(e, o, "text", t);
    napi_set_element(e, out, (uint32_t)(i - from), o);
  }
  return out;
}
/** strange(): ms since the last press on Atlas's window that wasn't real input; Infinity when there was none. */
static napi_value Strange(napi_env e, napi_callback_info i) {
  ULONGLONG at; (void)i; AcquireSRWLockShared(&lock); at = strangeAt; ReleaseSRWLockShared(&lock);
  return num(e, at ? (double)(GetTickCount64() - at) : HUGE_VAL);
}
/** far(): is this Windows session being used from another computer? */
static napi_value Far(napi_env e, napi_callback_info i) { (void)i; return yes(e, GetSystemMetrics(SM_REMOTESESSION)); }
/** fence(pid): that program, and what it starts, can't reach the windows of programs outside its own group. True when done. */
static napi_value Fence(napi_env e, napi_callback_info info) {
  size_t n = 1; napi_value a; uint32_t pid = 0; HANDLE job, p; BOOL ok = FALSE; JOBOBJECT_BASIC_UI_RESTRICTIONS ui;
  napi_get_cb_info(e, info, &n, &a, NULL, NULL); if (n < 1 || napi_get_value_uint32(e, a, &pid) != napi_ok || !pid) return yes(e, FALSE);
  ui.UIRestrictionsClass = JOB_OBJECT_UILIMIT_HANDLES; job = CreateJobObjectW(NULL, NULL); if (!job) return yes(e, FALSE);
  p = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, FALSE, pid);
  if (p) { ok = SetInformationJobObject(job, JobObjectBasicUIRestrictions, &ui, sizeof ui) && AssignProcessToJobObject(job, p); CloseHandle(p); }
  CloseHandle(job);   // the group lives as long as a program is in it
  return yes(e, ok);
}
static napi_value Init(napi_env e, napi_value x) {
  napi_property_descriptor d[] = {
    { "start", 0, Start, 0, 0, 0, napi_enumerable, 0 }, { "watchBoxes", 0, WatchBoxes, 0, 0, 0, napi_enumerable, 0 }, { "notes", 0, Notes, 0, 0, 0, napi_enumerable, 0 },
    { "strange", 0, Strange, 0, 0, 0, napi_enumerable, 0 }, { "far", 0, Far, 0, 0, 0, napi_enumerable, 0 }, { "fence", 0, Fence, 0, 0, 0, napi_enumerable, 0 } };
  GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN, (LPCWSTR)Init, &self);
  napi_define_properties(e, x, sizeof d / sizeof *d, d); return x;
}
NAPI_MODULE(atlas_hand, Init)
