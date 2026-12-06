#![allow(clippy::missing_safety_doc)]

use std::time::Duration;

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

use crate::common::settings::ProcessPriority;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
pub struct NamedMutex {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
unsafe impl Send for NamedMutex {}
#[cfg(windows)]
unsafe impl Sync for NamedMutex {}

#[cfg(windows)]
impl NamedMutex {
    pub fn acquire(name: &str, timeout: Duration) -> Option<Self> {
        use windows_sys::Win32::Foundation::{CloseHandle, WAIT_ABANDONED, WAIT_OBJECT_0};
        use windows_sys::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};

        let name = wide(&format!("Local\\{name}"));
        unsafe {
            let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if handle.is_null() {
                return None;
            }
            let ms = timeout.as_millis().min(u32::MAX as u128) as u32;
            match WaitForSingleObject(handle, ms) {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Some(Self { handle }),
                _ => {
                    CloseHandle(handle);
                    None
                }
            }
        }
    }

    pub fn exists(name: &str) -> bool {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE as SYNCHRONIZE,
        };
        let name = wide(&format!("Local\\{name}"));
        unsafe {
            let handle = OpenMutexW(SYNCHRONIZE, 0, name.as_ptr());
            if handle.is_null() {
                false
            } else {
                CloseHandle(handle);
                true
            }
        }
    }
}

#[cfg(windows)]
impl Drop for NamedMutex {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::ReleaseMutex;
        unsafe {
            ReleaseMutex(self.handle);
            CloseHandle(self.handle);
        }
    }
}

#[cfg(not(windows))]
pub struct NamedMutex;
#[cfg(not(windows))]
impl NamedMutex {
    pub fn acquire(_name: &str, _timeout: Duration) -> Option<Self> {
        Some(Self)
    }
    pub fn exists(_name: &str) -> bool {
        false
    }
}

pub fn new_system() -> Option<System> {
    System::new().ok()
}

fn system_with_processes() -> System {
    let Some(mut sys) = new_system() else {
        return System::new_with_specifics(sysinfo::RefreshKind::nothing()).expect("sysinfo");
    };
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    sys
}

pub fn processes_by_name(name: &str) -> Vec<u32> {
    let want = name.trim_end_matches(".exe").to_ascii_lowercase();
    system_with_processes()
        .processes()
        .iter()
        .filter(|(_, p)| {
            p.name()
                .to_string_lossy()
                .to_ascii_lowercase()
                .trim_end_matches(".exe")
                == want
        })
        .map(|(pid, _)| pid.as_u32())
        .collect()
}

pub fn is_process_alive(pid: u32) -> bool {
    let Some(mut sys) = new_system() else {
        return false;
    };
    let spid = sysinfo::Pid::from_u32(pid);
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[spid]),
        true,
        ProcessRefreshKind::nothing(),
    );
    sys.process(spid).is_some()
}

pub fn kill_process(pid: u32) -> bool {
    let Some(mut sys) = new_system() else {
        return false;
    };
    let spid = sysinfo::Pid::from_u32(pid);
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[spid]),
        true,
        ProcessRefreshKind::nothing(),
    );
    sys.process(spid).is_some_and(|p| p.kill())
}

pub fn kill_by_name(name: &str) {
    for pid in processes_by_name(name) {
        if !kill_process(pid) {
            log::warn!("[win::kill_by_name] Failed to close process {pid} ({name})");
        }
    }
}

pub fn is_roblox_running() -> bool {
    !processes_by_name(crate::common::app::ROBLOX_PLAYER_APP_NAME).is_empty()
}

#[cfg(windows)]
pub fn set_priority(pid: u32, priority: ProcessPriority) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::*;

    let class = match priority {
        ProcessPriority::Idle => IDLE_PRIORITY_CLASS,
        ProcessPriority::BelowNormal => BELOW_NORMAL_PRIORITY_CLASS,
        ProcessPriority::Normal => NORMAL_PRIORITY_CLASS,
        ProcessPriority::AboveNormal => ABOVE_NORMAL_PRIORITY_CLASS,
        ProcessPriority::High => HIGH_PRIORITY_CLASS,
    };
    unsafe {
        let handle = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let ok = SetPriorityClass(handle, class) != 0;
        CloseHandle(handle);
        ok
    }
}

