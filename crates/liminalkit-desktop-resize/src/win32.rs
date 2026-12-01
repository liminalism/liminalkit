use std::cell::Cell;
use std::io;
use std::mem::{size_of, zeroed};
use std::ptr::null_mut;
use std::time::{Duration, Instant};

use liminalkit_raster::Rect;
use liminalkit_shell::resize::{ResizeCorner, RESIZE_MARGIN};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Security::*;
use windows_sys::Win32::System::{LibraryLoader::GetModuleHandleW, Threading::*};
use windows_sys::Win32::UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

const TIMER: usize = 1;
const ARM_TIMEOUT: Duration = Duration::from_secs(8);
const RESPONSE_TIMEOUT: Duration = Duration::from_millis(250);

struct OverlayState {
    locked_corner: Cell<Option<ResizeCorner>>,
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut key = b'R';
    let mut interior = false;
    let mut hold = false;
    for argument in std::env::args().skip(1) {
        if argument == "--help" {
            println!("Usage: liminalkit-desktop-resize [--key=A-Z] [--interior] [--hold]");
            return Ok(());
        }
        if argument == "--interior" {
            interior = true;
        } else if argument == "--hold" {
            hold = true;
        } else if let Some(letter) = argument.strip_prefix("--key=") {
            match letter.as_bytes() {
                [letter] if letter.is_ascii_alphabetic() => key = letter.to_ascii_uppercase(),
                _ => return Err("--key requires one letter".into()),
            }
        } else {
            return Err(format!("Unknown option: {argument}").into());
        }
    }
    // SAFETY: the UI thread owns the overlay and its message queue. The only
    // callback handles messages synchronously without borrowing utility state.
    unsafe { event_loop(key, interior, hold) }
}

