//! # Other apps' windows: what Windows says about them, and the few things Atlas may do with them
//!
//! Atlas could click and type on the screen, but not minimise, bring forward or place a window, and had no way to see that King
//! Anjy took the mouse himself. Those are plain Windows calls, and they are here, in the part the app already ships, rather than
//! in one more PowerShell started for each.
//!
//! Nothing is decided here. Which window may be worked, what is asked first and what his hand means are `atlas_rules::screen`;
//! `desktop/screentask.js` asks that first. What is here anyway: the calls that work a window refuse Atlas's own, and a window that
//! isn't the one that was looked at (its handle used again by another program).
//!
//! It reads no keys: Windows only says *when* the last input came. Only the app's main process can call it, never its page
//! (`desktop/rules.js`).

// sizes of a few bytes, and pixels that were checked to be small
#![allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]

use serde_json::{Value, json};
use std::ffi::c_void;
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
use windows_sys::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
    TokenIntegrityLevel,
};
use windows_sys::Win32::System::Threading::{
    AttachThreadInput, GetCurrentProcessId, GetCurrentThreadId, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, FindWindowExW, GA_ROOT, GW_OWNER, GWL_EXSTYLE, GetAncestor, GetClassNameW,
    GetCursorPos, GetForegroundWindow, GetWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsHungAppWindow, IsIconic, IsWindow, IsWindowVisible, IsZoomed,
    PostMessageW, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOZORDER,
    SetForegroundWindow, SetWindowPos, ShowWindowAsync, WM_CLOSE, WS_EX_TOOLWINDOW, WindowFromPoint,
};

/// The process a window belongs to; 0: Windows won't say.
fn pid_of(h: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: a handle that is no window only gives 0.
    unsafe { GetWindowThreadProcessId(h, &raw mut pid) };
    pid
}

/// Runs `f` with the process opened for asking only; `None` when Windows won't open it.
fn with_process<T>(pid: u32, f: impl FnOnce(*mut c_void) -> Option<T>) -> Option<T> {
    // SAFETY: opened for asking, used, closed.
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return None;
        }
        let out = f(p);
        CloseHandle(p);
        out
    }
}

/// The program's file name ("notepad.exe"), without its folder.
fn exe_of(pid: u32) -> Option<String> {
    with_process(pid, |p| {
        let mut name = [0_u16; 1024];
        let mut len = name.len() as u32;
        // SAFETY: the buffer is as long as we say.
        if unsafe { QueryFullProcessImageNameW(p, 0, name.as_mut_ptr(), &raw mut len) } == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&name[..(len as usize).min(name.len())]);
        path.rsplit(['\\', '/']).next().map(str::to_owned)
    })
}

/// How much the program is trusted by Windows: 0x2000 is an ordinary one, 0x3000 runs as administrator. `None`: Windows won't say.
fn rights_of(pid: u32) -> Option<u32> {
    with_process(pid, |p| {
        let mut token = std::ptr::null_mut();
        // SAFETY: the token is closed again; the buffer is aligned for, and larger than, the label with its one-part SID.
        unsafe {
            if OpenProcessToken(p, TOKEN_QUERY, &raw mut token) == 0 {
                return None;
            }
            let mut room = [0_u64; 16];
            let size = size_of_val(&room) as u32;
            let mut got = 0;
            let ok = GetTokenInformation(token, TokenIntegrityLevel, room.as_mut_ptr().cast(), size, &raw mut got);
            CloseHandle(token);
            if ok == 0 {
                return None;
            }
            let sid = (*room.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
            let parts = *GetSidSubAuthorityCount(sid);
            (parts > 0).then(|| *GetSidSubAuthority(sid, u32::from(parts) - 1))
        }
    })
}

fn words(read: impl FnOnce(*mut u16, i32) -> i32) -> String {
    let mut b = [0_u16; 512];
    let n = read(b.as_mut_ptr(), b.len() as i32);
    String::from_utf16_lossy(&b[..usize::try_from(n).unwrap_or(0).min(b.len())])
}

fn class_of(h: HWND) -> String {
    // SAFETY: the buffer is as long as we say.
    words(|b, n| unsafe { GetClassNameW(h, b, n) })
}

/// What [`Value`] holds of a window handle: a text, since a JavaScript number can't hold every one.
fn written(h: HWND) -> String {
    (h as usize).to_string()
}

/// Everything the rules ask about the top-level window `h`.
fn facts(h: HWND) -> Value {
    let frame = pid_of(h);
    let class = class_of(h);
    let mut pid = frame;
    if class == "ApplicationFrameWindow" {
        // a Store app lives inside a frame that belongs to Windows
        let inner: Vec<u16> = "Windows.UI.Core.CoreWindow\0".encode_utf16().collect();
        // SAFETY: a class name that ends with a zero.
        let app = unsafe { FindWindowExW(h, std::ptr::null_mut(), inner.as_ptr(), std::ptr::null()) };
        if !app.is_null() {
            pid = pid_of(app);
        }
    }
    let (mut r, mut seen) =
        (RECT { left: 0, top: 0, right: 0, bottom: 0 }, RECT { left: 0, top: 0, right: 0, bottom: 0 });
    // SAFETY: plain questions about a window; each writes only into what it is given.
    let (me, min, max) = unsafe {
        GetWindowRect(h, &raw mut r);
        let size = size_of::<RECT>() as u32;
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&raw mut seen).cast(), size) != 0 {
            seen = r;
        }
        (GetCurrentProcessId(), IsIconic(h) != 0, IsZoomed(h) != 0)
    };
    let higher = match (rights_of(pid), rights_of(me)) {
        (Some(its), Some(ours)) => its > ours,
        _ => true,
    };
    json!({
        "h": written(h), "pid": frame, "own": pid == me || frame == me, "higher": higher, "exe": exe_of(pid).unwrap_or_default(),
        // SAFETY: the buffer is as long as we say.
        "class": class, "title": words(|b, n| unsafe { GetWindowTextW(h, b, n) }), "min": min, "max": max,
        "x": seen.left, "y": seen.top, "w": seen.right - seen.left, "height": seen.bottom - seen.top,
    })
}