#[cfg(windows)]
pub fn disable_power_throttling(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
        PROCESS_SET_INFORMATION, ProcessPowerThrottling, SetProcessInformation,
    };
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: 0,
    };
    unsafe {
        let handle = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let ok = SetProcessInformation(
            handle,
            ProcessPowerThrottling,
            (&state as *const PROCESS_POWER_THROTTLING_STATE).cast(),
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        ) != 0;
        CloseHandle(handle);
        ok
    }
}

#[cfg(windows)]
pub fn performance_core_set() -> Option<Vec<u32>> {
    use windows_sys::Win32::System::SystemInformation::{
        GetSystemCpuSetInformation, SYSTEM_CPU_SET_INFORMATION,
    };
    unsafe {
        let mut len = 0u32;
        GetSystemCpuSetInformation(std::ptr::null_mut(), 0, &mut len, std::ptr::null_mut(), 0);
        if len == 0 {
            return None;
        }
        let mut buf = vec![0u64; (len as usize).div_ceil(8)];
        let base = buf.as_mut_ptr() as *mut u8;
        if GetSystemCpuSetInformation(
            base as *mut SYSTEM_CPU_SET_INFORMATION,
            len,
            &mut len,
            std::ptr::null_mut(),
            0,
        ) == 0
        {
            return None;
        }
        let mut sets = Vec::new();
        let mut offset = 0usize;
        while offset + std::mem::size_of::<SYSTEM_CPU_SET_INFORMATION>() <= len as usize {
            let entry = &*(base.add(offset) as *const SYSTEM_CPU_SET_INFORMATION);
            if entry.Size == 0 {
                break;
            }
            if entry.Type == 0 {
                let cpu = entry.Anonymous.CpuSet;
                sets.push((cpu.Id, cpu.EfficiencyClass));
            }
            offset += entry.Size as usize;
        }
        let best = sets.iter().map(|s| s.1).max()?;
        let worst = sets.iter().map(|s| s.1).min()?;
        (best != worst).then(|| {
            sets.into_iter()
                .filter(|s| s.1 == best)
                .map(|s| s.0)
                .collect()
        })
    }
}

#[cfg(windows)]
pub fn prefer_performance_cores(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_SET_LIMITED_INFORMATION, SetProcessDefaultCpuSets,
    };
    let Some(ids) = performance_core_set() else {
        return false;
    };
    unsafe {
        let handle = OpenProcess(PROCESS_SET_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let ok = SetProcessDefaultCpuSets(handle, ids.as_ptr(), ids.len() as u32) != 0;
        CloseHandle(handle);
        ok
    }
}

#[cfg(not(windows))]
pub fn prefer_performance_cores(_pid: u32) -> bool {
    false
}

#[cfg(windows)]
pub fn trim_working_set(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::EmptyWorkingSet;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
    };
    unsafe {
        let handle = OpenProcess(
            PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        );
        if handle.is_null() {
            return false;
        }
        let ok = EmptyWorkingSet(handle) != 0;
        CloseHandle(handle);
        ok
    }
}

#[cfg(windows)]
pub fn trim_self() {
    use windows_sys::Win32::System::ProcessStatus::EmptyWorkingSet;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        EmptyWorkingSet(GetCurrentProcess());
    }
}

#[cfg(windows)]
pub fn raise_gpu_priority(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    };
    type SetPriorityClass = unsafe extern "system" fn(*mut core::ffi::c_void, i32) -> i32;
    const ABOVE_NORMAL: i32 = 3;
    const HIGH: i32 = 4;
    unsafe {
        let gdi = LoadLibraryW(wide("gdi32.dll").as_ptr());
        if gdi.is_null() {
            return false;
        }
        let Some(proc) = GetProcAddress(
            gdi,
            c"D3DKMTSetProcessSchedulingPriorityClass".as_ptr().cast(),
        ) else {
            return false;
        };
        let set: SetPriorityClass = std::mem::transmute(proc);
        let handle = OpenProcess(
            PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        );
        if handle.is_null() {
            return false;
        }
        let ok = set(handle, HIGH) == 0 || set(handle, ABOVE_NORMAL) == 0;
        CloseHandle(handle);
        ok
    }
}

