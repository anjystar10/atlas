//! # The shared rules inside today's Windows app
//!
//! King Anjy's Windows app is Electron: JavaScript, with Node inside. Node can load a part written in another language when
//! that part speaks Node-API, a small set of C functions that stays the same from version to version. This is that part:
//! one function, `call(rule, argsJson)`, which answers with JSON, the same entry the phone uses (`atlas_rules::dispatch`).
//! `desktop/rules.js` loads it; if it can't, the app's own JavaScript answers as before.
//!
//! The Node-API functions live in the program that loads this file (`Atlas.exe`), so they are looked up there at the
//! start, by name. Nothing is linked against Node, and no Node headers or extra crates are needed to build it.
//!
//! A second function, `windows(what, argsJson)`, is for the app's main process alone: other apps' windows, and whether King Anjy took the
//! mouse ([`windows`], R48). The page never gets it (`desktop/rules.js`, `page`).
//!
//! It holds no state, opens no file and no connection. A panic inside a rule is caught and becomes an ordinary JavaScript
//! error, so the app falls back instead of closing.

#![allow(unsafe_code)] // the C boundary to Node; everything behind it is safe Rust

#[cfg(windows)]
mod windows;

use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr::null_mut;
use std::sync::OnceLock;

/// Node's handle to the running JavaScript, to a value in it, and to one call's details: opaque to us.
type Handle = *mut c_void;
type Status = i32;
type Callback = unsafe extern "C" fn(Handle, Handle) -> Handle;

/// The Node-API functions used here, with the signatures of `js_native_api.h`.
struct Api {
    create_function: unsafe extern "C" fn(Handle, *const c_char, usize, Callback, *mut c_void, *mut Handle) -> Status,
    set_named_property: unsafe extern "C" fn(Handle, Handle, *const c_char, Handle) -> Status,
    get_cb_info: unsafe extern "C" fn(Handle, Handle, *mut usize, *mut Handle, *mut Handle, *mut *mut c_void) -> Status,
    get_value_string_utf8: unsafe extern "C" fn(Handle, Handle, *mut c_char, usize, *mut usize) -> Status,
    create_string_utf8: unsafe extern "C" fn(Handle, *const c_char, usize, *mut Handle) -> Status,
    throw_error: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> Status,
}

#[cfg(windows)]
fn address(name: &CStr) -> *mut c_void {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    // SAFETY: plain lookups in the program that loaded us; `name` ends with a zero.
    unsafe { GetProcAddress(GetModuleHandleW(std::ptr::null()), name.as_ptr()) }
}

#[cfg(not(windows))]
fn address(name: &CStr) -> *mut c_void {
    unsafe extern "C" {
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    // SAFETY: a lookup in everything already loaded (RTLD_DEFAULT); `name` ends with a zero.
    unsafe { dlsym(null_mut(), name.as_ptr()) }
}

/// The function `name` of the program that loaded us, as the type the field asks for.
///
/// # Safety
/// `F` must be a C function pointer type with that function's real signature.
unsafe fn find<F: Copy>(name: &CStr) -> Option<F> {
    let at = address(name);
    if at.is_null() || size_of::<F>() != size_of::<*mut c_void>() {
        return None;
    }
    // SAFETY: not null, the same size, and the caller vouches for the signature.
    Some(unsafe { std::mem::transmute_copy::<*mut c_void, F>(&at) })
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| {
        // SAFETY: the signatures in `Api` are those of js_native_api.h, unchanged since Node-API version 1.
        unsafe {
            Some(Api {
                create_function: find(c"napi_create_function")?,
                set_named_property: find(c"napi_set_named_property")?,
                get_cb_info: find(c"napi_get_cb_info")?,
                get_value_string_utf8: find(c"napi_get_value_string_utf8")?,
                create_string_utf8: find(c"napi_create_string_utf8")?,
                throw_error: find(c"napi_throw_error")?,
            })
        }
    })
    .as_ref()
}