unsafe fn event_loop(
    key: u8,
    interior: bool,
    hold: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) == 0 {
        return Err(io::Error::last_os_error().into());
    }
    let class_name: Vec<u16> = "LiminalKitResizeOverlay\0".encode_utf16().collect();
    let instance = GetModuleHandleW(std::ptr::null());
    let class = WNDCLASSW {
        lpfnWndProc: Some(overlay_proc),
        hInstance: instance,
        lpszClassName: class_name.as_ptr(),
        hbrBackground: GetSysColorBrush(COLOR_HIGHLIGHT),
        ..zeroed()
    };
    if RegisterClassW(&class) == 0 {
        return Err(io::Error::last_os_error().into());
    }
    let overlay_state = Box::new(OverlayState {
        locked_corner: Cell::new(None),
    });
    let overlay = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
        class_name.as_ptr(),
        std::ptr::null(),
        WS_POPUP,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        instance,
        std::ptr::from_ref::<OverlayState>(&overlay_state).cast(),
    );
    if overlay.is_null()
        || SetLayeredWindowAttributes(overlay, 0, if interior { 45 } else { 210 }, LWA_ALPHA) == 0
    {
        return Err(io::Error::last_os_error().into());
    }
    struct OverlayGuard(HWND);
    impl Drop for OverlayGuard {
        fn drop(&mut self) {
            // SAFETY: clear GWLP_USERDATA before OverlayState drops on UI thread.
            unsafe {
                SetWindowLongPtrW(self.0, GWLP_USERDATA, 0);
                DestroyWindow(self.0);
            }
        }
    }
    let _overlay_guard = OverlayGuard(overlay);
    if RegisterHotKey(
        null_mut(),
        1,
        MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
        u32::from(key),
    ) == 0
    {
        return Err(format!(
            "Could not register Alt+Shift+{}. Choose another letter with --key. {}",
            char::from(key),
            io::Error::last_os_error()
        )
        .into());
    }
    println!(
        "Alt+Shift+{} arms or disarms the foreground window. Escape cancels. Ctrl+C exits.",
        char::from(key)
    );
    if hold {
        println!(
            "Hold Ctrl+Shift to size the window under the pointer. Release either key to dismiss."
        );
        if SetTimer(overlay, TIMER, 15, None) == 0 {
            return Err(io::Error::last_os_error().into());
        }
    }
    let mut suppress_hold = false;
    let mut session: Option<Session> = None;
    let mut message = MSG::default();
    loop {
        match GetMessageW(&mut message, null_mut(), 0, 0) {
            -1 => return Err(io::Error::last_os_error().into()),
            0 => return Ok(()),
            _ => {}
        }
        match message.message {
            WM_HOTKEY if message.wParam == 1 => {
                if session.take().is_some() {
                    disarm(overlay, hold);
                    suppress_hold = true;
                } else if let Some(armed) = Session::arm(overlay, interior, Activation::Hotkey) {
                    if SetTimer(overlay, TIMER, 15, None) == 0 {
                        return Err(io::Error::last_os_error().into());
                    }
                    session = Some(armed);
                } else {
                    eprintln!("The foreground window is unavailable for resizing.");
                }
            }
            WM_LBUTTONDOWN if message.hwnd == overlay => {
                if let Some(armed) = &mut session {
                    let can_press = armed.activation == Activation::Hotkey || hold_keys();
                    if !can_press || !armed.press(overlay, message.pt) {
                        disarm(overlay, hold);
                        session = None;
                    }
                }
            }
            WM_LBUTTONUP if message.hwnd == overlay => {
                if let Some(drag) = session.as_mut().and_then(|armed| armed.drag.as_mut()) {
                    drag.release_point.get_or_insert(message.pt);
                    hide_overlay(overlay);
                }
            }
            WM_TIMER if message.hwnd == overlay && message.wParam == TIMER => {
                let held = hold && hold_keys();
                if !held {
                    suppress_hold = false;
                } else if key_down(VK_ESCAPE) {
                    suppress_hold = true;
                }
                if session.as_mut().is_some_and(|armed| {
                    (armed.activation == Activation::Held && armed.drag.is_none() && !held)
                        || !armed.tick(overlay)
                }) {
                    disarm(overlay, hold);
                    session = None;
                }
                if held && !suppress_hold && session.is_none() && !key_down(VK_LBUTTON) {
                    session = Session::arm(overlay, interior, Activation::Held);
                }
            }
            _ => {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

unsafe extern "system" fn overlay_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCCREATE {
        let creation = &*(lparam as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize);
    }
    match message {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_SETCURSOR => {
            let locked = (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const OverlayState)
                .as_ref()
                .and_then(|state| state.locked_corner.get());
            if let Some(corner) = locked.or_else(|| {
                let (rect, point) = (window_rect(hwnd)?, pointer()?);
                Some(ResizeCorner::at(rect, point.x, point.y))
            }) {
                let cursor = match corner {
                    ResizeCorner::NorthWest | ResizeCorner::SouthEast => IDC_SIZENWSE,
                    ResizeCorner::NorthEast | ResizeCorner::SouthWest => IDC_SIZENESW,
                };
                SetCursor(LoadCursorW(null_mut(), cursor));
                return 1;
            }
            DefWindowProcW(hwnd, message, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

unsafe fn set_locked_corner(overlay: HWND, corner: Option<ResizeCorner>) {
    if let Some(state) = (GetWindowLongPtrW(overlay, GWLP_USERDATA) as *const OverlayState).as_ref()
    {
        state.locked_corner.set(corner);
    }
}

struct Process(HANDLE);

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: this wrapper owns a handle returned by OpenProcess.
        unsafe { CloseHandle(self.0) };
    }
}

struct Session {
    target: HWND,
    process: Process,
    pid: u32,
    thread: u32,
    visible: Rect,
    original: Rect,
    margin: i32,
    foreground: HWND,
    activation: Activation,
    region: Region,
    expires: Instant,
    drag: Option<Drag>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Activation {
    Hotkey,
    Held,
}

#[derive(Clone, Copy)]
enum Region {
    Exterior,
    InnerBand,
    Client,
}

impl Region {
    fn corner(self, rect: Rect, point: POINT, margin: i32) -> Option<ResizeCorner> {
        match self {
            Self::Exterior => ResizeCorner::exterior(rect, point.x, point.y, margin),
            Self::InnerBand => ResizeCorner::interior(rect, point.x, point.y, margin),
            Self::Client => rect
                .contains(point.x, point.y)
                .then(|| ResizeCorner::at(rect, point.x, point.y)),
        }
    }

    fn overlay(self, rect: Rect, margin: i32) -> (Rect, Option<i32>) {
        match self {
            Self::Exterior => (
                Rect::new(
                    rect.x - margin,
                    rect.y - margin,
                    rect.w + 2 * margin,
                    rect.h + 2 * margin,
                ),
                Some(margin),
            ),
            Self::InnerBand => (rect, Some(margin)),
            Self::Client => (rect, None),
        }
    }
}

struct Drag {
    corner: ResizeCorner,
    start: POINT,
    pending: Option<Pending>,
    last_delta: (i32, i32),
    mismatches: u8,
    release_point: Option<POINT>,
}

struct Pending {
    previous: Rect,
    requested: Rect,
    started: Instant,
}

impl Session {
    unsafe fn arm(overlay: HWND, interior: bool, activation: Activation) -> Option<Self> {
        let foreground = GetForegroundWindow();
        if foreground.is_null() {
            return None;
        }
        let held_at = match activation {
            Activation::Hotkey => None,
            Activation::Held => Some(pointer()?),
        };
        let target = held_at.map_or(foreground, |point| root_at(point));
        if !eligible(target) {
            return None;
        }
        let mut pid = 0;
        let thread = GetWindowThreadProcessId(target, &mut pid);
        if thread == 0 || pid == GetCurrentProcessId() {
            return None;
        }
        let process = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        );
        if process.is_null() {
            return None;
        }
        let process = Process(process);
        if !standard_process(&process) {
            return None;
        }
        let original = window_rect(target)?;
        let frame = visible_rect(target)?;
        let monitor = MonitorFromWindow(target, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..zeroed()
        };
        if GetMonitorInfoW(monitor, &mut info) == 0 || frame == from_native(info.rcMonitor) {
            return None;
        }
        // A DPI-unaware target reports 96. The overlay uses the monitor's DPI.
        if SetWindowPos(
            overlay,
            null_mut(),
            frame.x,
            frame.y,
            frame.w,
            frame.h,
            SWP_NOACTIVATE | SWP_NOZORDER,
        ) == 0
        {
            return None;
        }
        let dpi = GetDpiForWindow(overlay);
        let margin = ((RESIZE_MARGIN * dpi.max(96) as i32 + 48) / 96).max(1);
        let visible = if interior {
            client_rect(target)?
        } else {
            frame
        };
        let region = match (interior, activation) {
            (true, _) => Region::Client,
            (false, Activation::Hotkey) => Region::Exterior,
            (false, Activation::Held) => Region::InnerBand,
        };
        if held_at.is_some_and(|point| region.corner(visible, point, margin).is_none()) {
            return None;
        }
        let session = Self {
            target,
            process,
            pid,
            thread,
            visible,
            original,
            margin,
            foreground,
            activation,
            region,
            expires: Instant::now() + ARM_TIMEOUT,
            drag: None,
        };
        let (bounds, ring) = region.overlay(visible, margin);
        if let Some(width) = ring {
            if !set_ring(overlay, bounds, width) {
                return None;
            }
        } else {
            SetWindowRgn(overlay, null_mut(), 1);
        }
        if held_at.is_some_and(|point| root_at(point) != target) || !session.valid() {
            return None;
        }
        let positioned = match activation {
            Activation::Hotkey => place(overlay, HWND_TOPMOST, bounds, SWP_SHOWWINDOW),
            Activation::Held => place_above(overlay, target, bounds),
        };
        if !positioned {
            hide_overlay(overlay);
            return None;
        }
        Some(session)
    }

    unsafe fn press(&mut self, overlay: HWND, point: POINT) -> bool {
        if self.drag.is_some() {
            return true;
        }
        if !self.valid()
            || window_rect(self.target) != Some(self.original)
            || (self.activation == Activation::Held && !directly_above(overlay, self.target))
        {
            return false;
        }
        let corner = self.region.corner(self.visible, point, self.margin);
        if let Some(corner) = corner {
            SetCapture(overlay);
            if GetCapture() != overlay {
                return false;
            }
            set_locked_corner(overlay, Some(corner));
            self.drag = Some(Drag {
                corner,
                start: point,
                pending: None,
                last_delta: (0, 0),
                mismatches: 0,
                release_point: None,
            });
            return true;
        }
        false
    }

    unsafe fn valid(&self) -> bool {
        let mut pid = 0;
        GetForegroundWindow() == self.foreground
            && eligible(self.target)
            && GetWindowThreadProcessId(self.target, &mut pid) == self.thread
            && pid == self.pid
            && WaitForSingleObject(self.process.0, 0) == WAIT_TIMEOUT
    }

    unsafe fn tick(&mut self, overlay: HWND) -> bool {
        if !self.valid() {
            return false;
        }
        if key_down(VK_ESCAPE) {
            if self.drag.is_some() {
                request(self.target, self.original);
            }
            return false;
        }
        let Some(drag) = &mut self.drag else {
            if window_rect(self.target) != Some(self.original) {
                return false;
            }
            return match self.activation {
                Activation::Hotkey => Instant::now() < self.expires,
                Activation::Held => {
                    directly_above(overlay, self.target)
                        && pointer().is_some_and(|point| {
                            self.region
                                .corner(self.visible, point, self.margin)
                                .is_some()
                                && root_at(point) == overlay
                        })
                }
            };
        };
        if drag.release_point.is_none() {
            if GetCapture() != overlay {
                return false;
            }
            if !key_down(VK_LBUTTON) {
                let Some(point) = pointer() else { return false };
                drag.release_point = Some(point);
                hide_overlay(overlay);
            }
        }
        let Some(actual) = window_rect(self.target) else {
            return false;
        };
        if let Some(pending) = &drag.pending {
            if actual == pending.requested {
                drag.mismatches = 0;
            } else if pending.started.elapsed() < RESPONSE_TIMEOUT {
                return true;
            } else {
                drag.mismatches += 1;
                if actual == pending.previous || drag.mismatches >= 2 {
                    eprintln!("The target constrained or declined the requested resize.");
                    return false;
                }
            }
            drag.pending = None;
        }
        let Some(point) = drag.release_point.or_else(|| pointer()) else {
            return false;
        };
        let delta = (point.x - drag.start.x, point.y - drag.start.y);
        if delta == drag.last_delta {
            return drag.release_point.is_none();
        }
        drag.last_delta = delta;
        let next = drag
            .corner
            .resize_rect(self.original, delta.0, delta.1, 1, 1);
        if next != actual {
            if !request(self.target, next) {
                eprintln!("Windows declined the resize request.");
                return false;
            }
            drag.pending = Some(Pending {
                previous: actual,
                requested: next,
                started: Instant::now(),
            });
        }
        drag.release_point.is_none() || drag.pending.is_some()
    }
}

unsafe fn request(target: HWND, rect: Rect) -> bool {
    SetWindowPos(
        target,
        null_mut(),
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS,
    ) != 0
}

unsafe fn key_down(key: u16) -> bool {
    GetAsyncKeyState(i32::from(key)) < 0
}

unsafe fn hold_keys() -> bool {
    key_down(VK_CONTROL) && key_down(VK_SHIFT)
}

unsafe fn pointer() -> Option<POINT> {
    let mut point = POINT::default();
    (GetCursorPos(&mut point) != 0).then_some(point)
}

unsafe fn disarm(overlay: HWND, hold: bool) {
    if !hold {
        KillTimer(overlay, TIMER);
    }
    hide_overlay(overlay);
}

unsafe fn root_at(point: POINT) -> HWND {
    GetAncestor(WindowFromPoint(point), GA_ROOT)
}

unsafe fn is_topmost(hwnd: HWND) -> bool {
    GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0
}

unsafe fn directly_above(overlay: HWND, target: HWND) -> bool {
    GetWindow(target, GW_HWNDPREV) == overlay && is_topmost(overlay) == is_topmost(target)
}

unsafe fn place(overlay: HWND, after: HWND, rect: Rect, flags: u32) -> bool {
    SetWindowPos(
        overlay,
        after,
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        flags | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
    ) != 0
}

unsafe fn place_above(overlay: HWND, target: HWND, rect: Rect) -> bool {
    let topmost = is_topmost(target);
    if topmost != is_topmost(overlay) {
        let group = if topmost {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        if !place(overlay, group, rect, SWP_NOSIZE | SWP_NOMOVE) {
            return false;
        }
    }
    let previous = GetWindow(target, GW_HWNDPREV);
    let positioned = if previous == overlay {
        place(overlay, null_mut(), rect, SWP_NOZORDER)
    } else {
        let insert_after = if !previous.is_null() && is_topmost(previous) == topmost {
            previous
        } else if topmost {
            HWND_TOPMOST
        } else {
            HWND_TOP
        };
        place(overlay, insert_after, rect, 0)
    };
    // Keep foreground and overlapping windows above the overlay. If the
    // target moved in the stacking order during setup, fail closed.
    positioned
        && directly_above(overlay, target)
        && place(overlay, null_mut(), rect, SWP_SHOWWINDOW | SWP_NOZORDER)
        && directly_above(overlay, target)
}

unsafe fn hide_overlay(overlay: HWND) {
    set_locked_corner(overlay, None);
    if GetCapture() == overlay {
        ReleaseCapture();
    }
    ShowWindow(overlay, SW_HIDE);
}

unsafe fn client_rect(hwnd: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    let mut origin = POINT::default();
    if GetClientRect(hwnd, &mut rect) == 0
        || ClientToScreen(hwnd, &mut origin) == 0
        || rect.right <= 0
        || rect.bottom <= 0
    {
        return None;
    }
    Some(Rect::new(origin.x, origin.y, rect.right, rect.bottom))
}

unsafe fn eligible(hwnd: HWND) -> bool {
    if hwnd.is_null()
        || hwnd == GetShellWindow()
        || hwnd == GetDesktopWindow()
        || hwnd != GetAncestor(hwnd, GA_ROOT)
        || IsWindowVisible(hwnd) == 0
        || IsIconic(hwnd) != 0
        || IsZoomed(hwnd) != 0
    {
        return false;
    }
    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    style & WS_THICKFRAME != 0
}

unsafe fn standard_process(process: &Process) -> bool {
    let mut token = null_mut();
    if OpenProcessToken(process.0, TOKEN_QUERY, &mut token) == 0 {
        return false;
    }
    let mut elevation = TOKEN_ELEVATION::default();
    let mut returned = 0;
    let ok = GetTokenInformation(
        token,
        TokenElevation,
        (&mut elevation as *mut TOKEN_ELEVATION).cast(),
        size_of::<TOKEN_ELEVATION>() as u32,
        &mut returned,
    ) != 0;
    CloseHandle(token);
    ok && elevation.TokenIsElevated == 0
}

fn from_native(rect: RECT) -> Rect {
    Rect::new(
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
    )
}

unsafe fn window_rect(hwnd: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    (GetWindowRect(hwnd, &mut rect) != 0).then(|| from_native(rect))
}

unsafe fn visible_rect(hwnd: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    let result = DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS as u32,
        (&mut rect as *mut RECT).cast(),
        size_of::<RECT>() as u32,
    );
    (result >= 0 && rect.right > rect.left && rect.bottom > rect.top).then(|| from_native(rect))
}

unsafe fn set_ring(overlay: HWND, bounds: Rect, margin: i32) -> bool {
    let outer = CreateRectRgn(0, 0, bounds.w, bounds.h);
    let inner = if bounds.w > 2 * margin && bounds.h > 2 * margin {
        CreateRectRgn(margin, margin, bounds.w - margin, bounds.h - margin)
    } else {
        CreateRectRgn(0, 0, 0, 0)
    };
    let combined =
        !outer.is_null() && !inner.is_null() && CombineRgn(outer, outer, inner, RGN_DIFF) != 0;
    if !inner.is_null() {
        DeleteObject(inner);
    }
    let transferred = combined && SetWindowRgn(overlay, outer, 1) != 0;
    if !transferred && !outer.is_null() {
        DeleteObject(outer);
    }
    transferred
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    use std::thread;

    use super::*;

    #[test]
    fn drag_moves_only_the_selected_edges() {
        let frame = Rect::new(-100, 80, 400, 300);
        for (corner, expected) in [
            (ResizeCorner::NorthWest, Rect::new(-140, 60, 440, 320)),
            (ResizeCorner::NorthEast, Rect::new(-100, 60, 360, 320)),
            (ResizeCorner::SouthWest, Rect::new(-140, 80, 440, 280)),
            (ResizeCorner::SouthEast, Rect::new(-100, 80, 360, 280)),
        ] {
            assert_eq!(corner.resize_rect(frame, -40, -20, 1, 1), expected);
        }
    }

    #[test]
    fn region_modes_select_corners_and_overlay_bounds() {
        let rect = Rect::new(100, 80, 400, 300);
        let margin = 8;
        assert_eq!(
            Region::Exterior.overlay(rect, margin),
            (Rect::new(92, 72, 416, 316), Some(8))
        );
        assert_eq!(Region::InnerBand.overlay(rect, margin), (rect, Some(8)));
        assert_eq!(Region::Client.overlay(rect, margin), (rect, None));

        // Exterior hits outside only; InnerBand hits inside edge strip only; Client hits anywhere inside.
        let outside_nw = POINT { x: 96, y: 229 };
        let inside_edge_nw = POINT { x: 102, y: 229 };
        let center = POINT { x: 300, y: 230 };
        assert_eq!(
            Region::Exterior.corner(rect, outside_nw, margin),
            Some(ResizeCorner::NorthWest)
        );
        assert_eq!(Region::Exterior.corner(rect, inside_edge_nw, margin), None);
        assert_eq!(Region::InnerBand.corner(rect, outside_nw, margin), None);
        assert_eq!(
            Region::InnerBand.corner(rect, inside_edge_nw, margin),
            Some(ResizeCorner::NorthWest)
        );
        assert_eq!(Region::InnerBand.corner(rect, center, margin), None);
        assert_eq!(
            Region::Client.corner(rect, center, margin),
            Some(ResizeCorner::SouthEast)
        );
    }

    unsafe extern "system" fn fixture_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match message {
            WM_GETMINMAXINFO => {
                let result = DefWindowProcW(hwnd, message, wparam, lparam);
                let limits = &mut *(lparam as *mut MINMAXINFO);
                limits.ptMinTrackSize.x = limits.ptMinTrackSize.x.max(320);
                limits.ptMinTrackSize.y = limits.ptMinTrackSize.y.max(240);
                result
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }

    #[test]
    #[ignore = "helper child process spawned by external_win32_fixture_compatibility"]
    fn fixture_child_process() {
        if std::env::var("LIMINALKIT_RESIZE_FIXTURE").as_deref() != Ok("1") {
            return;
        }
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let class_name: Vec<u16> = "LiminalKitExternalResizeFixture\0".encode_utf16().collect();
            let instance = GetModuleHandleW(std::ptr::null());
            let class = WNDCLASSW {
                lpfnWndProc: Some(fixture_proc),
                hInstance: instance,
                lpszClassName: class_name.as_ptr(),
                hbrBackground: GetSysColorBrush(COLOR_WINDOW),
                ..zeroed()
            };
            assert_ne!(RegisterClassW(&class), 0);

            let resizable = CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                160,
                140,
                460,
                320,
                null_mut(),
                null_mut(),
                instance,
                std::ptr::null(),
            );
            let fixed = CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
                680,
                140,
                300,
                200,
                null_mut(),
                null_mut(),
                instance,
                std::ptr::null(),
            );
            let maximized = CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_MAXIMIZE | WS_VISIBLE,
                0,
                0,
                400,
                300,
                null_mut(),
                null_mut(),
                instance,
                std::ptr::null(),
            );
            let occluder = CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                120,
                110,
                260,
                220,
                null_mut(),
                null_mut(),
                instance,
                std::ptr::null(),
            );
            // Keep maximized behind the resizable fixture, and occluder on top of resizable.
            SetWindowPos(
                maximized,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            SetWindowPos(
                occluder,
                HWND_TOP,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            println!(
                "HWNDS {} {} {} {}",
                resizable as isize, fixed as isize, maximized as isize, occluder as isize
            );
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    unsafe fn wait_rect(hwnd: HWND, expected: Rect) -> Rect {
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut last = window_rect(hwnd).unwrap();
        while Instant::now() < deadline {
            last = window_rect(hwnd).unwrap();
            if last == expected {
                return last;
            }
            thread::sleep(Duration::from_millis(10));
        }
        last
    }

    #[test]
    #[ignore = "spawns external Win32 fixture windows on the active desktop"]
    fn external_win32_fixture_compatibility() {
        let exe = std::env::current_exe().expect("test executable");
        let mut child = Command::new(exe)
            .env("LIMINALKIT_RESIZE_FIXTURE", "1")
            .args([
                "--exact",
                "win32::tests::fixture_child_process",
                "--ignored",
                "--nocapture",
            ])
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn external fixture process");

        struct KillChild(std::process::Child);
        impl Drop for KillChild {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }

        let stdout = child.stdout.take().expect("fixture stdout");
        let mut child_guard = KillChild(child);
        let mut line = String::new();
        let mut reader = BufReader::new(stdout);
        let hwnds: Vec<isize> = loop {
            line.clear();
            let read = reader.read_line(&mut line).expect("read fixture line");
            assert!(read > 0, "fixture exited before publishing HWNDs");
            if let Some(rest) = line.trim().strip_prefix("HWNDS ") {
                break rest
                    .split_whitespace()
                    .map(|part| part.parse::<isize>().expect("hwnd integer"))
                    .collect();
            }
        };
        assert_eq!(hwnds.len(), 4);
        let (target, fixed, maximized, occluder) = (
            hwnds[0] as HWND,
            hwnds[1] as HWND,
            hwnds[2] as HWND,
            hwnds[3] as HWND,
        );

        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            thread::sleep(Duration::from_millis(100));

            // 1. Eligibility gates: resizable passes; fixed-size and maximized are ineligible.
            assert!(
                eligible(target),
                "resizable external window must be eligible"
            );
            assert!(!eligible(fixed), "fixed-size dialog must be ineligible");
            assert!(!eligible(maximized), "maximized window must be ineligible");

            let mut pid = 0;
            let thread_id = GetWindowThreadProcessId(target, &mut pid);
            assert_ne!(thread_id, 0);
            assert_ne!(pid, GetCurrentProcessId());
            let handle = OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                0,
                pid,
            );
            assert!(!handle.is_null());
            let process = Process(handle);
            assert!(standard_process(&process));

            // 2. Overlay z-order occlusion check: place_above keeps overlay directly above target
            // and strictly below an overlapping occluder window.
            let class_name: Vec<u16> = "LiminalKitResizeTestOverlay\0".encode_utf16().collect();
            let instance = GetModuleHandleW(std::ptr::null());
            let class = WNDCLASSW {
                lpfnWndProc: Some(overlay_proc),
                hInstance: instance,
                lpszClassName: class_name.as_ptr(),
                hbrBackground: GetSysColorBrush(COLOR_HIGHLIGHT),
                ..zeroed()
            };
            let _ = RegisterClassW(&class);
            let overlay_state = Box::new(OverlayState {
                locked_corner: Cell::new(None),
            });
            let overlay = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
                class_name.as_ptr(),
                std::ptr::null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                std::ptr::from_ref::<OverlayState>(&overlay_state).cast(),
            );
            assert!(!overlay.is_null());
            SetLayeredWindowAttributes(overlay, 0, 210, LWA_ALPHA);

            let frame = visible_rect(target).expect("visible DWM frame");
            let margin = 8;
            let (bounds, ring) = Region::InnerBand.overlay(frame, margin);
            assert!(set_ring(overlay, bounds, ring.unwrap()));
            let fg_before = GetForegroundWindow();
            assert!(place_above(overlay, target, bounds));
            assert!(directly_above(overlay, target));
            assert_eq!(
                GetForegroundWindow(),
                fg_before,
                "showing the nonactivating overlay must not steal foreground focus"
            );
            // Point inside occluder overlapping target's top-left corner must hit occluder, not overlay.
            let occluded_point = POINT {
                x: frame.x + 2,
                y: frame.y + 2,
            };
            assert_eq!(
                root_at(occluded_point),
                occluder,
                "overlapping window must stay above the overlay"
            );
            // Point on target's exposed bottom-right inner band hits the overlay.
            let exposed_point = POINT {
                x: frame.right() - 2,
                y: frame.bottom() - 2,
            };
            assert_eq!(root_at(exposed_point), overlay);
            // Verify locked cursor during drag survives midpoint crossing.
            set_locked_corner(overlay, Some(ResizeCorner::NorthWest));
            assert_eq!(
                SendMessageW(overlay, WM_SETCURSOR, overlay as WPARAM, HTCLIENT as LPARAM),
                1
            );
            hide_overlay(overlay);

            // 3. All 8 half-sides: move each selected corner and keep opposite corner anchored.
            let original = window_rect(target).expect("initial outer bounds");
            let visible = visible_rect(target).expect("initial visible bounds");
            let mx = visible.x + visible.w / 2;
            let my = visible.y + visible.h / 2;
            let half_sides = [
                (
                    "top-left",
                    POINT {
                        x: mx - 1,
                        y: visible.y - 4,
                    },
                    ResizeCorner::NorthWest,
                    (-24, -18),
                ),
                (
                    "top-right",
                    POINT {
                        x: mx,
                        y: visible.y - 4,
                    },
                    ResizeCorner::NorthEast,
                    (24, -18),
                ),
                (
                    "bottom-left",
                    POINT {
                        x: mx - 1,
                        y: visible.bottom() + 4,
                    },
                    ResizeCorner::SouthWest,
                    (-24, 18),
                ),
                (
                    "bottom-right",
                    POINT {
                        x: mx,
                        y: visible.bottom() + 4,
                    },
                    ResizeCorner::SouthEast,
                    (24, 18),
                ),
                (
                    "left-top",
                    POINT {
                        x: visible.x - 4,
                        y: my - 1,
                    },
                    ResizeCorner::NorthWest,
                    (-20, -14),
                ),
                (
                    "left-bottom",
                    POINT {
                        x: visible.x - 4,
                        y: my,
                    },
                    ResizeCorner::SouthWest,
                    (-20, 14),
                ),
                (
                    "right-top",
                    POINT {
                        x: visible.right() + 4,
                        y: my - 1,
                    },
                    ResizeCorner::NorthEast,
                    (20, -14),
                ),
                (
                    "right-bottom",
                    POINT {
                        x: visible.right() + 4,
                        y: my,
                    },
                    ResizeCorner::SouthEast,
                    (20, 14),
                ),
            ];
            for (name, press, expected_corner, (dx, dy)) in half_sides {
                let corner = Region::Exterior
                    .corner(visible, press, margin)
                    .unwrap_or_else(|| panic!("{name} did not hit exterior band"));
                assert_eq!(corner, expected_corner, "{name}");
                let proposed = corner.resize_rect(original, dx, dy, 1, 1);
                assert!(request(target, proposed), "{name} SetWindowPos failed");
                let actual = wait_rect(target, proposed);
                assert_eq!(actual, proposed, "{name} actual bounds mismatch");
                // Opposite corner stationary within 0..1 px.
                match corner {
                    ResizeCorner::NorthWest => {
                        assert!((actual.right() - original.right()).abs() <= 1);
                        assert!((actual.bottom() - original.bottom()).abs() <= 1);
                    }
                    ResizeCorner::NorthEast => {
                        assert!((actual.x - original.x).abs() <= 1);
                        assert!((actual.bottom() - original.bottom()).abs() <= 1);
                    }
                    ResizeCorner::SouthWest => {
                        assert!((actual.right() - original.right()).abs() <= 1);
                        assert!((actual.y - original.y).abs() <= 1);
                    }
                    ResizeCorner::SouthEast => {
                        assert!((actual.x - original.x).abs() <= 1);
                        assert!((actual.y - original.y).abs() <= 1);
                    }
                }
                // Restore original bounds (Escape cancellation contract).
                assert!(request(target, original));
                assert_eq!(wait_rect(target, original), original);
            }

            // 4. Minimum-size clamp: external fixture clamps to 320x240 via WM_GETMINMAXINFO.
            let too_small = ResizeCorner::SouthEast.resize_rect(original, -400, -400, 1, 1);
            assert!(request(target, too_small));
            let clamped = wait_rect(target, Rect::new(original.x, original.y, 320, 240));
            assert_eq!(clamped, Rect::new(original.x, original.y, 320, 240));
            assert!(request(target, original));
            assert_eq!(wait_rect(target, original), original);

            // 5. Rapid reversal across 12 steps ends cleanly at the final requested size.
            for step in 0..12 {
                let delta = if step % 2 == 0 { (36, 24) } else { (-20, -12) };
                let next = ResizeCorner::SouthEast.resize_rect(original, delta.0, delta.1, 1, 1);
                assert!(request(target, next));
            }
            let final_expected = ResizeCorner::SouthEast.resize_rect(original, -20, -12, 1, 1);
            assert_eq!(wait_rect(target, final_expected), final_expected);

            // 6. Focus stayed untouched throughout.
            assert_eq!(GetForegroundWindow(), fg_before);

            // 7. Target closure mid-drag is detected cleanly.
            let _ = child_guard.0.kill();
            let _ = child_guard.0.wait();
            assert_ne!(WaitForSingleObject(process.0, 2000), WAIT_TIMEOUT);
            assert!(!eligible(target));

            SetWindowLongPtrW(overlay, GWLP_USERDATA, 0);
            DestroyWindow(overlay);
        }
    }

    unsafe fn top_level_windows() -> Vec<HWND> {
        unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> i32 {
            let list = &mut *(lparam as *mut Vec<HWND>);
            if IsWindowVisible(hwnd) != 0 && hwnd == GetAncestor(hwnd, GA_ROOT) {
                list.push(hwnd);
            }
            1
        }
        let mut list = Vec::new();
        EnumWindows(Some(collect), (&mut list as *mut Vec<HWND>) as LPARAM);
        list
    }

    unsafe fn wait_new_eligible_window(before: &[HWND], timeout: Duration) -> Option<HWND> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            for hwnd in top_level_windows() {
                if !before.contains(&hwnd) && eligible(hwnd) {
                    if let Some(rect) = window_rect(hwnd) {
                        if rect.w >= 200 && rect.h >= 150 {
                            return Some(hwnd);
                        }
                    }
                }
            }
            thread::sleep(Duration::from_millis(50));
        }
        None
    }

    unsafe fn probe_real_window(label: &str, hwnd: HWND) {
        if IsZoomed(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
            thread::sleep(Duration::from_millis(150));
        }
        // Start from a known restored position comfortably inside the work area.
        let seed = Rect::new(140, 120, 640, 440);
        assert!(
            request(hwnd, seed),
            "{label}: initial seed SetWindowPos failed"
        );
        let original = wait_rect(hwnd, seed);
        let visible = visible_rect(hwnd).expect("visible DWM frame");
        let dpi = GetDpiForWindow(hwnd);
        let border_left = visible.x - original.x;
        let border_right = original.right() - visible.right();
        let border_bottom = original.bottom() - visible.bottom();

        let mut max_anchor_err = 0i32;
        let mut sides_ok = 0u32;
        let mx = visible.x + visible.w / 2;
        let my = visible.y + visible.h / 2;
        let margin = ((RESIZE_MARGIN * dpi.max(96) as i32 + 48) / 96).max(1);
        for (name, press, (dx, dy)) in [
            (
                "top-left",
                POINT {
                    x: mx - 1,
                    y: visible.y - 4,
                },
                (-28, -20),
            ),
            (
                "top-right",
                POINT {
                    x: mx,
                    y: visible.y - 4,
                },
                (28, -20),
            ),
            (
                "bottom-left",
                POINT {
                    x: mx - 1,
                    y: visible.bottom() + 4,
                },
                (-28, 20),
            ),
            (
                "bottom-right",
                POINT {
                    x: mx,
                    y: visible.bottom() + 4,
                },
                (28, 20),
            ),
            (
                "left-top",
                POINT {
                    x: visible.x - 4,
                    y: my - 1,
                },
                (-24, -16),
            ),
            (
                "left-bottom",
                POINT {
                    x: visible.x - 4,
                    y: my,
                },
                (-24, 16),
            ),
            (
                "right-top",
                POINT {
                    x: visible.right() + 4,
                    y: my - 1,
                },
                (24, -16),
            ),
            (
                "right-bottom",
                POINT {
                    x: visible.right() + 4,
                    y: my,
                },
                (24, 16),
            ),
        ] {
            let corner = Region::Exterior
                .corner(visible, press, margin)
                .unwrap_or_else(|| panic!("{label} {name}: no corner"));
            let proposed = corner.resize_rect(original, dx, dy, 1, 1);
            assert!(
                request(hwnd, proposed),
                "{label} {name}: SetWindowPos failed"
            );
            let actual = wait_rect(hwnd, proposed);
            let anchor_err = match corner {
                ResizeCorner::NorthWest => (actual.right() - original.right())
                    .abs()
                    .max((actual.bottom() - original.bottom()).abs()),
                ResizeCorner::NorthEast => (actual.x - original.x)
                    .abs()
                    .max((actual.bottom() - original.bottom()).abs()),
                ResizeCorner::SouthWest => (actual.right() - original.right())
                    .abs()
                    .max((actual.y - original.y).abs()),
                ResizeCorner::SouthEast => (actual.x - original.x)
                    .abs()
                    .max((actual.y - original.y).abs()),
            };
            max_anchor_err = max_anchor_err.max(anchor_err);
            if actual == proposed && anchor_err <= 1 {
                sides_ok += 1;
            }
            assert!(request(hwnd, original), "{label} {name}: restore failed");
            let _ = wait_rect(hwnd, original);
        }
        // Check minimum-size clamping response (request 80x60 from SE).
        let tiny = ResizeCorner::SouthEast.resize_rect(
            original,
            -(original.w - 80),
            -(original.h - 60),
            1,
            1,
        );
        assert!(request(hwnd, tiny));
        thread::sleep(Duration::from_millis(120));
        let clamped = window_rect(hwnd).unwrap();
        let _ = request(hwnd, original);
        let _ = wait_rect(hwnd, original);

        println!(
            "COMPAT | {label} | dpi={dpi} | border=({border_left},{border_right},{border_bottom}) | half_sides={sides_ok}/8 | max_anchor_err={max_anchor_err}px | min_clamp={}x{}",
            clamped.w, clamped.h
        );
        assert_eq!(
            sides_ok, 8,
            "{label}: expected all 8 half-sides to resize cleanly"
        );
        assert!(
            max_anchor_err <= 1,
            "{label}: anchor drifted by {max_anchor_err}px"
        );
    }

    #[test]
    #[ignore = "launches temporary Notepad, Explorer and Edge windows on the active desktop"]
    fn real_windows_apps_compatibility() {
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

            // 1. Notepad
            let before = top_level_windows();
            let mut notepad = Command::new("notepad.exe").spawn().expect("launch notepad");
            if let Some(hwnd) = wait_new_eligible_window(&before, Duration::from_secs(5)) {
                probe_real_window("Notepad", hwnd);
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            } else {
                println!("COMPAT | Notepad | skipped (no new top-level window detected)");
            }
            let _ = notepad.kill();
            let _ = notepad.wait();
            thread::sleep(Duration::from_millis(150));

            // 2. File Explorer (fresh temp folder)
            let temp_dir = std::env::temp_dir().join("liminalkit-resize-explorer-probe");
            let _ = std::fs::create_dir_all(&temp_dir);
            let before = top_level_windows();
            let _ = Command::new("explorer.exe").arg(&temp_dir).spawn();
            if let Some(hwnd) = wait_new_eligible_window(&before, Duration::from_secs(6)) {
                probe_real_window("Explorer", hwnd);
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                thread::sleep(Duration::from_millis(200));
            } else {
                println!("COMPAT | Explorer | skipped (no new top-level window detected)");
            }
            let _ = std::fs::remove_dir_all(&temp_dir);

            // 3. Microsoft Edge (Chromium) with isolated temporary profile
            let edge_path = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe";
            if std::path::Path::new(edge_path).exists() {
                let profile = std::env::temp_dir().join("liminalkit-resize-edge-probe");
                let _ = std::fs::remove_dir_all(&profile);
                let _ = std::fs::create_dir_all(&profile);
                let before = top_level_windows();
                let mut edge = Command::new(edge_path)
                    .arg(format!("--user-data-dir={}", profile.display()))
                    .args([
                        "--no-first-run",
                        "--no-default-browser-check",
                        "--new-window",
                        "about:blank",
                    ])
                    .spawn()
                    .expect("launch edge");
                if let Some(hwnd) = wait_new_eligible_window(&before, Duration::from_secs(8)) {
                    thread::sleep(Duration::from_millis(300));
                    probe_real_window("Edge (Chromium)", hwnd);
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                    thread::sleep(Duration::from_millis(300));
                } else {
                    println!(
                        "COMPAT | Edge (Chromium) | skipped (no new top-level window detected)"
                    );
                }
                let _ = edge.kill();
                let _ = edge.wait();
                let _ = std::fs::remove_dir_all(&profile);
            }
        }
    }
}