#[cfg(windows)]
pub fn keep_resident(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Memory::{
        QUOTA_LIMITS_HARDWS_MAX_DISABLE, QUOTA_LIMITS_HARDWS_MIN_DISABLE,
        SetProcessWorkingSetSizeEx,
    };
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SET_QUOTA,
    };
    unsafe {
        let mut mem: MEMORYSTATUSEX = std::mem::zeroed();
        mem.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut mem) == 0 {
            return false;
        }
        let handle = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let mut ok = false;
        if GetProcessMemoryInfo(handle, &mut counters, counters.cb) != 0 {
            let cap = (mem.ullTotalPhys / 6).min(1536 << 20) as usize;
            let min = (counters.WorkingSetSize / 4 * 3).min(cap);
            if min > 64 << 20 {
                ok = SetProcessWorkingSetSizeEx(
                    handle,
                    min,
                    min.saturating_mul(4),
                    QUOTA_LIMITS_HARDWS_MIN_DISABLE | QUOTA_LIMITS_HARDWS_MAX_DISABLE,
                ) != 0;
            }
        }
        CloseHandle(handle);
        ok
    }
}

#[cfg(windows)]
pub fn background_self() {
    use windows_sys::Win32::System::Threading::{
        BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
        ProcessPowerThrottling, SetPriorityClass, SetProcessInformation,
    };
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    };
    unsafe {
        SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            (&state as *const PROCESS_POWER_THROTTLING_STATE).cast(),
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
    }
}

#[cfg(not(windows))]
pub fn raise_gpu_priority(_pid: u32) -> bool {
    false
}
#[cfg(not(windows))]
pub fn keep_resident(_pid: u32) -> bool {
    false
}
#[cfg(not(windows))]
pub fn background_self() {}
#[cfg(not(windows))]
pub fn set_priority(_pid: u32, _priority: ProcessPriority) -> bool {
    false
}
#[cfg(not(windows))]
pub fn trim_working_set(_pid: u32) -> bool {
    false
}
#[cfg(not(windows))]
pub fn trim_self() {}

#[cfg(windows)]
pub mod window {
    use std::time::{Duration, Instant};

    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    use super::wide;

    pub type Hwnd = isize;

    struct Search {
        pid: u32,
        found: HWND,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> i32 {
        unsafe {
            let search = &mut *(lparam as *mut Search);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            let mut r = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetWindowRect(hwnd, &mut r);
            let big_enough = r.right - r.left >= 64 && r.bottom - r.top >= 64;
            if pid == search.pid
                && IsWindowVisible(hwnd) != 0
                && GetWindow(hwnd, GW_OWNER).is_null()
                && big_enough
            {
                search.found = hwnd;
                return 0;
            }
            1
        }
    }

    pub fn main_window(pid: u32) -> Option<Hwnd> {
        let mut search = Search {
            pid,
            found: std::ptr::null_mut(),
        };
        unsafe {
            EnumWindows(Some(enum_proc), &mut search as *mut Search as LPARAM);
        }
        (!search.found.is_null()).then_some(search.found as Hwnd)
    }

    pub fn wait_for_main_window(pid: u32, timeout: Duration) -> Option<Hwnd> {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if let Some(h) = main_window(pid) {
                return Some(h);
            }
            if !super::is_process_alive(pid) {
                return None;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        None
    }

    pub fn foreground_pid() -> Option<u32> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return None;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            Some(pid)
        }
    }

    pub fn is_minimized(hwnd: Hwnd) -> bool {
        unsafe { IsIconic(hwnd as HWND) != 0 }
    }

