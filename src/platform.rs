//! Windows integration: tray icon, hidden-start support and desktop toast
//! notifications rendered by our own topmost notification window (so they are
//! visible on the desktop even while the launcher is hidden in the tray).
//!
//! The tray lives on a background thread with a message-only window. A timer
//! posts WM_PAINT to the hidden eframe window while it is not visible, because
//! winit/eframe stops delivering redraw updates to an invisible window; this
//! keeps friends/presence polling and invite notifications alive in the tray.

use std::sync::atomic::{AtomicBool, Ordering};

static SHOW_REQUEST: AtomicBool = AtomicBool::new(false);
static EXIT_REQUEST: AtomicBool = AtomicBool::new(false);

pub fn take_show_request() -> bool {
    SHOW_REQUEST.swap(false, Ordering::SeqCst)
}

pub fn take_exit_request() -> bool {
    EXIT_REQUEST.swap(false, Ordering::SeqCst)
}

/// Starts native Windows window dragging (HTCAPTION), which also works when
/// the pointer started over an embedded WebView2 child window.
pub fn start_window_drag() {
    #[cfg(windows)]
    win::start_window_drag();
}

pub fn notify(title: &str, body: &str) {
    #[cfg(windows)]
    win::notify(title, body);
    #[cfg(not(windows))]
    {
        let _ = (title, body);
    }
}

pub fn set_main_window<W: raw_window_handle::HasWindowHandle>(window: &W) {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(handle) = window.window_handle() {
            if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                win::set_main_hwnd(win32.hwnd.get() as isize);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = window;
    }
}

#[cfg(windows)]
pub struct Tray {
    hwnd: isize,
}

#[cfg(windows)]
impl Tray {
    pub fn start() -> Option<Self> {
        win::start()
    }
}

#[cfg(windows)]
impl Drop for Tray {
    fn drop(&mut self) {
        if self.hwnd != 0 {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                    self.hwnd as _,
                    win::WM_QUIT_TRAY,
                    0,
                    0,
                );
            }
        }
    }
}

#[cfg(not(windows))]
pub struct Tray;

#[cfg(not(windows))]
impl Tray {
    pub fn start() -> Option<Self> {
        None
    }
}