unsafe extern "system" fn every(m: HMONITOR, _: HDC, _: *mut RECT, to: LPARAM) -> i32 {
    let none = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, rcMonitor: none, rcWork: none, dwFlags: 0 };
    // SAFETY: `i` says its own size; `to` is the list in [`monitors`], which waits for this.
    unsafe {
        if GetMonitorInfoW(m, &raw mut i) != 0 {
            (*(to as *mut Vec<MONITORINFO>)).push(i);
        }
    }
    1
}

/// The displays, in real pixels: all of each, and `free`, what the taskbar leaves.
fn monitors() -> Value {
    let mut all: Vec<MONITORINFO> = Vec::new();
    // SAFETY: `every` runs only while this call does.
    unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(every), (&raw mut all) as LPARAM) };
    let place = |r: &RECT| json!({ "x": r.left, "y": r.top, "w": r.right - r.left, "h": r.bottom - r.top });
    Value::Array(
        all.iter()
            .map(|i| {
                let mut m = place(&i.rcMonitor);
                m["free"] = place(&i.rcWork);
                m
            })
            .collect(),
    )
}

/// A window someone could mean: on the screen or minimised, with a name, not a helper of another one.
fn meant(h: HWND) -> bool {
    let mut cloaked = 0_u32;
    // SAFETY: plain questions about a window.
    unsafe {
        DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), size_of::<u32>() as u32);
        IsWindowVisible(h) != 0
            && cloaked == 0
            && GetWindowTextLengthW(h) > 0
            && GetWindow(h, GW_OWNER).is_null()
            && GetWindowLongPtrW(h, GWL_EXSTYLE) & (WS_EX_TOOLWINDOW as isize) == 0
    }
}

unsafe extern "system" fn each(h: HWND, to: LPARAM) -> i32 {
    if meant(h) {
        // SAFETY: `to` is the list in [`list`], which waits for this.
        unsafe { (*(to as *mut Vec<HWND>)).push(h) };
    }
    1
}

/// The open windows, the one in front first.
fn list() -> Vec<HWND> {
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: `each` runs only while this call does.
    unsafe { EnumWindows(Some(each), (&raw mut all) as LPARAM) };
    all
}

fn root(h: HWND) -> HWND {
    // SAFETY: a handle that is no window only gives null.
    unsafe { GetAncestor(h, GA_ROOT) }
}