/// The JavaScript string `value`, or `None` when it isn't one.
fn string(api: &Api, env: Handle, value: Handle) -> Option<String> {
    if value.is_null() {
        return None;
    }
    let mut len = 0_usize;
    // SAFETY: `env` and `value` are the ones Node gave us for this call; no buffer: only the length is asked for.
    if unsafe { (api.get_value_string_utf8)(env, value, null_mut(), 0, &raw mut len) } != 0 {
        return None;
    }
    let mut bytes = vec![0_u8; len + 1]; // Node ends it with a zero
    let mut got = 0_usize;
    // SAFETY: the buffer is as long as we say, its last byte for the zero.
    if unsafe { (api.get_value_string_utf8)(env, value, bytes.as_mut_ptr().cast(), bytes.len(), &raw mut got) } != 0 {
        return None;
    }
    bytes.truncate(got);
    String::from_utf8(bytes).ok()
}

/// `call(rule, argsJson)`: the rule's answer as JSON; a JavaScript error when there is none.
unsafe extern "C" fn call(env: Handle, info: Handle) -> Handle {
    // SAFETY: Node's own handles, passed on.
    unsafe { answer(env, info, atlas_rules::dispatch::call_json) }
}

/// `windows(what, argsJson)`: see [`windows::call`].
#[cfg(windows)]
unsafe extern "C" fn windows(env: Handle, info: Handle) -> Handle {
    let ask = |what: &str, json: &str| {
        let args = serde_json::from_str(json).map_err(|e| format!("{what}: the arguments aren't JSON: {e}"))?;
        windows::call(what, &args).map(|v| v.to_string())
    };
    // SAFETY: Node's own handles, passed on.
    unsafe { answer(env, info, ask) }
}

/// Asks `ask` with the call's two strings and gives its answer to JavaScript.
///
/// # Safety
/// Only with the handles Node gave for this very call.
unsafe fn answer(
    env: Handle,
    info: Handle,
    ask: impl Fn(&str, &str) -> Result<String, String> + std::panic::RefUnwindSafe,
) -> Handle {
    let Some(api) = api() else { return null_mut() };
    let mut args: [Handle; 2] = [null_mut(); 2];
    let mut count = args.len();
    // SAFETY: room for two arguments, and Node is told so; missing ones come back as `undefined`, which is no string.
    unsafe { (api.get_cb_info)(env, info, &raw mut count, args.as_mut_ptr(), null_mut(), null_mut()) };
    let answer = match (string(api, env, args[0]), string(api, env, args[1])) {
        (Some(rule), Some(json)) => std::panic::catch_unwind(|| ask(&rule, &json))
            .unwrap_or_else(|_| Err(format!("{rule}: the rule hit a bug"))),
        _ => Err("call(rule, argsJson) takes two strings".to_owned()),
    };
    let mut out: Handle = null_mut();
    match answer {
        // SAFETY: a pointer and the length of the same living string.
        Ok(json) => unsafe { (api.create_string_utf8)(env, json.as_ptr().cast(), json.len(), &raw mut out) },
        Err(why) => {
            let why = CString::new(why.replace('\0', " ")).unwrap_or_default();
            // SAFETY: a string that ends with a zero, living until Node has copied it.
            unsafe { (api.throw_error)(env, std::ptr::null(), why.as_ptr()) }
        }
    };
    out
}

/// Node calls this once when it loads the file: it puts `call` (and on Windows `windows`) on what `require` returns.
///
/// # Safety
/// Only for Node, with its own handles.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn napi_register_module_v1(env: Handle, exports: Handle) -> Handle {
    if let Some(api) = api() {
        let add = |name: &'static CStr, f: Callback| {
            let mut function = null_mut();
            // SAFETY: Node's own handles, and a name that ends with a zero and lives for ever.
            unsafe {
                if (api.create_function)(env, name.as_ptr(), name.count_bytes(), f, null_mut(), &raw mut function) == 0
                {
                    (api.set_named_property)(env, exports, name.as_ptr(), function);
                }
            }
        };
        add(c"call", call);
        #[cfg(windows)]
        add(c"windows", windows);
    }
    exports
}
