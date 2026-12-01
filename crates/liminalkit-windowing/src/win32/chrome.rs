use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io;
use std::mem::size_of;
use std::ptr::null_mut;

use liminalkit_shell::{CursorShape, Scale};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::{
    LibraryLoader::GetModuleHandleW,
    Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD},
};
use windows_sys::Win32::UI::{
    HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
    WindowsAndMessaging::*,
};

use crate::cursors::{cursor_size, hand_cursor, CursorImage};
use crate::WindowIcon;

pub(super) unsafe fn system_dark_mode() -> Option<bool> {
    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
        .encode_utf16()
        .collect();
    let value: Vec<u16> = "AppsUseLightTheme\0".encode_utf16().collect();
    let mut data: u32 = 1;
    let mut size = size_of::<u32>() as u32;
    let status = RegGetValueW(
        HKEY_CURRENT_USER,
        subkey.as_ptr(),
        value.as_ptr(),
        RRF_RT_REG_DWORD,
        null_mut(),
        (&mut data as *mut u32).cast(),
        &mut size,
    );
    (status == ERROR_SUCCESS).then_some(data == 0)
}

#[derive(Default)]
pub(super) struct Fullscreen(Cell<Option<Restore>>);

#[derive(Clone, Copy)]
struct Restore {
    placement: WINDOWPLACEMENT,
    style: u32,
}

impl Fullscreen {
    pub(super) fn active(&self) -> bool {
        self.0.get().is_some()
    }

    pub(super) unsafe fn set(&self, hwnd: HWND, fullscreen: bool) -> io::Result<()> {
        match (fullscreen, self.0.get()) {
            (true, None) => {
                let restore = Restore::capture(hwnd)?;
                let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                self.0.set(Some(restore));
                if let Err(error) = enter(hwnd, restore.style, monitor) {
                    self.0.set(None);
                    let _ = restore.apply(hwnd);
                    return Err(error);
                }
            }
            (false, Some(restore)) => {
                self.0.set(None);
                if let Err(error) = restore.apply(hwnd) {
                    self.0.set(Some(restore));
                    let _ = enter(
                        hwnd,
                        restore.style,
                        MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
                    );
                    return Err(error);
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) unsafe fn refit(&self, hwnd: HWND) -> io::Result<()> {
        if self.active() && IsIconic(hwnd) == 0 {
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            fit(hwnd, monitor, 0)?;
        }
        Ok(())
    }
}

impl Restore {
    unsafe fn capture(hwnd: HWND) -> io::Result<Self> {
        let mut placement = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..WINDOWPLACEMENT::default()
        };
        if GetWindowPlacement(hwnd, &mut placement) == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            placement,
            style: GetWindowLongW(hwnd, GWL_STYLE) as u32,
        })
    }

