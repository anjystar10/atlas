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

/// Is another copy of this very program (the same file) running in this Windows session? For when the running copy
/// doesn't answer: it may hang, or run as administrator.
#[cfg(windows)]
#[must_use]
pub fn another_copy_runs() -> bool {
    imp::another_copy_runs()
}

#[cfg(windows)]
#[allow(unsafe_code)] // three Win32 calls on handles opened and closed here
mod imp {
    use std::path::PathBuf;

    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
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

    fn session_of(pid: u32) -> Option<u32> {
        let mut session = 0;
        // SAFETY: an out-parameter that outlives the call
        unsafe { ProcessIdToSessionId(pid, &raw mut session) }.ok().map(|()| session)
    }

    pub fn another_copy_runs() -> bool {
        let own = std::process::id();
        let (Some(path), Some(session)) = (path_of(own), session_of(own)) else { return false };
        // SAFETY: the snapshot handle is ours and closed below
        let Ok(all) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else { return false };
        let size = u32::try_from(std::mem::size_of::<PROCESSENTRY32W>()).unwrap_or_default();
        let mut p = PROCESSENTRY32W { dwSize: size, ..Default::default() };
        // SAFETY: a live snapshot and an entry that says its own size
        let mut more = unsafe { Process32FirstW(all, &raw mut p) }.is_ok();
        let mut found = false;
        while more && !found {
            let pid = p.th32ProcessID;
            found = pid != own && session_of(pid) == Some(session) && path_of(pid).as_ref() == Some(&path);
            // SAFETY: as above
            more = unsafe { Process32NextW(all, &raw mut p) }.is_ok();
        }
        // SAFETY: closed once
        let _ = unsafe { CloseHandle(all) };
        found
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
    /// Started by the test below as the other copy.
    #[test]
    #[ignore = "started by another test"]
    fn a_copy_that_only_waits() {
        if std::env::var_os("ATLAS_TEST_WAIT").is_some() {
            std::thread::sleep(std::time::Duration::from_secs(30));
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "starts a process; CI runs it"]
    fn another_copy_is_found_and_only_while_it_runs() {
        assert!(!super::another_copy_runs());
        let mut copy = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["platform::process::tests::a_copy_that_only_waits", "--exact", "--ignored"])
            .env("ATLAS_TEST_WAIT", "1")
            .spawn()
            .unwrap();
        let found = super::another_copy_runs();
        let _ = copy.kill();
        let _ = copy.wait();
        assert!(found);
        assert!(!super::another_copy_runs());
    }

    #[test]
    fn this_process_runs_this_program() {
        let own = std::env::current_exe().unwrap();
        assert_eq!(super::program_of(std::process::id()), own.file_name().unwrap().to_string_lossy());
        assert_eq!(super::program_of(u32::MAX - 1), "");
    }
}