/// Brings `h` forward. Windows doesn't always let a program that isn't in front do that, so the app looks afterwards.
fn forward(h: HWND) {
    // SAFETY: plain calls; the two threads are joined only for the moment, and not with one that hangs.
    unsafe {
        if IsIconic(h) != 0 {
            ShowWindowAsync(h, SW_RESTORE);
        }
        if SetForegroundWindow(h) != 0 && GetForegroundWindow() == h {
            return;
        }
        let front = GetForegroundWindow();
        let (mine, its) = (GetCurrentThreadId(), GetWindowThreadProcessId(front, std::ptr::null_mut()));
        let joined = its != 0 && its != mine && IsHungAppWindow(front) == 0 && AttachThreadInput(mine, its, 1) != 0;
        BringWindowToTop(h);
        SetForegroundWindow(h);
        if joined {
            AttachThreadInput(mine, its, 0);
        }
    }
}

/// Puts what is seen of `h` exactly at the place: Windows counts an invisible edge around a window to its size.
fn put(h: HWND, x: i32, y: i32, w: i32, height: i32) -> bool {
    let (mut outer, mut seen) =
        (RECT { left: 0, top: 0, right: 0, bottom: 0 }, RECT { left: 0, top: 0, right: 0, bottom: 0 });
    // SAFETY: plain calls; each writes only into what it is given.
    unsafe {
        GetWindowRect(h, &raw mut outer);
        let size = size_of::<RECT>() as u32;
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&raw mut seen).cast(), size) != 0 {
            seen = outer;
        }
        let (left, top) = (seen.left - outer.left, seen.top - outer.top);
        let (right, bottom) = (outer.right - seen.right, outer.bottom - seen.bottom);
        let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
        SetWindowPos(h, std::ptr::null_mut(), x - left, y - top, w + left + right, height + top + bottom, flags) != 0
    }
}

/// One question or one thing to do; JSON in and out. Questions: `input`, `front`, `at`, `list`, `facts`, `monitors`. To do, each with the window's
/// `h` and `pid` as they were said: `minimise`, `maximise`, `restore`, `front!`, `place`, `close`; and `mine!`: Atlas's own window
/// forward, when he is to have it back.
pub(crate) fn call(op: &str, x: &Value) -> Result<Value, String> {
    let int = |k: &str| {
        x[k].as_f64()
            .filter(|n| n.abs() < 1e6)
            .map(|n| n.round() as i32)
            .ok_or_else(|| format!("{op}: {k} is no number"))
    };
    match op {
        "input" => {
            let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
            let mut p = POINT { x: 0, y: 0 };
            // SAFETY: each writes only into what it is given.
            let ok = unsafe { GetLastInputInfo(&raw mut last) != 0 && GetCursorPos(&raw mut p) != 0 };
            return if ok { Ok(json!({ "tick": last.dwTime, "x": p.x, "y": p.y })) } else { Err("no answer".into()) };
        }
        "front" => {
            // SAFETY: no arguments.
            let h = root(unsafe { GetForegroundWindow() });
            return Ok(if h.is_null() { Value::Null } else { facts(h) });
        }
        "at" => {
            let p = POINT { x: int("x")?, y: int("y")? };
            // SAFETY: a plain question.
            let h = root(unsafe { WindowFromPoint(p) });
            return Ok(if h.is_null() { Value::Null } else { facts(h) });
        }
        "monitors" => return Ok(monitors()),
        "list" => return Ok(Value::Array(list().into_iter().map(facts).collect())),
        _ => {}
    }
    let h = x["h"].as_str().and_then(|t| t.parse::<usize>().ok()).unwrap_or(0) as HWND;
    // SAFETY: a plain question.
    if h.is_null() || unsafe { IsWindow(h) } == 0 {
        return Ok(Value::Null);
    }
    if op == "facts" {
        return Ok(facts(h));
    }
    let pid = pid_of(h);
    // SAFETY: no arguments.
    let own = pid == unsafe { GetCurrentProcessId() };
    if op == "mine!" && own {
        forward(h);
        return Ok(json!(true));
    }
    if own || pid == 0 || x["pid"].as_u64() != Some(u64::from(pid)) {
        return Err(format!("{op}: not that window"));
    }
    // SAFETY: plain requests to another program's window; none waits for it.
    Ok(json!(unsafe {
        match op {
            "minimise" => ShowWindowAsync(h, SW_MINIMIZE) != 0,
            "maximise" => ShowWindowAsync(h, SW_MAXIMIZE) != 0,
            "restore" => ShowWindowAsync(h, SW_RESTORE) != 0,
            "front!" => {
                forward(h);
                true
            }
            "place" => put(h, int("x")?, int("y")?, int("w")?, int("height")?),
            "close" => PostMessageW(h, WM_CLOSE, 0, 0) != 0,
            _ => return Err(format!("{op}: no such thing to do")),
        }
    }))
}
