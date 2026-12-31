//! What only Windows has: the icon beside the clock, keeping to one running
//! copy, and the file picker. Elsewhere (used for development) these do nothing.

/// What the tray icon, or a second copy of the app, asks the window to do.
#[derive(Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Request {
    Open,
    Quit,
}

#[cfg(windows)]
pub use windows::*;

#[cfg(not(windows))]
mod elsewhere {
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::Receiver;

    use super::Request;

    pub fn claim(_folder: &Path) -> bool {
        true
    }

    pub struct Tray;

    impl Tray {
        pub fn new(_folder: &Path, _send: impl Fn(Request) + 'static) -> Option<Tray> {
            None
        }

        pub fn show(&mut self, _tooltip: &str) -> bool {
            false
        }

        pub fn update(&mut self, _tooltip: &str) {}

        pub fn hide(&mut self) {}
    }

    pub fn pick_calendar_file() -> Option<Receiver<Option<PathBuf>>> {
        None
    }
}

#[cfg(not(windows))]
pub use elsewhere::*;

#[cfg(windows)]
mod windows {
    use std::cell::{Cell, OnceCell, RefCell};
    use std::ffi::OsString;
    use std::mem::{size_of, zeroed};
    use std::os::windows::ffi::OsStringExt;
    use std::path::{Path, PathBuf};
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::mpsc::{self, Receiver};
    use std::time::Duration;