    pub fn get_title(hwnd: Hwnd) -> String {
        let mut buf = [0u16; 512];
        let len = unsafe { GetWindowTextW(hwnd as HWND, buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..len.max(0) as usize])
    }

    pub fn set_title(hwnd: Hwnd, title: &str) {
        let w = wide(title);
        unsafe {
            SetWindowTextW(hwnd as HWND, w.as_ptr());
        }
    }

    pub fn set_icon_from_file(hwnd: Hwnd, ico_path: &str) -> bool {
        let w = wide(ico_path);
        unsafe {
            let icon = LoadImageW(
                std::ptr::null_mut(),
                w.as_ptr(),
                IMAGE_ICON,
                0,
                0,
                LR_LOADFROMFILE | LR_DEFAULTSIZE,
            );
            if icon.is_null() {
                return false;
            }
            SendMessageW(hwnd as HWND, WM_SETICON, ICON_BIG as usize, icon as isize);
            SendMessageW(hwnd as HWND, WM_SETICON, ICON_SMALL as usize, icon as isize);
            true
        }
    }

    pub fn fake_borderless(hwnd: Hwnd) {
        const STRIP: u32 =
            WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU;
        unsafe {
            let h = hwnd as HWND;
            let style = GetWindowLongW(h, GWL_STYLE) as u32;
            SetWindowLongW(h, GWL_STYLE, (style & !STRIP) as i32);
            let width = GetSystemMetrics(SM_CXSCREEN);
            let height = GetSystemMetrics(SM_CYSCREEN);
            SetWindowPos(
                h,
                std::ptr::null_mut(),
                0,
                0,
                width,
                height + 1,
                SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
        }
    }

    pub fn bring_to_front(hwnd: Hwnd) {
        unsafe {
            SetForegroundWindow(hwnd as HWND);
        }
    }

    #[allow(dead_code)]
    pub fn rect(hwnd: Hwnd) -> Option<(i32, i32, i32, i32)> {
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        unsafe {
            (GetWindowRect(hwnd as HWND, &mut r) != 0).then_some((r.left, r.top, r.right, r.bottom))
        }
    }
}

#[cfg(windows)]
pub fn free_disk_space(path: &std::path::Path) -> Option<u64> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut probe = path.to_path_buf();
    while !probe.exists() {
        if !probe.pop() {
            return None;
        }
    }
    let w = wide(&probe.to_string_lossy());
    let mut free = 0u64;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            w.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(free)
}

#[cfg(not(windows))]
pub fn free_disk_space(_path: &std::path::Path) -> Option<u64> {
    None
}

pub use rfd::{MessageButtons, MessageDialogResult, MessageLevel};

pub fn message_box(
    text: &str,
    level: MessageLevel,
    buttons: MessageButtons,
) -> MessageDialogResult {
    rfd::MessageDialog::new()
        .set_title(crate::common::app::PROJECT_NAME)
        .set_description(crate::ui::i18n::tr(text))
        .set_level(level)
        .set_buttons(buttons)
        .show()
}

pub fn info(text: &str) {
    message_box(text, MessageLevel::Info, MessageButtons::Ok);
}

pub fn warn(text: &str) {
    message_box(text, MessageLevel::Warning, MessageButtons::Ok);
}

pub fn error(text: &str) {
    message_box(text, MessageLevel::Error, MessageButtons::Ok);
}

pub fn ask_yes_no(text: &str, level: MessageLevel) -> bool {
    matches!(
        message_box(text, level, MessageButtons::YesNo),
        MessageDialogResult::Yes
    )
}

#[cfg(test)]
mod potato_tests {
    #[test]
    fn potato_calls_succeed_on_self() {
        let pid = std::process::id();
        assert!(super::raise_gpu_priority(pid), "gpu priority");
        let ballast = vec![1u8; 128 << 20];
        assert!(super::keep_resident(pid), "keep resident");
        assert_eq!(
            ballast.iter().map(|b| *b as usize).sum::<usize>(),
            128 << 20
        );
        super::background_self();
    }
}
