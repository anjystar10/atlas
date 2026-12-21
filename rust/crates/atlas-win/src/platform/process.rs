//! # Which program a process runs
//!
//! Two safety checks need it: screen control refuses Atlas's own windows ([`super::screen`]), and a second start
//! only believes "Atlas is already running" when the other end of the pipe really is Atlas ([`super::instance`]).

/// The file name of the program process `pid` runs ("notepad.exe"), or "" when the OS won't say (a process of
/// another user, or one that has ended).
#[must_use]
pub fn program_of(pid: u32) -> String {
    imp::path_of(pid).and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default()
}

#[cfg(windows)]
#[allow(unsafe_code)] // three Win32 calls on a handle opened and closed here
mod imp {
    use std::path::PathBuf;

    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows::core::PWSTR;

    pub fn path_of(pid: u32) -> Option<PathBuf> {
        let mut buf = vec![0u16; 1024];
        let mut len = u32::try_from(buf.len()).ok()?;
        // SAFETY: the handle is ours and closed below; `len` is the buffer's real length in characters
        let ok = unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let r = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &raw mut len);
            let _ = CloseHandle(process);
            r.is_ok()
        };
        ok.then(|| PathBuf::from(String::from_utf16_lossy(buf.get(..len as usize).unwrap_or_default())))
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::PathBuf;

    pub fn path_of(pid: u32) -> Option<PathBuf> {
        std::fs::read_link(format!("/proc/{pid}/exe")).ok()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn this_process_runs_this_program() {
        let own = std::env::current_exe().unwrap();
        assert_eq!(super::program_of(std::process::id()), own.file_name().unwrap().to_string_lossy());
        assert_eq!(super::program_of(u32::MAX - 1), "");
    }
}