    use windows_sys::Win32::Foundation::{
        ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM,
    };
    use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR,
        OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY,
        NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyMenu, DestroyWindow, FindWindowW, GetCursorPos, GetSystemMetrics, IMAGE_ICON,
        LoadImageW, MF_SEPARATOR, MF_STRING, PostMessageW, RegisterClassW,
        RegisterWindowMessageW, SM_CXSMICON, SM_CYSMICON, SetForegroundWindow,
        SetMenuDefaultItem, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
        WM_APP, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSW,
        WS_EX_TOOLWINDOW, WS_OVERLAPPED,
    };

    use super::Request;

    const CLASS: &str = "StudyTrackerTray";
    /// Sent by the tray icon.
    const FROM_ICON: u32 = WM_APP + 1;
    /// Sent by a second copy of the app.
    const SHOW_YOURSELF: u32 = WM_APP + 2;
    /// A click on the pop-up note above the icon.
    const NOTE_CLICKED: u32 = 0x405;
    const MENU_OPEN: usize = 1;
    const MENU_QUIT: usize = 2;

    /// The main window, which owns the file picker.
    static OWNER: AtomicIsize = AtomicIsize::new(0);

    thread_local! {
        static SEND: OnceCell<Box<dyn Fn(Request)>> = const { OnceCell::new() };
        static IN_TRAY: Cell<bool> = const { Cell::new(false) };
        static TASKBAR_RESTARTED: Cell<u32> = const { Cell::new(0) };
        /// What hovering over the icon says.
        static TOOLTIP: RefCell<String> = const { RefCell::new(String::new()) };
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    /// A fixed-size field, always with a zero at the end. Filled separately
    /// because the 32-bit structures are packed.
    fn field<const N: usize>(text: &str) -> [u16; N] {
        let mut field = [0; N];
        for (slot, unit) in field.iter_mut().zip(text.encode_utf16().take(N - 1)) {
            *slot = unit;
        }
        field
    }

    /// Tells copies that use different data folders apart.
    fn tag(folder: &Path) -> String {
        let text = folder.to_string_lossy().to_lowercase();
        let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        format!("StudyTracker-{hash:016x}")
    }

    pub fn set_owner(window: isize) {
        OWNER.store(window, Ordering::Relaxed);
    }

    /// Claims this data folder, so two copies never write over each other.
    /// False when another copy has it; that one is asked to show itself.
    pub fn claim(folder: &Path) -> bool {
        let tag = tag(folder);
        let name = wide(&format!("Local\\{tag}"));
        // SAFETY: the name is null-terminated. The handle is deliberately kept
        // until the process ends.
        let taken = unsafe {
            let mutex = CreateMutexW(null(), 0, name.as_ptr());
            mutex != 0 && GetLastError() == ERROR_ALREADY_EXISTS
        };
        if !taken {
            return true;
        }
        let (class, title) = (wide(CLASS), wide(&tag));
        // The other copy may still be starting.
        for _ in 0..30 {
            // SAFETY: both strings are null-terminated.
            unsafe {
                let other = FindWindowW(class.as_ptr(), title.as_ptr());
                if other != 0 {
                    AllowSetForegroundWindow(u32::MAX);
                    PostMessageW(other, SHOW_YOURSELF, 0, 0);
                    return false;
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        crate::shell::message_box("Study Tracker is already running.");
        false
    }

    fn send(request: Request) {
        SEND.with(|s| {
            if let Some(send) = s.get() {
                send(request);
            }
        });
    }

    fn icon_data(window: HWND) -> NOTIFYICONDATAW {
        // SAFETY: the structure is plain numbers and arrays, so zero is valid.
        let mut data: NOTIFYICONDATAW = unsafe { zeroed() };
        data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = window;
        data.uID = 1;
        data
    }

    fn add_icon(window: HWND) -> bool {
        let mut data = icon_data(window);
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = FROM_ICON;
        data.szTip = TOOLTIP.with_borrow(|text| field(text));
        // SAFETY: resource 1 is the icon build.rs puts in the .exe.
        unsafe {
            data.hIcon = LoadImageW(
                GetModuleHandleW(null()),
                1 as *const u16,
                IMAGE_ICON,
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
                0,
            );
            Shell_NotifyIconW(NIM_ADD, &data) != 0
        }
    }

    fn show_menu(window: HWND) {
        let (open, quit) = (wide("Open Study Tracker"), wide("Quit"));
        // SAFETY: the menu lives only for this call.
        let chosen = unsafe {
            let menu = CreatePopupMenu();
            AppendMenuW(menu, MF_STRING, MENU_OPEN, open.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, MENU_QUIT, quit.as_ptr());
            SetMenuDefaultItem(menu, MENU_OPEN as u32, 0);
            let mut at = POINT { x: 0, y: 0 };
            GetCursorPos(&mut at);
            // Without these two the menu doesn't close on a click elsewhere.
            SetForegroundWindow(window);
            let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
            let chosen = TrackPopupMenu(menu, flags, at.x, at.y, 0, window, null());
            PostMessageW(window, WM_NULL, 0, 0);
            DestroyMenu(menu);
            chosen as usize
        };
        match chosen {
            MENU_OPEN => send(Request::Open),
            MENU_QUIT => send(Request::Quit),
            _ => {}
        }
    }

    unsafe extern "system" fn handle(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match message {
            FROM_ICON => match lparam as u32 {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK | NOTE_CLICKED => send(Request::Open),
                WM_RBUTTONUP => show_menu(window),
                _ => {}
            },
            SHOW_YOURSELF => send(Request::Open),
            m if m != 0 && m == TASKBAR_RESTARTED.get() => {
                // Explorer started again and forgot the icon.
                if IN_TRAY.get() {
                    add_icon(window);
                }
            }
            // SAFETY: passing on exactly what Windows gave us.
            _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
        }
        0
    }

    /// A window that is never shown; it hears the icon and second copies.
    pub struct Tray {
        window: HWND,
        noted: bool,
    }

    impl Tray {
        pub fn new(folder: &Path, send: impl Fn(Request) + 'static) -> Option<Tray> {
            SEND.with(|s| s.set(Box::new(send)).ok())?;
            let (class, title) = (wide(CLASS), wide(&tag(folder)));
            let restarted = wide("TaskbarCreated");
            // SAFETY: the strings are null-terminated and `handle` has the
            // signature Windows expects.
            let window = unsafe {
                TASKBAR_RESTARTED.set(RegisterWindowMessageW(restarted.as_ptr()));
                let instance = GetModuleHandleW(null());
                let mut kind: WNDCLASSW = zeroed();
                kind.lpfnWndProc = Some(handle);
                kind.hInstance = instance;
                kind.lpszClassName = class.as_ptr();
                RegisterClassW(&kind);
                CreateWindowExW(
                    WS_EX_TOOLWINDOW,
                    class.as_ptr(),
                    title.as_ptr(),
                    WS_OVERLAPPED,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    instance,
                    null(),
                )
            };
            (window != 0).then_some(Tray {
                window,
                noted: false,
            })
        }

        /// Puts the icon beside the clock. False if Windows wouldn't.
        pub fn show(&mut self, tooltip: &str) -> bool {
            TOOLTIP.set(tooltip.to_owned());
            if !add_icon(self.window) {
                return false;
            }
            IN_TRAY.set(true);
            if !self.noted {
                self.noted = true;
                let mut data = icon_data(self.window);
                data.uFlags = NIF_INFO;
                data.dwInfoFlags = NIIF_INFO;
                data.szInfoTitle = field("Still running");
                data.szInfo =
                    field("Click the icon to open Study Tracker, or right-click it to quit.");
                // SAFETY: the structure is complete.
                unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
            }
            true
        }

        /// Changes what hovering over the icon says.
        pub fn update(&mut self, tooltip: &str) {
            if !IN_TRAY.get() || TOOLTIP.with_borrow(|text| text == tooltip) {
                return;
            }
            TOOLTIP.set(tooltip.to_owned());
            let mut data = icon_data(self.window);
            data.uFlags = NIF_TIP;
            data.szTip = field(tooltip);
            // SAFETY: the structure is complete.
            unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
        }

        pub fn hide(&mut self) {
            if IN_TRAY.replace(false) {
                // SAFETY: removes only our own icon.
                unsafe { Shell_NotifyIconW(NIM_DELETE, &icon_data(self.window)) };
            }
        }
    }

    impl Drop for Tray {
        fn drop(&mut self) {
            self.hide();
            // SAFETY: our own window, on the thread that made it.
            unsafe { DestroyWindow(self.window) };
        }
    }

    unsafe fn ask_for_file(owner: isize) -> Option<PathBuf> {
        let filter: Vec<u16> = "Calendar files (*.ics)\0*.ics\0All files\0*.*\0\0"
            .encode_utf16()
            .collect();
        let title = wide("Choose a calendar file");
        let mut file = [0u16; 2048];
        // SAFETY: every pointer outlives the call and the buffer size is given.
        unsafe {
            CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as _);
            let mut ask: OPENFILENAMEW = zeroed();
            ask.lStructSize = size_of::<OPENFILENAMEW>() as u32;
            ask.hwndOwner = owner;
            ask.lpstrFilter = filter.as_ptr();
            ask.lpstrFile = file.as_mut_ptr();
            ask.nMaxFile = file.len() as u32;
            ask.lpstrTitle = title.as_ptr();
            ask.Flags = OFN_EXPLORER
                | OFN_FILEMUSTEXIST
                | OFN_PATHMUSTEXIST
                | OFN_HIDEREADONLY
                | OFN_NOCHANGEDIR;
            if GetOpenFileNameW(&mut ask) == 0 {
                return None;
            }
        }
        let length = file.iter().position(|&u| u == 0)?;
        Some(OsString::from_wide(&file[..length]).into())
    }

    /// Opens the picker on its own thread, so the window keeps drawing.
    pub fn pick_calendar_file() -> Option<Receiver<Option<PathBuf>>> {
        let (send, receive) = mpsc::channel();
        let owner = OWNER.load(Ordering::Relaxed);
        std::thread::spawn(move || {
            // SAFETY: the owner is our own main window.
            let _ = send.send(unsafe { ask_for_file(owner) });
        });
        Some(receive)
    }
}
