use std::path::Path;

use anyhow::{Result, anyhow, bail};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn shell_execute_ex(
    file: &Path,
    args: &str,
    workdir: &Path,
    verb: Option<&str>,
) -> Result<Option<u32>> {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError};
    use windows_sys::Win32::System::Threading::GetProcessId;
    use windows_sys::Win32::UI::Shell::{
        SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let file_w = wide(&file.to_string_lossy());
    let args_w = wide(args);
    let dir_w = wide(&workdir.to_string_lossy());
    let verb_w = verb.map(wide);

    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb_w.as_ref().map_or(std::ptr::null(), |v| v.as_ptr());
    info.lpFile = file_w.as_ptr();
    info.lpParameters = if args.is_empty() {
        std::ptr::null()
    } else {
        args_w.as_ptr()
    };
    info.lpDirectory = dir_w.as_ptr();
    info.nShow = SW_SHOWNORMAL;

    unsafe {
        if ShellExecuteExW(&mut info) == 0 {
            let err = GetLastError();
            if err == 1223 {
                bail!("cancelled by user (UAC)");
            }
            return Err(anyhow!(
                "ShellExecuteEx failed for {} (error {err})",
                file.display()
            ));
        }
        if info.hProcess.is_null() {
            return Ok(None);
        }
        let pid = GetProcessId(info.hProcess);
        CloseHandle(info.hProcess);
        Ok(Some(pid))
    }
}

pub fn shell_execute(file: &Path, args: &str, workdir: &Path) -> Result<Option<u32>> {
    shell_execute_ex(file, args, workdir, None)
}

pub fn run_elevated(file: &Path, args: &str, workdir: &Path) -> Result<u32> {
    shell_execute_ex(file, args, workdir, Some("runas"))?
        .ok_or_else(|| anyhow!("no process handle returned"))
}
