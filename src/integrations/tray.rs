use std::cell::RefCell;
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_into<const N: usize>(dst: &mut [u16; N], s: &str) {
    let w: Vec<u16> = s.encode_utf16().take(N - 1).collect();
    dst[..w.len()].copy_from_slice(&w);
    dst[w.len()] = 0;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayCommand {
    ToggleRichPresence,
    CopyInvite,
    ServerDetails,
    RejoinLast,
    CloseRoblox,
}

pub struct MenuState {
    pub title: String,
    pub rich_presence: Option<bool>,
    pub can_invite: bool,
    pub server_details: Option<String>,
    pub can_rejoin: bool,
}

pub trait TrayHandler {
    fn tick(&mut self, tray: &Tray) -> bool;
    fn menu(&self) -> MenuState;
    fn command(&mut self, tray: &Tray, command: TrayCommand);
}

pub struct Tray {
    hwnd: HWND,
}

const WM_TRAY: u32 = WM_APP + 1;
const TIMER_ID: usize = 1;

thread_local! {
    static HANDLER: RefCell<Option<Box<dyn TrayHandler>>> = RefCell::new(None);
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
}

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid
}

impl Tray {
    pub fn notify(&self, title: &str, text: &str) {
        let mut nid = icon_data(self.hwnd);
        nid.uFlags = NIF_INFO;
        copy_into(&mut nid.szInfoTitle, title);
        copy_into(&mut nid.szInfo, text);
        nid.dwInfoFlags = NIIF_INFO;
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER if wparam == TIMER_ID => {
            let keep = with_handler(|h, t| h.tick(t)).unwrap_or(false);
            if !keep {
                unsafe { PostQuitMessage(0) };
            }
            0
        }
        WM_TRAY => {
            let event = (lparam & 0xFFFF) as u32;
            if event == WM_RBUTTONUP || event == WM_CONTEXTMENU || event == WM_LBUTTONUP {
                show_menu(hwnd);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn with_handler<R>(f: impl FnOnce(&mut dyn TrayHandler, &Tray) -> R) -> Option<R> {
    HANDLER.with(|h| {
        TRAY.with(|t| {
            let mut h = h.borrow_mut();
            let t = t.borrow();
            match (h.as_mut(), t.as_ref()) {
                (Some(h), Some(t)) => Some(f(h.as_mut(), t)),
                _ => None,
            }
        })
    })
}

fn show_menu(hwnd: HWND) {
    let Some(state) = with_handler(|h, _| h.menu()) else {
        return;
    };
    unsafe {
        let menu = CreatePopupMenu();
        let add = |id: usize, text: &str, flags: u32| {
            let w = wide(text);
            AppendMenuW(menu, MF_STRING | flags, id, w.as_ptr());
        };
        add(0, &state.title, MF_GRAYED);
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        if let Some(on) = state.rich_presence {
            add(
                1,
                "Discord Rich Presence",
                if on { MF_CHECKED } else { MF_UNCHECKED },
            );
        }
        if state.can_invite {
            add(2, crate::ui::i18n::tr("Copy invite link"), 0);
        }
        if let Some(details) = &state.server_details {
            add(3, details, 0);
        }
        if state.can_rejoin {
            add(4, crate::ui::i18n::tr("Rejoin last server"), 0);
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        add(5, crate::ui::i18n::tr("Close Roblox"), 0);

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let picked = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            hwnd,
            std::ptr::null(),
        );
        DestroyMenu(menu);

        let command = match picked {
            1 => TrayCommand::ToggleRichPresence,
            2 => TrayCommand::CopyInvite,
            3 => TrayCommand::ServerDetails,
            4 => TrayCommand::RejoinLast,
            5 => TrayCommand::CloseRoblox,
            _ => return,
        };
        with_handler(|h, t| h.command(t, command));
    }
}

pub fn run(tooltip: &str, handler: impl TrayHandler + 'static) {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = wide("RuststrapTray");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            log::warn!("[Tray] Couldn't create the tray window");
            return;
        }

        let mut icon = LoadImageW(instance, 1 as _, IMAGE_ICON, 16, 16, 0) as HICON;
        if icon.is_null() {
            icon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
        }
        let mut nid = icon_data(hwnd);
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = icon;
        copy_into(&mut nid.szTip, tooltip);
        Shell_NotifyIconW(NIM_ADD, &nid);

        HANDLER.with(|h| *h.borrow_mut() = Some(Box::new(handler)));
        TRAY.with(|t| *t.borrow_mut() = Some(Tray { hwnd }));
        SetTimer(
            hwnd,
            TIMER_ID,
            Duration::from_secs(1).as_millis() as u32,
            None,
        );
        with_handler(|h, t| h.tick(t));

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        KillTimer(hwnd, TIMER_ID);
        Shell_NotifyIconW(NIM_DELETE, &icon_data(hwnd));
        DestroyWindow(hwnd);
        HANDLER.with(|h| *h.borrow_mut() = None);
        TRAY.with(|t| *t.borrow_mut() = None);
    }
}

pub fn copy_to_clipboard(text: &str) -> bool {
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock,
    };
    const CF_UNICODETEXT: u32 = 13;
    let w = wide(text);
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        EmptyClipboard();
        let bytes = w.len() * 2;
        let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        let ok = if mem.is_null() {
            false
        } else {
            let ptr = GlobalLock(mem) as *mut u16;
            std::ptr::copy_nonoverlapping(w.as_ptr(), ptr, w.len());
            GlobalUnlock(mem);
            !SetClipboardData(CF_UNICODETEXT, mem).is_null()
        };
        CloseClipboard();
        ok
    }
}
