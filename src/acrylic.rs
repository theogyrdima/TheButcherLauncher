//! Windows acrylic material behind the translucent launcher background and a
//! rounded window region so nothing (including the acrylic backdrop) leaks
//! outside the rounded corners.
//!
//! The acrylic blur uses `SetWindowCompositionAttribute`
//! (`ACCENT_ENABLE_ACRYLICBLURBEHIND`), which respects the window region on both
//! Windows 10 and Windows 11 — the DWM system backdrop would still paint its
//! gray material in the transparent corners outside the rounded region.

#[cfg(target_os = "windows")]
pub fn apply(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = cc.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = win32.hwnd.get() as *mut core::ffi::c_void;
    unsafe {
        win::apply(hwnd);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply(_cc: &eframe::CreationContext<'_>) {}

#[cfg(target_os = "windows")]
mod win {
    use core::ffi::c_void;

    #[repr(C)]
    struct AccentPolicy {
        accent_state: u32,
        accent_flags: u32,
        gradient_color: u32,
        animation_id: u32,
    }

    #[repr(C)]
    struct WindowCompositionAttribData {
        attrib: u32,
        pv_data: *mut c_void,
        cb_data: usize,
    }

    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            attribute: u32,
            value: *const c_void,
            size: u32,
        ) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateRoundRectRgn(
            x1: i32,
            y1: i32,
            x2: i32,
            y2: i32,
            w: i32,
            h: i32,
        ) -> *mut c_void;
        fn DeleteObject(obj: *mut c_void) -> i32;
    }

    extern "system" {
        fn LoadLibraryA(name: *const u8) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *const c_void;
        fn GetWindowRect(hwnd: *mut c_void, rect: *mut Rect) -> i32;
        fn GetDpiForWindow(hwnd: *mut c_void) -> u32;
        fn SetWindowRgn(hwnd: *mut c_void, rgn: *mut c_void, redraw: i32) -> i32;
    }

    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_DONOTROUND: u32 = 1;
    const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;
    /// Must match the corner radius baked into the background artwork.
    const CORNER_RADIUS: f32 = 22.0;

    pub unsafe fn apply(hwnd: *mut c_void) {
        // Dark material variant.
        let dark: u32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const u32 as *const c_void,
            core::mem::size_of::<u32>() as u32,
        );

        // The window is clipped by our own rounded region below, so ask DWM not
        // to add its own rounding.
        let no_round: u32 = DWMWCP_DONOTROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &no_round as *const u32 as *const c_void,
            core::mem::size_of::<u32>() as u32,
        );

        // Acrylic backdrop blur (works on Windows 10 1803+ and Windows 11 and is
        // clipped by the rounded window region below).
        let user32 = LoadLibraryA(b"user32.dll\0".as_ptr());
        if !user32.is_null() {
            let proc = GetProcAddress(user32, b"SetWindowCompositionAttribute\0".as_ptr());
            if !proc.is_null() {
                let set_wca: unsafe extern "system" fn(
                    *mut c_void,
                    *mut WindowCompositionAttribData,
                ) -> i32 = core::mem::transmute(proc);
                let mut policy = AccentPolicy {
                    accent_state: ACCENT_ENABLE_ACRYLICBLURBEHIND,
                    accent_flags: 0,
                    // AABBGGRR — a very light cool-slate tint; the dark theme tint
                    // itself is painted by the app on top of the blurred backdrop.
                    gradient_color: 0x1A_1D_14_0D,
                    animation_id: 0,
                };
                let mut data = WindowCompositionAttribData {
                    attrib: 0x13, // WCA_ACCENT_POLICY
                    pv_data: &mut policy as *mut AccentPolicy as *mut c_void,
                    cb_data: core::mem::size_of::<AccentPolicy>(),
                };
                let _ = set_wca(hwnd, &mut data);
            }
        }

        round_corners(hwnd);
    }

    /// Clips the whole window (client pixels and acrylic backdrop alike) to a
    /// rounded rectangle matching the artwork, removing the gray corner leaks.
    unsafe fn round_corners(hwnd: *mut c_void) {
        let mut rect = Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return;
        }
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        if w <= 0 || h <= 0 {
            return;
        }
        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
        let diameter = (CORNER_RADIUS * scale * 2.0).round().max(2.0) as i32;
        let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, diameter, diameter);
        if rgn.is_null() {
            return;
        }
        if SetWindowRgn(hwnd, rgn, 1) == 0 {
            // The system only owns the region when SetWindowRgn succeeds.
            DeleteObject(rgn);
        }
    }
}