    unsafe fn apply(&self, hwnd: HWND) -> io::Result<()> {
        // Clear WS_MAXIMIZE/WS_MINIMIZE before SetWindowPlacement so Windows
        // transitions cleanly back into a maximized or restored state.
        set_style(hwnd, self.style & !(WS_MAXIMIZE | WS_MINIMIZE))?;
        if SetWindowPlacement(hwnd, &self.placement) == 0
            || SetWindowPos(
                hwnd,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

unsafe fn set_style(hwnd: HWND, style: u32) -> io::Result<()> {
    SetLastError(0);
    if SetWindowLongW(hwnd, GWL_STYLE, style as i32) == 0 && GetLastError() != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

unsafe fn enter(hwnd: HWND, style: u32, monitor: HMONITOR) -> io::Result<()> {
    if IsZoomed(hwnd) != 0 || IsIconic(hwnd) != 0 {
        ShowWindow(hwnd, SW_SHOWNORMAL);
    }
    set_style(
        hwnd,
        style & !(WS_OVERLAPPEDWINDOW | WS_MAXIMIZE | WS_MINIMIZE),
    )?;
    fit(hwnd, monitor, SWP_FRAMECHANGED)
}

unsafe fn fit(hwnd: HWND, monitor: HMONITOR, flags: u32) -> io::Result<()> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    if GetMonitorInfoW(monitor, &mut info) == 0 {
        return Err(io::Error::last_os_error());
    }
    let RECT {
        left,
        top,
        right,
        bottom,
    } = info.rcMonitor;
    if flags == 0 {
        let mut current = RECT::default();
        if GetWindowRect(hwnd, &mut current) != 0
            && (current.left, current.top, current.right, current.bottom)
                == (left, top, right, bottom)
        {
            return Ok(());
        }
    }
    if SetWindowPos(
        hwnd,
        null_mut(),
        left,
        top,
        right - left,
        bottom - top,
        flags | SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER,
    ) == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct ClientCursor {
    active: Cell<(CursorShape, u16)>,
    hands: RefCell<HashMap<(bool, u16), Option<OwnedCursor>>>,
}

impl ClientCursor {
    pub(super) unsafe fn set(
        &self,
        hwnd: HWND,
        shape: CursorShape,
        scale: Scale,
        mouse_capture: bool,
    ) {
        let size = if shape.is_drawn() {
            cursor_size(scale.0)
        } else {
            0
        };
        if self.active.replace((shape, size)) == (shape, size) {
            return;
        }
        let mut point = POINT::default();
        if mouse_capture
            || (GetCursorPos(&mut point) != 0
                && WindowFromPoint(point) == hwnd
                && SendMessageW(hwnd, WM_NCHITTEST, 0, packed_point(point)) == HTCLIENT as LRESULT)
        {
            self.apply();
        }
    }

    pub(super) unsafe fn apply(&self) {
        let (shape, size) = self.active.get();
        if shape.is_drawn() {
            let closed = shape == CursorShape::Grabbing;
            let mut owned = self.hands.borrow_mut();
            let hand = owned
                .entry((closed, size))
                .or_insert_with(|| make_cursor(&hand_cursor(closed, size)));
            if let Some(hand) = hand {
                SetCursor(hand.0);
                return;
            }
        }
        let resource = match shape {
            CursorShape::Default => IDC_ARROW,
            CursorShape::Text => IDC_IBEAM,
            CursorShape::Pointer => IDC_HAND,
            CursorShape::ResizeHorizontal => IDC_SIZEWE,
            CursorShape::ResizeVertical => IDC_SIZENS,
            CursorShape::ResizeDiagonalTlBr => IDC_SIZENWSE,
            CursorShape::ResizeDiagonalTrBl => IDC_SIZENESW,
            CursorShape::Grab | CursorShape::Grabbing => IDC_SIZEALL,
        };
        SetCursor(LoadCursorW(null_mut(), resource));
    }
}

pub(super) fn packed_point(point: POINT) -> LPARAM {
    (u32::from(point.x as u16) | (u32::from(point.y as u16) << 16)) as LPARAM
}

struct OwnedCursor(HCURSOR);

impl Drop for OwnedCursor {
    fn drop(&mut self) {
        // SAFETY: this cursor came from CreateIconIndirect, and the host
        // drops it on the same UI thread that installed it.
        unsafe {
            if GetCursor() == self.0 {
                SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
            }
            DestroyCursor(self.0);
        }
    }
}

struct Bitmap(HBITMAP);

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: this is a bitmap returned by a GDI creation function.
        unsafe { DeleteObject(self.0) };
    }
}

unsafe fn make_cursor(image: &CursorImage) -> Option<OwnedCursor> {
    let cursor = make_image(
        &image.rgba,
        i32::from(image.width),
        i32::from(image.height),
        Some((u32::from(image.hotspot_x), u32::from(image.hotspot_y))),
    )?;
    Some(OwnedCursor(cursor))
}

pub(super) struct Icons {
    source: Option<WindowIcon>,
    dpi: u32,
    images: [Option<Icon>; 2],
}

impl Icons {
    pub(super) fn new(source: Option<WindowIcon>) -> Self {
        Self {
            source,
            dpi: 0,
            images: [None, None],
        }
    }

    pub(super) unsafe fn update(&mut self, hwnd: HWND) {
        let dpi = GetDpiForWindow(hwnd).max(1);
        if dpi == self.dpi {
            return;
        }
        let images = match &self.source {
            Some(WindowIcon::Rgba {
                rgba,
                width,
                height,
            }) if self.dpi == 0 => {
                let make = || {
                    Some(Icon(make_image(
                        rgba,
                        i32::try_from(*width).ok()?,
                        i32::try_from(*height).ok()?,
                        None,
                    )?))
                };
                [make(), make()]
            }
            Some(WindowIcon::WindowsResource(ordinal)) => {
                let load = |cx, cy| {
                    let handle = LoadImageW(
                        GetModuleHandleW(std::ptr::null()),
                        usize::from(*ordinal) as _,
                        IMAGE_ICON,
                        GetSystemMetricsForDpi(cx, dpi),
                        GetSystemMetricsForDpi(cy, dpi),
                        0,
                    );
                    (!handle.is_null()).then(|| Icon(handle))
                };
                [load(SM_CXSMICON, SM_CYSMICON), load(SM_CXICON, SM_CYICON)]
            }
            _ => return,
        };
        self.dpi = dpi;
        for (index, (kind, image)) in [ICON_SMALL, ICON_BIG].into_iter().zip(images).enumerate() {
            if let Some(image) = image {
                SendMessageW(hwnd, WM_SETICON, kind as WPARAM, image.0 as LPARAM);
                self.images[index] = Some(image);
            }
        }
    }

    pub(super) unsafe fn detach(&mut self, hwnd: HWND) {
        for (kind, icon) in [ICON_SMALL, ICON_BIG].into_iter().zip(&mut self.images) {
            if icon.is_some() {
                SendMessageW(hwnd, WM_SETICON, kind as WPARAM, 0);
                icon.take();
            }
        }
    }
}

struct Icon(HICON);

impl Drop for Icon {
    fn drop(&mut self) {
        // SAFETY: these icons are created for this window and are unshared.
        unsafe { DestroyIcon(self.0) };
    }
}

unsafe fn make_image(
    rgba: &[u8],
    width: i32,
    height: i32,
    hotspot: Option<(u32, u32)>,
) -> Option<HICON> {
    if width <= 0
        || height <= 0
        || (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?
            != rgba.len()
    {
        return None;
    }
    let header = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // RGBA rows run top to bottom.
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..BITMAPINFOHEADER::default()
        },
        ..BITMAPINFO::default()
    };
    let mut bits = null_mut();
    let color = CreateDIBSection(
        null_mut(),
        &header,
        DIB_RGB_COLORS,
        &mut bits,
        null_mut(),
        0,
    );
    if color.is_null() {
        return None;
    }
    let color = Bitmap(color);
    if bits.is_null() {
        return None;
    }
    let bgra = std::slice::from_raw_parts_mut(bits.cast::<u8>(), rgba.len());
    for (pixel, rgba) in bgra.chunks_exact_mut(4).zip(rgba.chunks_exact(4)) {
        pixel.copy_from_slice(&[rgba[2], rgba[1], rgba[0], rgba[3]]);
    }
    // CreateBitmap expects each monochrome row to be aligned to 16 bits.
    let mask_stride = (width as usize).div_ceil(16) * 2;
    let mask_bits = vec![0xffu8; mask_stride * height as usize];
    let mask = CreateBitmap(width, height, 1, 1, mask_bits.as_ptr().cast());
    if mask.is_null() {
        return None;
    }
    let mask = Bitmap(mask);
    let (x, y) = hotspot.unwrap_or_default();
    let info = ICONINFO {
        fIcon: i32::from(hotspot.is_none()),
        xHotspot: x,
        yHotspot: y,
        hbmMask: mask.0,
        hbmColor: color.0,
    };
    let image = CreateIconIndirect(&info);
    (!image.is_null()).then_some(image)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use liminalkit_raster::WindowBuffer;
    use raw_window_handle::RawWindowHandle;

    use super::*;
    use crate::{win32, PixelApp, Waker, WindowConfig, WindowHandles};

    struct FullscreenApp {
        hwnd: HWND,
        initial: RECT,
        drawn: Rc<Cell<u32>>,
        waker: Option<Waker>,
    }

    impl PixelApp for FullscreenApp {
        fn attach(&mut self, waker: Waker) {
            self.waker = Some(waker);
        }

        fn on_window_attached(&mut self, window: &dyn WindowHandles) {
            let RawWindowHandle::Win32(handle) = window.window_handle().unwrap().as_raw() else {
                panic!("expected HWND");
            };
            self.hwnd = handle.hwnd.get() as HWND;
            assert_ne!(unsafe { GetWindowRect(self.hwnd, &mut self.initial) }, 0);
        }

        fn poll_fullscreen(&mut self) -> Option<bool> {
            match self.drawn.get() {
                0 => Some(true),
                1 => Some(false),
                _ => None,
            }
        }

        fn render(&mut self, _: &mut WindowBuffer, _: Scale) {
            // SAFETY: assertions query the still-live test window on its UI thread.
            unsafe {
                let mut actual = RECT::default();
                assert_ne!(GetWindowRect(self.hwnd, &mut actual), 0);
                assert_ne!(
                    SendMessageW(self.hwnd, WM_GETICON, ICON_SMALL as WPARAM, 0),
                    0
                );
                assert_ne!(
                    SendMessageW(self.hwnd, WM_GETICON, ICON_BIG as WPARAM, 0),
                    0
                );
                if self.drawn.get() == 0 {
                    let monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
                    let mut info = MONITORINFO {
                        cbSize: size_of::<MONITORINFO>() as u32,
                        ..MONITORINFO::default()
                    };
                    assert_ne!(GetMonitorInfoW(monitor, &mut info), 0);
                    assert_eq!(edges(actual), edges(info.rcMonitor));
                    assert_eq!(GetWindowLongW(self.hwnd, GWL_STYLE) as u32 & WS_CAPTION, 0);
                    let edge = POINT {
                        x: actual.left + 1,
                        y: actual.top + 1,
                    };
                    // The resize strip is disabled in fullscreen.
                    assert_eq!(
                        SendMessageW(self.hwnd, WM_NCHITTEST, 0, packed_point(edge)),
                        HTCLIENT as LRESULT
                    );
                } else {
                    assert_eq!(edges(actual), edges(self.initial));
                    assert_eq!(
                        GetWindowLongW(self.hwnd, GWL_STYLE) as u32 & WS_CAPTION,
                        WS_CAPTION
                    );
                    assert_eq!(
                        SendMessageW(
                            self.hwnd,
                            WM_SETCURSOR,
                            self.hwnd as WPARAM,
                            HTCLIENT as LPARAM
                        ),
                        1
                    );
                    assert_eq!(GetCursor(), LoadCursorW(null_mut(), IDC_IBEAM));
                }
            }
            self.drawn.set(self.drawn.get() + 1);
            self.waker.as_ref().unwrap().wake();
        }

        fn cursor_shape(&self) -> CursorShape {
            CursorShape::Text
        }

        fn should_exit(&self) -> bool {
            self.drawn.get() == 2
        }

        fn on_host_error(&mut self, error: &str) {
            panic!("fullscreen smoke test: {error}");
        }
    }

    fn edges(rect: RECT) -> (i32, i32, i32, i32) {
        (rect.left, rect.top, rect.right, rect.bottom)
    }

    #[test]
    #[ignore = "changes a real test window to monitor-sized fullscreen and sets a cursor"]
    fn fullscreen_restores_the_window_and_client_cursor() {
        let drawn = Rc::new(Cell::new(0));
        let app = FullscreenApp {
            hwnd: null_mut(),
            initial: RECT::default(),
            drawn: drawn.clone(),
            waker: None,
        };
        win32::run_app(
            app,
            WindowConfig::new("Win32 fullscreen smoke test", 320.0, 200.0)
                .corner_resize()
                .icon(WindowIcon::Rgba {
                    rgba: [0x20, 0x40, 0x80, 0xff].repeat(16 * 16),
                    width: 16,
                    height: 16,
                }),
        )
        .unwrap();
        assert_eq!(drawn.get(), 2);
    }

    #[test]
    #[ignore = "enters fullscreen from a maximized Win32 window and restores maximized state"]
    fn fullscreen_restores_a_maximized_window() {
        struct MaxApp {
            hwnd: HWND,
            max_rect: RECT,
            step: Rc<Cell<u32>>,
            waker: Option<Waker>,
        }
        impl PixelApp for MaxApp {
            fn attach(&mut self, waker: Waker) {
                self.waker = Some(waker);
            }
            fn on_window_attached(&mut self, window: &dyn WindowHandles) {
                let RawWindowHandle::Win32(handle) = window.window_handle().unwrap().as_raw()
                else {
                    panic!("expected HWND");
                };
                self.hwnd = handle.hwnd.get() as HWND;
            }
            fn poll_fullscreen(&mut self) -> Option<bool> {
                match self.step.get() {
                    1 => Some(true),
                    2 => Some(false),
                    _ => None,
                }
            }
            fn render(&mut self, _: &mut WindowBuffer, _: Scale) {
                unsafe {
                    match self.step.get() {
                        0 => {
                            ShowWindow(self.hwnd, SW_SHOWMAXIMIZED);
                            assert_ne!(IsZoomed(self.hwnd), 0);
                            assert_ne!(GetWindowRect(self.hwnd, &mut self.max_rect), 0);
                        }
                        1 => {
                            let mut actual = RECT::default();
                            assert_ne!(GetWindowRect(self.hwnd, &mut actual), 0);
                            let monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
                            let mut info = MONITORINFO {
                                cbSize: size_of::<MONITORINFO>() as u32,
                                ..MONITORINFO::default()
                            };
                            assert_ne!(GetMonitorInfoW(monitor, &mut info), 0);
                            assert_eq!(edges(actual), edges(info.rcMonitor));
                            assert_eq!(IsZoomed(self.hwnd), 0);
                        }
                        2 => {
                            let mut actual = RECT::default();
                            assert_ne!(GetWindowRect(self.hwnd, &mut actual), 0);
                            assert_ne!(IsZoomed(self.hwnd), 0, "expected maximized state restored");
                            assert_eq!(edges(actual), edges(self.max_rect));
                            assert_eq!(
                                GetWindowLongW(self.hwnd, GWL_STYLE) as u32 & WS_CAPTION,
                                WS_CAPTION
                            );
                        }
                        _ => {}
                    }
                }
                self.step.set(self.step.get() + 1);
                if let Some(waker) = &self.waker {
                    waker.wake();
                }
            }
            fn should_exit(&self) -> bool {
                self.step.get() >= 3
            }
            fn on_host_error(&mut self, error: &str) {
                panic!("maximized fullscreen test: {error}");
            }
        }
        let step = Rc::new(Cell::new(0));
        win32::run_app(
            MaxApp {
                hwnd: null_mut(),
                max_rect: RECT::default(),
                step: step.clone(),
                waker: None,
            },
            WindowConfig::new("Win32 maximized fullscreen test", 320.0, 200.0).corner_resize(),
        )
        .unwrap();
        assert_eq!(step.get(), 3);
    }

    #[test]
    fn drawn_hand_becomes_a_native_cursor() {
        let hand = hand_cursor(true, 40);
        // SAFETY: the image describes allocated straight-alpha RGBA rows.
        let cursor = unsafe { make_cursor(&hand) }.expect("create the Win32 hand");
        let mut info = ICONINFO::default();
        unsafe {
            assert_ne!(GetIconInfo(cursor.0, &mut info), 0);
            let _color = Bitmap(info.hbmColor);
            let _mask = Bitmap(info.hbmMask);
            assert_eq!(
                (info.fIcon, info.xHotspot, info.yHotspot),
                (0, u32::from(hand.hotspot_x), u32::from(hand.hotspot_y))
            );
        }
    }
}