#[cfg(windows)]
mod win {
    use super::{EXIT_REQUEST, SHOW_REQUEST};
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::path::PathBuf;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::mpsc;
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
        FrameRect, InvalidateRect, SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY,
        CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DT_END_ELLIPSIS, DT_NOPREFIX,
        DT_SINGLELINE, DT_WORDBREAK, FF_DONTCARE, FW_NORMAL, HDC, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
        TRANSPARENT,
    };
    use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
    use windows_sys::Win32::UI::Shell::{
        ExtractIconExW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
        NIM_MODIFY, NIM_SETVERSION, NIN_SELECT, NOTIFYICONDATAW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
        DestroyWindow, DispatchMessageW, DrawIconEx, GetClientRect, GetCursorPos, GetMessageW, IsIconic,
        IsWindowVisible, KillTimer, LoadImageW, PostMessageW, PostQuitMessage, RegisterClassW,
        SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow, SystemParametersInfoW, TrackPopupMenu,
        TranslateMessage, HICON, HMENU, MSG, MF_SEPARATOR, MF_STRING, SW_RESTORE, SW_SHOW,
        SW_SHOWNOACTIVATE, TPM_BOTTOMALIGN, TPM_RIGHTBUTTON, WM_APP, WM_COMMAND, WM_CONTEXTMENU,
        WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_PAINT, WM_RBUTTONUP, WM_TIMER,
        WNDCLASSW, DI_NORMAL, HWND_TOPMOST, IMAGE_ICON, LR_DEFAULTSIZE, LR_LOADFROMFILE,
        SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    #[link(name = "user32")]
    extern "system" {
        fn GetDpiForWindow(hwnd: HWND) -> u32;
        fn ReleaseCapture() -> i32;
    }

    pub const WM_QUIT_TRAY: u32 = WM_APP + 2;
    const WM_TRAY: u32 = WM_APP + 1;
    const WM_TRAY_NOTIFY: u32 = WM_APP + 3;
    const TRAY_UID: u32 = 1;
    const MENU_OPEN: usize = 1;
    const MENU_EXIT: usize = 2;
    const TIMER_ID: usize = 1;
    const TOAST_TIMER_ID: usize = 1;
    const NIN_KEYSELECT: u32 = 0x0401;
    const DT_LEFT: u32 = 0;
    const TRAY_CLASS: &str = "TheButcherLauncherTrayClass";
    const TRAY_TITLE: &str = "TheButcherLauncherTray";
    const TOAST_CLASS: &str = "TheButcherLauncherToastClass";

    static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
    static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
    static TRAY_ICON: AtomicIsize = AtomicIsize::new(0);

    #[derive(Clone)]
    struct ToastContent {
        title: String,
        body: String,
    }

    thread_local! {
        static TOAST_HWND: Cell<isize> = const { Cell::new(0) };
        static TOAST_CURRENT: RefCell<Option<ToastContent>> = const { RefCell::new(None) };
        static TOAST_QUEUE: RefCell<VecDeque<ToastContent>> = RefCell::new(VecDeque::new());
    }

    pub fn set_main_hwnd(hwnd: isize) {
        MAIN_HWND.store(hwnd, Ordering::SeqCst);
    }

    pub fn start_window_drag() {
        const WM_NCLBUTTONDOWN: u32 = 0x00A1;
        const HTCAPTION: usize = 2;
        unsafe {
            let hwnd = MAIN_HWND.load(Ordering::SeqCst) as HWND;
            if hwnd.is_null() {
                return;
            }
            ReleaseCapture();
            PostMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION, 0);
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn copy_wide(dst: &mut [u16], text: &str) {
        dst.fill(0);
        let mut n = 0usize;
        for unit in text.encode_utf16() {
            if n + 1 >= dst.len() {
                break;
            }
            dst[n] = unit;
            n += 1;
        }
        dst[n] = 0;
    }

    fn rgb(r: u8, g: u8, b: u8) -> u32 {
        (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
    }

    fn dpi_scale(hwnd: HWND) -> f32 {
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        if dpi == 0 {
            1.0
        } else {
            (dpi as f32 / 96.0).clamp(1.0, 2.5)
        }
    }

    pub fn start() -> Option<super::Tray> {
        let (tx, rx) = mpsc::channel::<Option<isize>>();
        std::thread::Builder::new()
            .name("tb-tray".to_owned())
            .spawn(move || unsafe {
                run(tx);
            })
            .ok()?;
        match rx.recv_timeout(Duration::from_secs(3)) {
            Ok(Some(hwnd)) if hwnd != 0 => Some(super::Tray { hwnd }),
            _ => None,
        }
    }

    unsafe fn run(tx: mpsc::Sender<Option<isize>>) {
        let hinstance = GetModuleHandleW(null());
        let class_name = wide(TRAY_CLASS);
        let window_title = wide(TRAY_TITLE);
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(tray_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
        };
        RegisterClassW(&wc);
        let toast_class = wide(TOAST_CLASS);
        let twc = WNDCLASSW {
            lpfnWndProc: Some(toast_proc),
            lpszClassName: toast_class.as_ptr(),
            ..wc
        };
        RegisterClassW(&twc);

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            window_title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            windows_sys::Win32::UI::WindowsAndMessaging::HWND_MESSAGE,
            null_mut(),
            hinstance,
            null(),
        );
        if hwnd.is_null() {
            let _ = tx.send(None);
            return;
        }

        let hicon = load_app_icon(hinstance);
        TRAY_ICON.store(hicon as isize, Ordering::SeqCst);

        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = TRAY_UID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = hicon;
        copy_wide(&mut nid.szTip, "TheButcherLauncher");
        if Shell_NotifyIconW(NIM_ADD, &nid) == 0 {
            if !hicon.is_null() {
                DestroyIcon(hicon);
            }
            DestroyWindow(hwnd);
            let _ = tx.send(None);
            return;
        }
        TRAY_HWND.store(hwnd as isize, Ordering::SeqCst);
        let mut version_nid: NOTIFYICONDATAW = std::mem::zeroed();
        version_nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        version_nid.hWnd = hwnd;
        version_nid.uID = TRAY_UID;
        version_nid.Anonymous.uVersion = 4;
        Shell_NotifyIconW(NIM_SETVERSION, &version_nid);
        let _ = tx.send(Some(hwnd as isize));
        SetTimer(hwnd, TIMER_ID, 120, None);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        KillTimer(hwnd, TIMER_ID);
        let toast = TOAST_HWND.get();
        if toast != 0 {
            TOAST_QUEUE.with(|q| q.borrow_mut().clear());
            DestroyWindow(toast as HWND);
        }
        let mut del: NOTIFYICONDATAW = std::mem::zeroed();
        del.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        del.hWnd = hwnd;
        del.uID = TRAY_UID;
        Shell_NotifyIconW(NIM_DELETE, &del);
        if !hicon.is_null() {
            DestroyIcon(hicon);
        }
        TRAY_HWND.store(0, Ordering::SeqCst);
        DestroyWindow(hwnd);
    }

    unsafe fn load_app_icon(hinstance: *mut c_void) -> HICON {
        let _ = hinstance;
        let mut exe_buf = vec![0u16; 1024];
        let exe_len = GetModuleFileNameW(null_mut(), exe_buf.as_mut_ptr(), exe_buf.len() as u32);
        let mut large: HICON = null_mut();
        let mut small: HICON = null_mut();
        if exe_len > 0 {
            ExtractIconExW(exe_buf.as_ptr(), 0, &mut large, &mut small, 1);
        }
        if !large.is_null() {
            return large;
        }
        if !small.is_null() {
            return small;
        }
        let mut candidates: Vec<PathBuf> = Vec::new();
        candidates.push(crate::settings::settings_dir().join("assets").join("icon.ico"));
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("assets").join("icon.ico"));
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("assets").join("icon.ico"));
                if let Some(parent) = dir.parent().and_then(|p| p.parent()) {
                    candidates.push(parent.join("assets").join("icon.ico"));
                }
            }
        }
        for path in candidates {
            if !path.is_file() {
                continue;
            }
            let wide_path = wide(&path.to_string_lossy());
            let loaded = LoadImageW(
                null_mut(),
                wide_path.as_ptr(),
                IMAGE_ICON,
                32,
                32,
                LR_LOADFROMFILE | LR_DEFAULTSIZE,
            );
            if !loaded.is_null() {
                return loaded as HICON;
            }
        }
        null_mut()
    }

    unsafe extern "system" fn tray_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_TRAY => {
                let event = (lparam as u32) & 0xFFFF;
                match event {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK | NIN_SELECT | NIN_KEYSELECT => show_main(),
                    WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
                    _ => {}
                }
                0
            }
            WM_COMMAND => {
                match wparam & 0xFFFF {
                    MENU_OPEN => show_main(),
                    MENU_EXIT => {
                        EXIT_REQUEST.store(true, Ordering::SeqCst);
                        wake_main();
                    }
                    _ => {}
                }
                0
            }
            WM_TRAY_NOTIFY => {
                let ptr = lparam as *mut ToastContent;
                if !ptr.is_null() {
                    let content = *Box::from_raw(ptr);
                    enqueue_toast(content);
                }
                0
            }
            WM_TIMER => {
                let main = MAIN_HWND.load(Ordering::SeqCst) as HWND;
                if !main.is_null() && IsWindowVisible(main) == 0 {
                    PostMessageW(main, WM_PAINT, 0, 0);
                }
                0
            }
            WM_QUIT_TRAY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe extern "system" fn toast_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_PAINT => {
                paint_toast(hwnd);
                0
            }
            WM_ERASEBKGND => 1,
            WM_TIMER => {
                DestroyWindow(hwnd);
                0
            }
            WM_LBUTTONUP => {
                show_main();
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                KillTimer(hwnd, TOAST_TIMER_ID);
                TOAST_HWND.set(0);
                TOAST_CURRENT.replace(None);
                let next = TOAST_QUEUE.with(|q| q.borrow_mut().pop_front());
                if let Some(next) = next {
                    show_toast(next);
                }
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe fn paint_toast(hwnd: HWND) {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        if hdc.is_null() {
            return;
        }
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rc);
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        let scale = dpi_scale(hwnd);

        let bg = CreateSolidBrush(rgb(24, 18, 23));
        FillRect(hdc, &rc, bg);
        DeleteObject(bg as _);
        let border = CreateSolidBrush(rgb(63, 50, 60));
        let frame = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        FrameRect(hdc, &frame, border);
        DeleteObject(border as _);
        let accent_rect = RECT {
            left: 0,
            top: 0,
            right: (4.0 * scale).round().max(2.0) as i32,
            bottom: h,
        };
        let accent = CreateSolidBrush(rgb(189, 18, 82));
        FillRect(hdc, &accent_rect, accent);
        DeleteObject(accent as _);

        let pad = (16.0 * scale).round() as i32;
        let icon_size = (32.0 * scale).round() as i32;
        let hicon = TRAY_ICON.load(Ordering::SeqCst) as HICON;
        if !hicon.is_null() {
            DrawIconEx(
                hdc,
                pad,
                (h - icon_size) / 2,
                hicon,
                icon_size,
                icon_size,
                0,
                null_mut(),
                DI_NORMAL,
            );
        }

        let content = TOAST_CURRENT.with(|c| c.borrow().clone());
        if let Some(content) = content {
            let text_left = pad + icon_size + (12.0 * scale).round() as i32;
            let text_right = w - pad;
            let face = wide("Segoe UI");
            SetBkMode(hdc, TRANSPARENT as i32);

            let title_font = CreateFontW(
                -(15.5 * scale).round() as i32,
                0,
                0,
                0,
                600,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (DEFAULT_PITCH | FF_DONTCARE) as u32,
                face.as_ptr(),
            );
            let old_font = SelectObject(hdc, title_font as _);
            SetTextColor(hdc, rgb(245, 245, 247));
            let title_w = wide(&content.title);
            let mut title_rect = RECT {
                left: text_left,
                top: (13.0 * scale).round() as i32,
                right: text_right,
                bottom: (37.0 * scale).round() as i32,
            };
            DrawTextW(
                hdc,
                title_w.as_ptr(),
                (title_w.len() - 1) as i32,
                &mut title_rect,
                DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
            SelectObject(hdc, old_font);
            DeleteObject(title_font as _);

            let body_font = CreateFontW(
                -(13.0 * scale).round() as i32,
                0,
                0,
                0,
                FW_NORMAL as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (DEFAULT_PITCH | FF_DONTCARE) as u32,
                face.as_ptr(),
            );
            let old_font = SelectObject(hdc, body_font as _);
            SetTextColor(hdc, rgb(198, 190, 199));
            let body_w = wide(&content.body);
            let mut body_rect = RECT {
                left: text_left,
                top: (38.0 * scale).round() as i32,
                right: text_right,
                bottom: h - (10.0 * scale).round() as i32,
            };
            DrawTextW(
                hdc,
                body_w.as_ptr(),
                (body_w.len() - 1) as i32,
                &mut body_rect,
                DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
            SelectObject(hdc, old_font);
            DeleteObject(body_font as _);
        }
        EndPaint(hwnd, &ps);
    }

    fn enqueue_toast(content: ToastContent) {
        if TOAST_HWND.get() == 0 {
            show_toast(content);
        } else {
            TOAST_QUEUE.with(|q| q.borrow_mut().push_back(content));
        }
    }

    fn show_toast(content: ToastContent) {
        unsafe {
            let hinstance = GetModuleHandleW(null());
            let class = wide(TOAST_CLASS);
            let title_w = wide(&content.title);
            let mut work: RECT = std::mem::zeroed();
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                &mut work as *mut RECT as *mut c_void,
                0,
            );
            if work.right <= work.left || work.bottom <= work.top {
                work = RECT {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1080,
                };
            }
            let main = MAIN_HWND.load(Ordering::SeqCst) as HWND;
            let scale = if main.is_null() { 1.0 } else { dpi_scale(main) };
            let w = (380.0 * scale).round() as i32;
            let h = (88.0 * scale).round() as i32;
            let margin = (16.0 * scale).round() as i32;
            let x = work.right - w - margin;
            let y = work.bottom - h - margin;
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class.as_ptr(),
                title_w.as_ptr(),
                WS_POPUP,
                x,
                y,
                w,
                h,
                null_mut(),
                null_mut(),
                hinstance,
                null(),
            );
            if hwnd.is_null() {
                return;
            }
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                x,
                y,
                w,
                h,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            SetTimer(hwnd, TOAST_TIMER_ID, 7000, None);
            TOAST_HWND.set(hwnd as isize);
            TOAST_CURRENT.replace(Some(content));
            InvalidateRect(hwnd, null(), 0);
        }
    }

    unsafe fn wake_main() {
        let main = MAIN_HWND.load(Ordering::SeqCst) as HWND;
        if !main.is_null() {
            PostMessageW(main, WM_PAINT, 0, 0);
        }
    }

    unsafe fn show_main() {
        SHOW_REQUEST.store(true, Ordering::SeqCst);
        let main = MAIN_HWND.load(Ordering::SeqCst) as HWND;
        if main.is_null() {
            return;
        }
        if IsIconic(main) != 0 {
            ShowWindow(main, SW_RESTORE);
        } else {
            ShowWindow(main, SW_SHOW);
        }
        SetForegroundWindow(main);
        PostMessageW(main, WM_PAINT, 0, 0);
    }

    unsafe fn show_menu(hwnd: HWND) {
        let menu: HMENU = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let open = wide("Открыть TheButcherLauncher");
        let exit = wide("Выход");
        AppendMenuW(menu, MF_STRING, MENU_OPEN, open.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, MENU_EXIT, exit.as_ptr());
        let mut pt: windows_sys::Win32::Foundation::POINT = std::mem::zeroed();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
    }

    pub fn notify(title: &str, body: &str) {
        let hwnd = TRAY_HWND.load(Ordering::SeqCst) as HWND;
        if hwnd.is_null() {
            return;
        }
        let content = Box::new(ToastContent {
            title: title.to_owned(),
            body: body.to_owned(),
        });
        let ptr = Box::into_raw(content);
        let posted = unsafe { PostMessageW(hwnd, WM_TRAY_NOTIFY, 0, ptr as isize) };
        if posted == 0 {
            unsafe {
                drop(Box::from_raw(ptr));
            }
        }
    }
}
