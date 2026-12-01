//! Opt-in Win32 desktop host. The compatibility runner remains available.

#[cfg(feature = "accessibility")]
mod accessibility;
mod chrome;
mod input;
mod touch;

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::error::Error;
use std::io;
use std::num::NonZeroIsize;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use liminalkit_raster::{Rect, WindowBuffer};
use liminalkit_shell::{KeyInput, Modifiers, MouseButton, Presenter, PresenterBackend, Scale};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawWindowHandle,
    Win32WindowHandle, WindowHandle,
};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId};
use windows_sys::Win32::UI::{
    Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*,
};
use windows_sys::Win32::UI::{Input::Ime::ISC_SHOWUICOMPOSITIONWINDOW, Shell::DragAcceptFiles};

use crate::host_api::{
    after_busy, frame_interval, scroll_event, FrameInfo, ImeEvent, KeyEvent,
    MultiSurfacePresenterFactory, PixelApp, SurfacePresenterFactory, Waker, WheelSample,
};
use crate::resize::{ResizeCorner, RESIZE_MARGIN};
use crate::{SoftbufferPresenter, SurfaceTarget, WindowConfig, WindowRequest};

const WAKE_MESSAGE: u32 = WM_APP + 1;
const RELEASE_WINDOW: u32 = WM_APP + 2;
const SERVICE_WAKE: u32 = WM_APP + 3;
const TICK_TIMER: usize = 1;
type Windows = Vec<(WindowConfig, Box<dyn PixelApp>)>;
type Incoming = Box<dyn FnMut() -> Windows>;
type Producer<'a> = (Box<dyn FnOnce(Waker) + 'a>, Incoming);

/// Run one application using the native Windows message loop and softbuffer.
pub fn run_app(app: impl PixelApp + 'static, config: WindowConfig) -> Result<(), Box<dyn Error>> {
    run_windows(vec![(config, Box::new(app))])
}

/// Run one application using the native Windows message loop and an owned
/// surface presenter. Call this on the process's UI thread.
pub fn run_app_with_surface_presenter(
    app: impl PixelApp + 'static,
    config: WindowConfig,
    presenter: SurfacePresenterFactory,
) -> Result<(), Box<dyn Error>> {
    let initial = RefCell::new(Some(presenter));
    run_windows_with_surface_presenter(
        vec![(config, Box::new(app))],
        Box::new(move |target| {
            let initial = initial.borrow_mut().take();
            if let Some(make) = initial {
                make(target)
            } else {
                software(target)
            }
        }),
    )
}

/// Run several independent windows on the calling UI thread.
pub fn run_windows(apps: Windows) -> Result<(), Box<dyn Error>> {
    run_windows_with_surface_presenter(apps, Box::new(software))
}

/// Build one presenter per window, including windows opened later.
pub fn run_windows_with_surface_presenter(
    apps: Windows,
    presenter: MultiSurfacePresenterFactory,
) -> Result<(), Box<dyn Error>> {
    // SAFETY: the pump creates, drives, and drops each window on this thread.
    unsafe { run_on_ui_thread(apps, presenter, None) }
}

/// Run a producer-backed window service. Closing its last window leaves it
/// waiting for more requests. An application can end it with should_exit.
pub fn run_window_service(
    start: impl FnOnce(Waker),
    incoming: impl FnMut() -> Windows + 'static,
) -> Result<(), Box<dyn Error>> {
    // SAFETY: the pump keeps the native state on this thread. The producer's
    // waker only posts a message to the queue, while the queue is active.
    unsafe {
        run_on_ui_thread(
            Vec::new(),
            Box::new(software),
            Some((Box::new(start), Box::new(incoming))),
        )
    }
}

fn software(target: SurfaceTarget) -> Result<Box<dyn Presenter>, liminalkit_shell::PresentError> {
    Ok(Box::new(SoftbufferPresenter::new(target)?))
}

struct WindowOwner {
    hwnd: NonZeroIsize,
    thread: u32,
}

impl WindowOwner {
    fn hwnd(&self) -> HWND {
        self.hwnd.get() as HWND
    }
}

impl HasWindowHandle for WindowOwner {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: the host intercepts automatic close and the owner keeps
        // the HWND alive while borrowed.
        Ok(unsafe {
            WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(self.hwnd)))
        })
    }
}

impl HasDisplayHandle for WindowOwner {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::windows())
    }
}

impl Drop for WindowOwner {
    fn drop(&mut self) {
        // SAFETY: DestroyWindow requires the creating thread. A surface
        // dropped on another thread queues destruction on the owner thread.
        unsafe {
            if GetCurrentThreadId() == self.thread {
                DestroyWindow(self.hwnd());
            } else {
                PostMessageW(self.hwnd(), RELEASE_WINDOW, 0, 0);
            }
        }
    }
}

struct DpiContext(DPI_AWARENESS_CONTEXT);

impl Drop for DpiContext {
    fn drop(&mut self) {
        // SAFETY: run_on_ui_thread keeps this guard on its creating thread.
        unsafe { SetThreadDpiAwarenessContext(self.0) };
    }
}

struct ServiceWake(Arc<Mutex<Option<u32>>>);

impl Drop for ServiceWake {
    fn drop(&mut self) {
        *self.0.lock().unwrap_or_else(|poison| poison.into_inner()) = None;
    }
}

struct LiveWindow {
    own: Arc<WindowOwner>,
    bridge: Box<Bridge>,
}

impl Drop for LiveWindow {
    fn drop(&mut self) {
        // SAFETY: the window still exists and the bridge outlives detachment.
        // Clear user data before asking Win32 to hide the window, which can
        // send synchronous focus and layout messages.
        unsafe {
            SetWindowLongPtrW(self.own.hwnd(), GWLP_USERDATA, 0);
            KillTimer(self.own.hwnd(), TICK_TIMER);
            ShowWindow(self.own.hwnd(), SW_HIDE);
        }
        #[cfg(feature = "accessibility")]
        let was_accessible = self
            .bridge
            .accessibility
            .borrow_mut()
            .take()
            .is_some_and(|adapter| adapter.is_active());
        let mut running = self.bridge.app.borrow_mut().take();
        if let Some(state) = &mut running {
            // SAFETY: the HWND remains owned by this LiveWindow.
            unsafe { state.icons.detach(self.own.hwnd()) };
            #[cfg(feature = "accessibility")]
            if was_accessible {
                state.app.on_accessibility_deactivated();
            }
        }
        drop(running);
    }
}

#[derive(Clone, Copy)]
struct CharKeyMeta {
    scan: u16,
    repeat: bool,
    modifiers: Modifiers,
}

enum Event {
    Tick,
    Timer,
    DisplayChanged,
    ThemeChanged,
    Focus(bool),
    Cursor(i32, i32),
    CursorLeft,
    Button(MouseButton, bool),
    Key(KeyEvent),
    Character(u16, Option<CharKeyMeta>),
    Modifiers(Modifiers),
    Wheel(WheelSample),
    FileDrop(PathBuf),
    Ime(ImeEvent),
    Touch(liminalkit_shell::TouchEvent),
    CancelContact(u32),
    CancelTouches,
}

struct Bridge {
    #[cfg(feature = "accessibility")]
    accessibility: RefCell<Option<accessibility::Accessibility>>,
    events: RefCell<VecDeque<Event>>,
    app: RefCell<Option<Running>>,
    panic: Cell<Option<Box<dyn Any + Send>>>,
    closed: Cell<bool>,
    exit: Cell<bool>,
    requested: RefCell<Windows>,
    track_cursor: Cell<bool>,
    buttons: Cell<u8>,
    repaint: Cell<bool>,
    pending_char_key: Cell<Option<CharKeyMeta>>,
    busy: Cell<Option<(Instant, Duration)>>,
    ime: input::Ime,
    touch_history: RefCell<Vec<touch::PointerSample>>,
    min_width: Option<f64>,
    min_height: Option<f64>,
    corner_resize: bool,
    fullscreen: chrome::Fullscreen,
    cursor: chrome::ClientCursor,
}

struct Running {
    presenter: Box<dyn Presenter>,
    app: Box<dyn PixelApp>,
    buffer: WindowBuffer,
    scale: Scale,
    theme: Option<bool>,
    interval: Duration,
    pending_surrogate: Option<(u16, Option<CharKeyMeta>)>,
    next_tick: Option<Instant>,
    touches: touch::Contacts,
    icons: chrome::Icons,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.touches.cancel_all(self.app.as_mut());
        self.app.on_exit();
    }
}

unsafe fn run_on_ui_thread(
    mut pending: Windows,
    factory: MultiSurfacePresenterFactory,
    producer: Option<Producer<'_>>,
) -> Result<(), Box<dyn Error>> {
    if pending.is_empty() && producer.is_none() {
        return Ok(());
    }
    let previous_dpi = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    if previous_dpi.is_null() {
        return Err(io::Error::last_os_error().into());
    }
    let _dpi = DpiContext(previous_dpi);
    let class = wide("LiminalKitWin32Host");
    let instance = GetModuleHandleW(null());
    let wndclass = WNDCLASSW {
        hInstance: instance,
        lpszClassName: class.as_ptr(),
        lpfnWndProc: Some(window_proc),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        ..WNDCLASSW::default()
    };
    if RegisterClassW(&wndclass) == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(ERROR_CLASS_ALREADY_EXISTS as i32) {
            return Err(error.into());
        }
    }
    let mut message = MSG::default();
    let service_wake = ServiceWake(Arc::new(Mutex::new(None)));
    let mut incoming = producer.map(|(start, incoming)| {
        // Create the message queue before handing its address to a producer.
        PeekMessageW(&mut message, null_mut(), 0, 0, PM_NOREMOVE);
        *service_wake.0.lock().expect("service wake lock") = Some(GetCurrentThreadId());
        let signal = Arc::clone(&service_wake.0);
        start(Waker::from_fn(move || {
            let thread = signal.lock().unwrap_or_else(|poison| poison.into_inner());
            if let Some(thread) = *thread {
                PostThreadMessageW(thread, SERVICE_WAKE, 0, 0);
            }
        }));
        incoming
    });
    if let Some(incoming) = &mut incoming {
        pending.extend(incoming());
    }
    let mut windows: Vec<LiveWindow> = Vec::new();
    loop {
        for window in &windows {
            if let Some(panic) = window.bridge.panic.take() {
                resume_unwind(panic);
            }
        }
        if windows.iter().any(|window| window.bridge.exit.get()) {
            return Ok(());
        }
        for window in &windows {
            pending.append(&mut *window.bridge.requested.borrow_mut());
        }
        windows.retain(|window| !window.bridge.closed.get());
        for (config, app) in pending.drain(..) {
            windows.push(open_window(app, config, &factory, instance, &class)?);
        }
        if windows.is_empty() && incoming.is_none() {
            return Ok(());
        }
        match GetMessageW(&mut message, null_mut(), 0, 0) {
            -1 => return Err(io::Error::last_os_error().into()),
            0 => return Ok(()),
            _ if message.hwnd.is_null() && message.message == SERVICE_WAKE => {
                if let Some(incoming) = &mut incoming {
                    pending.extend(incoming());
                }
            }
            _ => {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

unsafe fn open_window(
    app: Box<dyn PixelApp>,
    config: WindowConfig,
    factory: &MultiSurfacePresenterFactory,
    instance: HINSTANCE,
    class: &[u16],
) -> Result<LiveWindow, Box<dyn Error>> {
    let bridge = Box::new(Bridge {
        #[cfg(feature = "accessibility")]
        accessibility: RefCell::new(None),
        events: RefCell::new(VecDeque::new()),
        app: RefCell::new(None),
        panic: Cell::new(None),
        closed: Cell::new(false),
        exit: Cell::new(false),
        requested: RefCell::new(Vec::new()),
        track_cursor: Cell::new(false),
        buttons: Cell::new(0),
        repaint: Cell::new(false),
        pending_char_key: Cell::new(None),
        busy: Cell::new(None),
        ime: input::Ime::default(),
        touch_history: RefCell::new(Vec::new()),
        min_width: config.min_width,
        min_height: config.min_height,
        corner_resize: config.resizable && config.corner_resize,
        fullscreen: chrome::Fullscreen::default(),
        cursor: chrome::ClientCursor::default(),
    });
    let mut style = WS_OVERLAPPEDWINDOW;
    if !config.resizable {
        style &= !(WS_THICKFRAME | WS_MAXIMIZEBOX);
    }
    let ex_style = if config.transparent {
        WS_EX_NOREDIRECTIONBITMAP
    } else {
        0
    };
    let dpi = GetDpiForSystem().max(96);
    let mut outer = RECT {
        right: physical(config.width, dpi),
        bottom: physical(config.height, dpi),
        ..RECT::default()
    };
    if AdjustWindowRectExForDpi(&mut outer, style, 0, ex_style, dpi) == 0 {
        return Err(io::Error::last_os_error().into());
    }
    let hwnd = CreateWindowExW(
        ex_style,
        class.as_ptr(),
        wide(&config.title).as_ptr(),
        style,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        outer.right - outer.left,
        outer.bottom - outer.top,
        null_mut(),
        null_mut(),
        instance,
        std::ptr::from_ref::<Bridge>(&bridge).cast(),
    );
    let hwnd = NonZeroIsize::new(hwnd as isize).ok_or_else(io::Error::last_os_error)?;
    let live = LiveWindow {
        own: Arc::new(WindowOwner {
            hwnd,
            thread: GetCurrentThreadId(),
        }),
        bridge,
    };
    let hwnd = live.own.hwnd();
    let size = client_size(hwnd).ok_or_else(io::Error::last_os_error)?;
    let scale = Scale::new(f64::from(GetDpiForWindow(hwnd)) / 96.0);
    let target = SurfaceTarget::new(live.own.clone(), size);
    let presenter = factory(target)?;
    if config.transparent && !presenter.see_through() {
        return Err(
            io::Error::other("the Win32 presenter cannot draw a transparent window").into(),
        );
    }
    let theme = chrome::system_dark_mode();
    let mut running = Running {
        presenter,
        app,
        buffer: WindowBuffer::new(0, 0),
        scale,
        theme,
        interval: refresh_interval(hwnd),
        pending_surrogate: None,
        next_tick: None,
        touches: touch::Contacts::default(),
        icons: chrome::Icons::new(config.icon),
    };
    let weak = Arc::downgrade(&live.own);
    let waker = Waker::from_fn(move || {
        if let Some(owner) = weak.upgrade() {
            // Posting while the owner is held prevents HWND reuse.
            PostMessageW(owner.hwnd(), WAKE_MESSAGE, 0, 0);
        }
    });
    #[cfg(feature = "accessibility")]
    live.bridge
        .accessibility
        .replace(Some(accessibility::Accessibility::new(
            accesskit_windows::HWND(hwnd),
            waker.clone(),
        )));
    running.app.attach(waker);
    running.app.on_window_attached(live.own.as_ref());
    running.icons.update(hwnd);
    live.bridge.ime.sync(
        hwnd,
        running.app.ime_allowed(),
        running.app.ime_cursor_area(),
    );
    DragAcceptFiles(hwnd, 1);
    running.app.on_scale(scale);
    running
        .app
        .on_presenter(running.presenter.backend(), running.presenter.see_through());
    if let Some(dark) = running.theme {
        running.app.on_theme(dark);
    }
    live.bridge.app.replace(Some(running));
    ShowWindow(hwnd, SW_SHOW);
    InvalidateRect(hwnd, null(), 0);
    Ok(live)
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCCREATE {
        let creation = &*(lparam as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize);
    }
    let Some(bridge) = (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Bridge).as_ref() else {
        if message == RELEASE_WINDOW {
            DestroyWindow(hwnd);
            return 0;
        }
        return DefWindowProcW(hwnd, message, wparam, lparam);
    };
    // A PixelApp can panic during WM_PAINT. Resume it only after Win32
    // returns to the Rust event loop.
    match catch_unwind(AssertUnwindSafe(|| {
        bridge.message(hwnd, message, wparam, lparam)
    })) {
        Ok(result) => result,
        Err(panic) => {
            bridge.panic.set(Some(panic));
            bridge.closed.set(true);
            0
        }
    }
}

impl Bridge {
    unsafe fn message(&self, hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let event = match message {
            #[cfg(feature = "accessibility")]
            WM_GETOBJECT if !self.closed.get() => {
                let accessibility = self.accessibility.borrow();
                if let Some((result, activated)) = accessibility.as_ref().and_then(|adapter| {
                    adapter.handle_get_object(
                        accesskit_windows::WPARAM(wparam),
                        accesskit_windows::LPARAM(lparam),
                    )
                }) {
                    if activated {
                        InvalidateRect(hwnd, null(), 0);
                    }
                    return result.0;
                }
                return DefWindowProcW(hwnd, message, wparam, lparam);
            }
            WM_CLOSE => {
                self.closed.set(true);
                PostMessageW(hwnd, WM_CANCELMODE, 0, 0);
                return 0;
            }
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut paint);
                EndPaint(hwnd, &paint);
                self.paint(hwnd);
                return 0;
            }
            WM_ERASEBKGND => return 1,
            WM_NCHITTEST if self.corner_resize && !self.fullscreen.active() => {
                return hit_test(hwnd, wparam, lparam);
            }
            WM_SETCURSOR if wparam == hwnd as WPARAM && lparam as u16 == HTCLIENT as u16 => {
                self.cursor.apply();
                return 1;
            }
            WM_GETMINMAXINFO if self.fullscreen.active() => {
                return DefWindowProcW(hwnd, message, wparam, lparam);
            }
            WM_GETMINMAXINFO => {
                let result = DefWindowProcW(hwnd, message, wparam, lparam);
                let limits = &mut *(lparam as *mut MINMAXINFO);
                let dpi = GetDpiForWindow(hwnd).max(96);
                let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
                let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                let mut rect = RECT {
                    right: self.min_width.map_or(0, |width| physical(width, dpi)),
                    bottom: self.min_height.map_or(0, |height| physical(height, dpi)),
                    ..RECT::default()
                };
                if AdjustWindowRectExForDpi(&mut rect, style, 0, ex, dpi) != 0 {
                    if self.min_width.is_some() {
                        limits.ptMinTrackSize.x =
                            limits.ptMinTrackSize.x.max(rect.right - rect.left);
                    }
                    if self.min_height.is_some() {
                        limits.ptMinTrackSize.y =
                            limits.ptMinTrackSize.y.max(rect.bottom - rect.top);
                    }
                }
                return result;
            }
            WM_DPICHANGED => {
                if self.fullscreen.active() {
                    self.events.borrow_mut().push_back(Event::DisplayChanged);
                } else {
                    let rect = &*(lparam as *const RECT);
                    SetWindowPos(
                        hwnd,
                        null_mut(),
                        rect.left,
                        rect.top,
                        rect.right - rect.left,
                        rect.bottom - rect.top,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                }
                InvalidateRect(hwnd, null(), 0);
                return 0;
            }
            WM_SIZE | WM_EXITSIZEMOVE => {
                if message == WM_SIZE {
                    self.events.borrow_mut().push_back(Event::CancelTouches);
                }
                InvalidateRect(hwnd, null(), 0);
                return DefWindowProcW(hwnd, message, wparam, lparam);
            }
            WM_CANCELMODE | WM_POWERBROADCAST
                if message == WM_CANCELMODE || wparam == PBT_APMSUSPEND as usize =>
            {
                self.events.borrow_mut().push_back(Event::CancelTouches);
                InvalidateRect(hwnd, null(), 0);
                return DefWindowProcW(hwnd, message, wparam, lparam);
            }
            WM_MOVE | WM_DISPLAYCHANGE => Event::DisplayChanged,
            WM_SETTINGCHANGE => Event::ThemeChanged,
            WAKE_MESSAGE => Event::Tick,
            WM_TIMER if wparam == TICK_TIMER => {
                KillTimer(hwnd, TICK_TIMER);
                Event::Timer
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                self.ime.reset();
                Event::Focus(message == WM_SETFOCUS)
            }
            WM_IME_SETCONTEXT if self.ime.allowed() => {
                return DefWindowProcW(
                    hwnd,
                    message,
                    wparam,
                    lparam & !(ISC_SHOWUICOMPOSITIONWINDOW as LPARAM),
                );
            }
            WM_IME_STARTCOMPOSITION => {
                if let Some(update) = self.ime.start() {
                    self.events.borrow_mut().push_back(Event::Ime(update));
                    InvalidateRect(hwnd, null(), 0);
                }
                return DefWindowProcW(hwnd, message, wparam, lparam);
            }
            WM_IME_COMPOSITION | WM_IME_ENDCOMPOSITION if self.ime.allowed() => {
                let mut updates = Vec::new();
                if message == WM_IME_COMPOSITION {
                    self.ime
                        .change(hwnd, lparam as u32, |update| updates.push(update));
                } else {
                    self.ime.end(hwnd, |update| updates.push(update));
                }
                self.events
                    .borrow_mut()
                    .extend(updates.into_iter().map(Event::Ime));
                InvalidateRect(hwnd, null(), 0);
                if message == WM_IME_ENDCOMPOSITION {
                    return DefWindowProcW(hwnd, message, wparam, lparam);
                }
                return 0;
            }
            WM_POINTERDOWN
            | WM_POINTERUPDATE
            | WM_POINTERUP
            | WM_POINTERENTER
            | WM_POINTERLEAVE
            | WM_POINTERCAPTURECHANGED => {
                let pointer = u32::from(wparam as u16);
                let is_touch = touch::is_touch(pointer);
                if message == WM_POINTERCAPTURECHANGED && lparam != hwnd as LPARAM {
                    // Capture loss can outlive the pointer's queryable data.
                    self.events
                        .borrow_mut()
                        .push_back(Event::CancelContact(pointer));
                    InvalidateRect(hwnd, null(), 0);
                }
                if !is_touch {
                    if message == WM_POINTERUP {
                        self.events
                            .borrow_mut()
                            .push_back(Event::CancelContact(pointer));
                        InvalidateRect(hwnd, null(), 0);
                    }
                    return DefWindowProcW(hwnd, message, wparam, lparam);
                }
                if matches!(message, WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP) {
                    let mut events = self.events.borrow_mut();
                    let mut history = self.touch_history.borrow_mut();
                    if !touch::read(hwnd, pointer, &mut history, |contact| {
                        events.push_back(Event::Touch(contact))
                    }) && message == WM_POINTERUP
                    {
                        events.push_back(Event::CancelContact(pointer));
                    }
                    InvalidateRect(hwnd, null(), 0);
                }
                return 0;
            }
            WM_MOUSEMOVE if touch::promoted_mouse() => return 0,
            WM_MOUSEMOVE => {
                if !self.track_cursor.get() {
                    let mut tracking = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    self.track_cursor.set(TrackMouseEvent(&mut tracking) != 0);
                }
                let (x, y) = point(lparam);
                Event::Cursor(x, y)
            }
            WM_MOUSELEAVE => {
                self.track_cursor.set(false);
                Event::CursorLeft
            }
            WM_CAPTURECHANGED => {
                let held = self.buttons.replace(0);
                for (index, button) in [MouseButton::Left, MouseButton::Right, MouseButton::Middle]
                    .into_iter()
                    .enumerate()
                {
                    if held & (1 << index) != 0 {
                        self.events
                            .borrow_mut()
                            .push_back(Event::Button(button, false));
                    }
                }
                InvalidateRect(hwnd, null(), 0);
                return 0;
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP
            | WM_MBUTTONUP => {
                if touch::promoted_mouse() {
                    return 0;
                }
                let pressed = matches!(message, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN);
                let (button, bit) = match message {
                    WM_LBUTTONDOWN | WM_LBUTTONUP => (MouseButton::Left, 1),
                    WM_RBUTTONDOWN | WM_RBUTTONUP => (MouseButton::Right, 2),
                    _ => (MouseButton::Middle, 4),
                };
                let previous = self.buttons.get();
                let held = if pressed {
                    previous | bit
                } else {
                    previous & !bit
                };
                self.buttons.set(held);
                if pressed && previous == 0 {
                    SetCapture(hwnd);
                } else if held == 0 && GetCapture() == hwnd {
                    ReleaseCapture();
                }
                let (x, y) = point(lparam);
                self.events.borrow_mut().push_back(Event::Cursor(x, y));
                self.events
                    .borrow_mut()
                    .push_back(Event::Modifiers(modifiers()));
                Event::Button(button, pressed)
            }
            WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => {
                let modifiers = modifiers();
                let pressed = matches!(message, WM_KEYDOWN | WM_SYSKEYDOWN);
                let repeat = pressed && lparam & (1 << 30) != 0;
                let scan = ((lparam >> 16) & 0x1ff) as u16;
                let mut events = self.events.borrow_mut();
                events.push_back(Event::Modifiers(modifiers));
                if let Some(key) =
                    navigation_key(wparam as u32).or_else(|| shortcut_key(wparam as u32, modifiers))
                {
                    self.pending_char_key.set(None);
                    events.push_back(Event::Key(KeyEvent {
                        key,
                        text: String::new(),
                        physical: format!("ScanCode({scan:#05x})"),
                        pressed,
                        repeat,
                        modifiers,
                    }));
                } else if pressed {
                    if message == WM_KEYDOWN {
                        self.pending_char_key.set(Some(CharKeyMeta {
                            scan,
                            repeat,
                            modifiers,
                        }));
                    } else {
                        self.pending_char_key.set(None);
                    }
                } else {
                    self.pending_char_key.set(None);
                    if let Some(ch) = printable_key_char(wparam as u32, scan, modifiers) {
                        events.push_back(Event::Key(KeyEvent {
                            key: KeyInput::Character(ch),
                            text: String::new(),
                            physical: format!("ScanCode({scan:#05x})"),
                            pressed: false,
                            repeat: false,
                            modifiers,
                        }));
                    }
                }
                drop(events);
                InvalidateRect(hwnd, null(), 0);
                return DefWindowProcW(hwnd, message, wparam, lparam);
            }
            WM_DEADCHAR | WM_SYSDEADCHAR => {
                self.pending_char_key.set(None);
                return DefWindowProcW(hwnd, message, wparam, lparam);
            }
            WM_CHAR => Event::Character(wparam as u16, self.pending_char_key.take()),
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => Event::Wheel(input::wheel(
                wparam,
                message == WM_MOUSEHWHEEL,
                modifiers(),
                after_busy(Instant::now(), self.busy.get()),
            )),
            WM_DROPFILES => {
                let dropped = input::DropFiles(wparam as _);
                self.events
                    .borrow_mut()
                    .extend(dropped.paths().into_iter().map(Event::FileDrop));
                InvalidateRect(hwnd, null(), 0);
                return 0;
            }
            _ => return DefWindowProcW(hwnd, message, wparam, lparam),
        };
        self.events.borrow_mut().push_back(event);
        InvalidateRect(hwnd, null(), 0);
        0
    }

    unsafe fn paint(&self, hwnd: HWND) {
        if self.closed.get() {
            return;
        }
        // Win32 can call the procedure recursively while a presenter or
        // native control is working. The outer paint owns the app then.
        let Ok(mut state) = self.app.try_borrow_mut() else {
            self.repaint.set(true);
            return;
        };
        let Some(state) = state.as_mut() else { return };
        let pending = self.events.borrow().len();
        let mut tick = false;
        let mut display_changed = false;
        let mut theme_changed = false;
        for _ in 0..pending {
            let event = self.events.borrow_mut().pop_front().expect("event count");
            match event {
                Event::Tick => tick = true,
                Event::Timer => {
                    state.next_tick = None;
                    tick = true;
                }
                Event::DisplayChanged => display_changed = true,
                Event::ThemeChanged => theme_changed = true,
                Event::Focus(focused) => {
                    if !focused {
                        state.touches.cancel_all(state.app.as_mut());
                        state.pending_surrogate = None;
                        self.pending_char_key.set(None);
                        state.app.on_modifiers(Modifiers::default());
                        state.app.on_ime(&ImeEvent::Disabled);
                    }
                    state.app.on_focus_changed(focused);
                    #[cfg(feature = "accessibility")]
                    if let Some(adapter) = self.accessibility.borrow().as_ref() {
                        adapter.update_focus(focused);
                    }
                }
                Event::Cursor(x, y) => state.app.on_cursor(x as f32, y as f32),
                Event::CursorLeft => state.app.on_cursor_left(),
                Event::Button(button, pressed) => state.app.on_mouse(button, pressed),
                Event::Key(event) => {
                    if event.pressed {
                        state.app.on_key(&event.key);
                    }
                    state.app.on_key_event(&event);
                }
                Event::Character(unit, meta) => state.character(unit, meta),
                Event::Modifiers(modifiers) => state.app.on_modifiers(modifiers),
                Event::Wheel(sample) => {
                    state.app.on_modifiers(sample.modifiers);
                    state.app.on_wheel(&sample);
                    let legacy = scroll_event(&sample, state.scale);
                    state.app.on_scroll(legacy.pixel_dx, legacy.pixel_dy);
                    state.app.on_scroll_event(&legacy);
                }
                Event::FileDrop(path) => state.app.on_file_drop(path),
                Event::Ime(ime) => state.app.on_ime(&ime),
                Event::Touch(contact) => state.touches.deliver(contact, state.app.as_mut()),
                Event::CancelContact(id) => state.touches.cancel(id, state.app.as_mut()),
                Event::CancelTouches => state.touches.cancel_all(state.app.as_mut()),
            }
        }
        #[cfg(feature = "accessibility")]
        if let Some(adapter) = self.accessibility.borrow().as_ref() {
            adapter.deliver_actions(state.app.as_mut());
        }
        if tick {
            state.app.tick();
        }
        if theme_changed {
            let dark = chrome::system_dark_mode();
            if dark != state.theme {
                state.theme = dark;
                if let Some(dark) = dark {
                    state.app.on_theme(dark);
                }
            }
        }
        self.poll_requests(hwnd, state);
        if self.closed.get() {
            // During a system move/size loop return control to our pump.
            PostMessageW(hwnd, WM_CANCELMODE, 0, 0);
            return;
        }
        if display_changed {
            if let Err(error) = self.fullscreen.refit(hwnd) {
                state
                    .app
                    .on_host_error(&format!("Win32 fullscreen monitor bounds: {error}"));
            }
            state.interval = refresh_interval(hwnd);
        }
        let scale = Scale::new(f64::from(GetDpiForWindow(hwnd)) / 96.0);
        if scale != state.scale {
            state.scale = scale;
            state.icons.update(hwnd);
            state.app.on_layout_changed();
            state.app.on_scale(scale);
        }
        if IsIconic(hwnd) == 0 {
            if let Some((w, h)) = client_size(hwnd).filter(|(w, h)| *w > 0 && *h > 0) {
                let started = Instant::now();
                state.draw(w, h);
                let ended = Instant::now();
                self.busy
                    .set(Some((ended, ended.saturating_duration_since(started))));
                self.cursor.set(
                    hwnd,
                    state.app.cursor_shape(),
                    scale,
                    self.buttons.get() != 0,
                );
                if self
                    .ime
                    .sync(hwnd, state.app.ime_allowed(), state.app.ime_cursor_area())
                {
                    state.app.on_ime(&ImeEvent::Disabled);
                }
                #[cfg(feature = "accessibility")]
                if let Some(adapter) = self.accessibility.borrow().as_ref() {
                    adapter.publish(state.app.as_mut());
                }
                self.poll_requests(hwnd, state);
                if self.closed.get() {
                    PostMessageW(hwnd, WM_CANCELMODE, 0, 0);
                    return;
                }
                if !self.requested.borrow().is_empty() {
                    PostMessageW(hwnd, WM_NULL, 0, 0);
                }
            }
        }
        state.schedule(hwnd);
        if self.repaint.replace(false) || !self.events.borrow().is_empty() {
            InvalidateRect(hwnd, null(), 0);
        }
    }

    unsafe fn poll_requests(&self, hwnd: HWND, state: &mut Running) {
        if let Some(title) = state.app.poll_title() {
            SetWindowTextW(hwnd, wide(&title).as_ptr());
        }
        if let Some(fullscreen) = state.app.poll_fullscreen() {
            if let Err(error) = self.fullscreen.set(hwnd, fullscreen) {
                state
                    .app
                    .on_host_error(&format!("Win32 fullscreen: {error}"));
            }
        }
        let mut close_seen = false;
        while let Some(request) = state.app.poll_window() {
            match request {
                WindowRequest::Close => {
                    self.closed.set(true);
                    if close_seen {
                        break;
                    }
                    close_seen = true;
                }
                WindowRequest::Open { config, app } => {
                    self.requested.borrow_mut().push((config, app));
                }
            }
        }
        if state.app.should_exit() {
            self.exit.set(true);
            self.closed.set(true);
        }
    }
}

impl Running {
    fn character(&mut self, unit: u16, meta: Option<CharKeyMeta>) {
        if (0xd800..=0xdbff).contains(&unit) {
            self.pending_surrogate = Some((unit, meta));
            return;
        }
        let prefix = self
            .pending_surrogate
            .take()
            .filter(|_| (0xdc00..=0xdfff).contains(&unit));
        let meta = meta.or_else(|| prefix.and_then(|(_, saved)| saved));
        let units = [prefix.map_or(unit, |(high, _)| high), unit];
        if let Some(Ok(ch)) =
            char::decode_utf16(units[..1 + usize::from(prefix.is_some())].iter().copied()).next()
        {
            if !ch.is_control() {
                let key = KeyInput::Character(ch);
                self.app.on_key(&key);
                let event = KeyEvent {
                    key,
                    text: ch.to_string(),
                    physical: meta
                        .map_or_else(String::new, |m| format!("ScanCode({:#05x})", m.scan)),
                    pressed: true,
                    repeat: meta.is_some_and(|m| m.repeat),
                    modifiers: meta.map_or_else(Modifiers::default, |m| m.modifiers),
                };
                self.app.on_key_event(&event);
            }
        }
    }

    fn draw(&mut self, w: u32, h: u32) {
        if (self.buffer.width, self.buffer.height) != (w, h) {
            if let Err(error) = self.presenter.resize(w, h) {
                self.app.on_host_error(&error.to_string());
                return;
            }
            self.buffer.resize(w, h);
            self.app.on_layout_changed();
        }
        self.app.on_frame(&FrameInfo {
            now: Instant::now(),
            interval: self.interval,
        });
        self.app.render(&mut self.buffer, self.scale);
        let effects = if self.presenter.backend() == PresenterBackend::Gpu {
            self.app.effects()
        } else {
            None
        };
        if let Err(error) = self.presenter.present_frame(&self.buffer, effects) {
            self.app.on_host_error(&error.to_string());
        }
    }

    unsafe fn schedule(&mut self, hwnd: HWND) {
        let Some(interval) = self.app.animation_interval() else {
            if self.next_tick.take().is_some() {
                KillTimer(hwnd, TICK_TIMER);
            }
            return;
        };
        let now = Instant::now();
        let deadline = self
            .next_tick
            .filter(|deadline| *deadline > now)
            .or_else(|| now.checked_add(interval.max(self.interval)));
        if deadline != self.next_tick {
            self.next_tick = deadline;
            if let Some(deadline) = deadline {
                let delay = deadline
                    .saturating_duration_since(now)
                    .as_millis()
                    .clamp(1, i32::MAX as u128);
                if SetTimer(hwnd, TICK_TIMER, delay as u32, None) == 0 {
                    self.next_tick = None;
                    self.app
                        .on_host_error(&io::Error::last_os_error().to_string());
                }
            }
        }
    }
}

fn navigation_key(key: u32) -> Option<KeyInput> {
    Some(match u16::try_from(key).ok()? {
        VK_RETURN => KeyInput::Enter,
        VK_ESCAPE => KeyInput::Escape,
        VK_BACK => KeyInput::Backspace,
        VK_TAB => KeyInput::Tab,
        VK_DELETE => KeyInput::Delete,
        VK_INSERT => KeyInput::Insert,
        VK_LEFT => KeyInput::Left,
        VK_RIGHT => KeyInput::Right,
        VK_UP => KeyInput::Up,
        VK_DOWN => KeyInput::Down,
        VK_HOME => KeyInput::Home,
        VK_END => KeyInput::End,
        VK_PRIOR => KeyInput::PageUp,
        VK_NEXT => KeyInput::PageDown,
        key @ VK_F1..=VK_F24 => KeyInput::Function((key - VK_F1 + 1) as u8),
        _ => return None,
    })
}

fn shortcut_key(virtual_key: u32, modifiers: Modifiers) -> Option<KeyInput> {
    if !modifiers.control || modifiers.alt {
        // Control+Alt can be AltGr. TranslateMessage owns its text.
        return None;
    }
    // SAFETY: pass the current thread's keyboard layout handle by value.
    let mapped = unsafe { MapVirtualKeyExW(virtual_key, MAPVK_VK_TO_CHAR, GetKeyboardLayout(0)) };
    if mapped == 0 || mapped >> 31 != 0 {
        return None;
    }
    let ch = char::from_u32(mapped)?;
    if !ch.is_alphabetic() {
        return None;
    }
    Some(KeyInput::Character(if modifiers.shift {
        ch
    } else {
        ch.to_ascii_lowercase()
    }))
}

fn printable_key_char(virtual_key: u32, scan: u16, modifiers: Modifiers) -> Option<char> {
    // SAFETY: pass a valid 256-byte keyboard state array and output buffer;
    // flag 0x4 tells Windows 10 1607+ not to alter dead-key state.
    unsafe {
        let mut state = [0u8; 256];
        if modifiers.shift {
            state[usize::from(VK_SHIFT)] = 0x80;
        }
        if modifiers.control {
            state[usize::from(VK_CONTROL)] = 0x80;
        }
        if modifiers.alt {
            state[usize::from(VK_MENU)] = 0x80;
        }
        let layout = GetKeyboardLayout(0);
        let mut buffer = [0u16; 8];
        let count = ToUnicodeEx(
            virtual_key,
            u32::from(scan),
            state.as_ptr(),
            buffer.as_mut_ptr(),
            buffer.len() as i32,
            0x4,
            layout,
        );
        if count > 0 {
            return char::decode_utf16(buffer[..count as usize].iter().copied())
                .next()
                .and_then(Result::ok)
                .filter(|ch| !ch.is_control());
        }
        let mapped = MapVirtualKeyExW(virtual_key, MAPVK_VK_TO_CHAR, layout);
        if mapped == 0 || mapped >> 31 != 0 {
            return None;
        }
        let ch = char::from_u32(mapped).filter(|ch| !ch.is_control())?;
        Some(if modifiers.shift {
            ch
        } else {
            ch.to_ascii_lowercase()
        })
    }
}

unsafe fn modifiers() -> Modifiers {
    let held = |key| GetKeyState(i32::from(key)) < 0;
    Modifiers {
        shift: held(VK_SHIFT),
        control: held(VK_CONTROL),
        alt: held(VK_MENU),
        logo: held(VK_LWIN) || held(VK_RWIN),
    }
}

fn point(value: LPARAM) -> (i32, i32) {
    (i32::from(value as i16), i32::from((value >> 16) as i16))
}

unsafe fn hit_test(hwnd: HWND, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let hit = DefWindowProcW(hwnd, WM_NCHITTEST, wparam, lparam);
    if IsZoomed(hwnd) != 0 || GetCapture() == hwnd {
        return hit;
    }
    let (x, y) = point(lparam);
    let corner = if matches!(
        hit as u32,
        HTLEFT | HTRIGHT | HTTOP | HTBOTTOM | HTTOPLEFT | HTTOPRIGHT | HTBOTTOMLEFT | HTBOTTOMRIGHT
    ) {
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return hit;
        }
        Some(ResizeCorner::at(
            Rect::new(
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
            ),
            x,
            y,
        ))
    } else if hit == HTCLIENT as LRESULT {
        let mut client = POINT { x, y };
        let Some((w, h)) = client_size(hwnd) else {
            return hit;
        };
        if ScreenToClient(hwnd, &mut client) == 0 {
            return hit;
        }
        let rect = Rect::new(0, 0, w as i32, h as i32);
        if modifiers().alt && rect.contains(client.x, client.y) {
            Some(ResizeCorner::at(rect, client.x, client.y))
        } else {
            let dpi = GetDpiForWindow(hwnd).max(96);
            ResizeCorner::interior(
                rect,
                client.x,
                client.y,
                physical(f64::from(RESIZE_MARGIN), dpi),
            )
        }
    } else {
        None
    };
    match corner {
        Some(ResizeCorner::NorthWest) => HTTOPLEFT as LRESULT,
        Some(ResizeCorner::NorthEast) => HTTOPRIGHT as LRESULT,
        Some(ResizeCorner::SouthWest) => HTBOTTOMLEFT as LRESULT,
        Some(ResizeCorner::SouthEast) => HTBOTTOMRIGHT as LRESULT,
        None => hit,
    }
}

unsafe fn client_size(hwnd: HWND) -> Option<(u32, u32)> {
    let mut client = RECT::default();
    (GetClientRect(hwnd, &mut client) != 0)
        .then_some((client.right.max(0) as u32, client.bottom.max(0) as u32))
}

unsafe fn refresh_interval(hwnd: HWND) -> Duration {
    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(monitor, &mut info.monitorInfo) == 0 {
        return frame_interval(None);
    }
    let mut mode = DEVMODEW {
        dmSize: std::mem::size_of::<DEVMODEW>() as u16,
        ..DEVMODEW::default()
    };
    let refreshed =
        EnumDisplaySettingsW(info.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode) != 0;
    frame_interval(
        (refreshed && mode.dmDisplayFrequency > 1)
            .then(|| mode.dmDisplayFrequency.saturating_mul(1000)),
    )
}

fn physical(logical: f64, dpi: u32) -> i32 {
    (logical * f64::from(dpi) / 96.0)
        .round()
        .clamp(1.0, f64::from(i16::MAX)) as i32
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use std::sync::mpsc;

    use super::*;

    struct Smoke {
        first_frame: Option<mpsc::Sender<()>>,
        notify: Option<mpsc::Receiver<()>>,
        exit: bool,
    }

    impl PixelApp for Smoke {
        fn on_window_attached(&mut self, window: &dyn crate::WindowHandles) {
            let handle = window.window_handle().expect("native handle");
            let RawWindowHandle::Win32(handle) = handle.as_raw() else {
                panic!("expected Win32 window");
            };
            // SAFETY: the hidden window is live on this thread during attach.
            unsafe { verify_native_hit_tests(handle.hwnd.get() as HWND) };
        }

        fn attach(&mut self, waker: Waker) {
            let (notify, received) = mpsc::channel();
            let worker = self.notify.take().expect("one attach");
            std::thread::spawn(move || {
                if worker.recv_timeout(Duration::from_secs(3)).is_ok() {
                    let _ = notify.send(());
                    waker.wake();
                }
            });
            self.notify = Some(received);
        }

        fn render(&mut self, buffer: &mut WindowBuffer, _scale: Scale) {
            assert!(buffer.width > 0 && buffer.height > 0);
            buffer.pixels.fill(0x0040_6080);
            if let Some(notify) = self.first_frame.take() {
                notify.send(()).expect("worker is listening");
            }
        }

        fn tick(&mut self) {
            self.exit = self
                .notify
                .as_ref()
                .is_some_and(|notify| notify.try_recv().is_ok());
        }

        fn should_exit(&self) -> bool {
            self.exit
        }

        fn on_host_error(&mut self, error: &str) {
            panic!("native smoke test: {error}");
        }
    }

    unsafe fn verify_native_hit_tests(hwnd: HWND) {
        let (w, h) = client_size(hwnd).expect("client size");
        let (w, h) = (w as i32, h as i32);
        let mut origin = POINT::default();
        assert_ne!(ClientToScreen(hwnd, &mut origin), 0);
        for (x, y, expected) in [
            (w / 4, 1, HTTOPLEFT),
            (w * 3 / 4, 1, HTTOPRIGHT),
            (w / 4, h - 2, HTBOTTOMLEFT),
            (w * 3 / 4, h - 2, HTBOTTOMRIGHT),
            (1, h / 4, HTTOPLEFT),
            (1, h * 3 / 4, HTBOTTOMLEFT),
            (w - 2, h / 4, HTTOPRIGHT),
            (w - 2, h * 3 / 4, HTBOTTOMRIGHT),
            (w / 2, h / 2, HTCLIENT),
        ] {
            let packed =
                u32::from((origin.x + x) as u16) | (u32::from((origin.y + y) as u16) << 16);
            let hit = SendMessageW(hwnd, WM_NCHITTEST, 0, packed as LPARAM);
            assert_eq!(hit as u32, expected, "hit at client ({x}, {y})");
        }
    }

    #[test]
    #[ignore = "opens a real Win32 window and uses the desktop presenter"]
    fn two_windows_can_run_in_sequence_and_close_from_a_worker_wake() {
        for _ in 0..2 {
            let (first_frame, notify) = mpsc::channel();
            let app = Smoke {
                first_frame: Some(first_frame),
                notify: Some(notify),
                exit: false,
            };
            run_app(
                app,
                WindowConfig::new("Win32 host smoke test", 320.0, 200.0).corner_resize(),
            )
            .expect("run and tear down a native window");
        }
    }

    struct ServiceWindow {
        opened: Rc<Cell<u32>>,
        close: Option<Box<dyn FnOnce()>>,
    }

    impl PixelApp for ServiceWindow {
        fn on_window_attached(&mut self, _: &dyn crate::WindowHandles) {
            self.opened.set(self.opened.get() + 1);
        }

        fn render(&mut self, _: &mut WindowBuffer, _: Scale) {}

        fn poll_window(&mut self) -> Option<WindowRequest> {
            self.close.as_ref().map(|_| WindowRequest::Close)
        }

        fn on_exit(&mut self) {
            if let Some(notify) = self.close.take() {
                notify();
            }
        }

        fn should_exit(&self) -> bool {
            self.close.is_none()
        }
    }

    #[test]
    #[ignore = "opens native windows and exercises the Windows message queue"]
    fn service_reopens_after_the_last_window_closes() {
        let opened = Rc::new(Cell::new(0));
        let status = opened.clone();
        let (send, receive) = mpsc::channel();
        let next = send.clone();
        let mut wake_service = None;
        // The start callback can borrow the caller, while the incoming
        // callback receives its own clone from the queued first request.
        run_window_service(
            |wake| {
                send.send(wake.clone()).expect("initial request");
                wake_service = Some(wake);
            },
            move || {
                receive
                    .try_iter()
                    .map(|wake: Waker| {
                        let close = (opened.get() == 0).then(|| {
                            let next = next.clone();
                            Box::new(move || {
                                next.send(wake.clone()).expect("second request");
                                wake.wake();
                            }) as Box<dyn FnOnce()>
                        });
                        let app = ServiceWindow {
                            opened: opened.clone(),
                            close,
                        };
                        (
                            WindowConfig::new("Native window service", 320.0, 200.0),
                            Box::new(app) as Box<dyn PixelApp>,
                        )
                    })
                    .collect()
            },
        )
        .expect("run native service");
        assert_eq!(status.get(), 2);
        wake_service.expect("service started").wake();
    }

    #[derive(Default)]
    struct InputTrace {
        transitions: Vec<(KeyInput, String, bool, bool)>,
        pressed: Vec<KeyInput>,
        wheels: Vec<(f64, f64)>,
        files: Vec<PathBuf>,
        ime: Vec<ImeEvent>,
        theme: Option<bool>,
    }

    struct InputApp(Rc<RefCell<InputTrace>>, Instant);

    fn received_composition(trace: &InputTrace) -> bool {
        trace.ime.windows(3).any(|events| {
            matches!(
                events,
                [ImeEvent::Enabled, ImeEvent::Preedit(..), ImeEvent::Disabled]
            )
        })
    }

    impl PixelApp for InputApp {
        fn on_theme(&mut self, dark: bool) {
            self.0.borrow_mut().theme = Some(dark);
        }

        fn on_window_attached(&mut self, window: &dyn crate::WindowHandles) {
            let RawWindowHandle::Win32(handle) = window.window_handle().unwrap().as_raw() else {
                panic!("expected a Win32 window");
            };
            let hwnd = handle.hwnd.get() as HWND;
            // SAFETY: exercises standard messages on the live test window.
            unsafe {
                let scan = (0x1c << 16) | 1;
                SendMessageW(hwnd, WM_KEYDOWN, VK_RETURN as usize, scan);
                SendMessageW(hwnd, WM_KEYDOWN, VK_RETURN as usize, scan | (1 << 30));
                SendMessageW(hwnd, WM_KEYUP, VK_RETURN as usize, scan | (1 << 30));

                // Printable key press, repeat, and release.
                let a_scan = (0x1e << 16) | 1;
                SendMessageW(hwnd, WM_KEYDOWN, usize::from(b'A'), a_scan);
                SendMessageW(hwnd, WM_CHAR, usize::from(b'a'), a_scan);
                SendMessageW(hwnd, WM_KEYDOWN, usize::from(b'A'), a_scan | (1 << 30));
                SendMessageW(hwnd, WM_CHAR, usize::from(b'a'), a_scan | (1 << 30));
                SendMessageW(hwnd, WM_KEYUP, usize::from(b'A'), a_scan | (1 << 30));

                // Dead key followed by composed character.
                SendMessageW(hwnd, WM_DEADCHAR, usize::from(b'\''), 1);
                SendMessageW(hwnd, WM_CHAR, 'é' as usize, 1);

                for unit in "🦀".encode_utf16() {
                    SendMessageW(hwnd, WM_CHAR, usize::from(unit), 1);
                }
                let quarter = usize::from(-30i16 as u16) << 16;
                SendMessageW(hwnd, WM_MOUSEWHEEL, quarter, 0);
                SendMessageW(hwnd, WM_MOUSEHWHEEL, quarter, 0);
                send_drop(hwnd);
                // Process these after attach establishes the IME policy.
                PostMessageW(hwnd, WM_IME_STARTCOMPOSITION, 0, 0);
                PostMessageW(hwnd, WM_IME_COMPOSITION, 0, 0);
                PostMessageW(hwnd, WM_IME_ENDCOMPOSITION, 0, 0);
            }
        }

        fn render(&mut self, _: &mut WindowBuffer, _: Scale) {}

        fn on_key_event(&mut self, event: &KeyEvent) {
            self.0.borrow_mut().transitions.push((
                event.key.clone(),
                event.text.clone(),
                event.pressed,
                event.repeat,
            ));
        }

        fn on_key(&mut self, key: &KeyInput) {
            self.0.borrow_mut().pressed.push(key.clone());
        }

        fn on_wheel(&mut self, sample: &WheelSample) {
            self.0
                .borrow_mut()
                .wheels
                .push(sample.notches().expect("wheel notch"));
        }

        fn on_file_drop(&mut self, path: PathBuf) {
            self.0.borrow_mut().files.push(path);
        }

        fn on_ime(&mut self, event: &ImeEvent) {
            self.0.borrow_mut().ime.push(event.clone());
        }

        fn should_exit(&self) -> bool {
            received_composition(&self.0.borrow()) || Instant::now() >= self.1
        }

        fn animation_interval(&self) -> Option<Duration> {
            Some(Duration::from_millis(100))
        }
    }

    unsafe fn send_drop(hwnd: HWND) {
        use windows_sys::Win32::System::Memory::{GlobalAlloc, GMEM_FIXED};
        use windows_sys::Win32::UI::Shell::DROPFILES;

        let paths: Vec<u16> = "C:\\한글.txt\0C:\\second.txt\0\0".encode_utf16().collect();
        let header_size = std::mem::size_of::<DROPFILES>();
        let handle = GlobalAlloc(GMEM_FIXED, header_size + paths.len() * 2);
        assert!(!handle.is_null());
        handle.cast::<DROPFILES>().write(DROPFILES {
            pFiles: header_size as u32,
            fWide: 1,
            ..DROPFILES::default()
        });
        std::ptr::copy_nonoverlapping(
            paths.as_ptr(),
            handle.cast::<u8>().add(header_size).cast(),
            paths.len(),
        );
        // The recipient owns the allocation and frees it with DragFinish.
        SendMessageW(hwnd, WM_DROPFILES, handle as usize, 0);
    }

    #[test]
    #[ignore = "exercises native Win32 input message delivery on a live HWND"]
    fn native_messages_reach_the_app_in_order() {
        let trace = Rc::new(RefCell::new(InputTrace::default()));
        run_app(
            InputApp(trace.clone(), Instant::now() + Duration::from_secs(3)),
            WindowConfig::new("Win32 input test", 320.0, 200.0),
        )
        .unwrap();
        let trace = trace.borrow();
        assert!(received_composition(&trace), "IME trace: {:?}", trace.ime);
        assert!(
            trace.theme.is_some(),
            "expected initial system theme callback"
        );
        assert_eq!(
            trace.transitions,
            [
                (KeyInput::Enter, String::new(), true, false),
                (KeyInput::Enter, String::new(), true, true),
                (KeyInput::Enter, String::new(), false, false),
                (KeyInput::Character('a'), "a".into(), true, false),
                (KeyInput::Character('a'), "a".into(), true, true),
                (KeyInput::Character('a'), String::new(), false, false),
                (KeyInput::Character('é'), "é".into(), true, false),
                (KeyInput::Character('🦀'), "🦀".into(), true, false),
            ]
        );
        assert_eq!(
            trace.pressed,
            [
                KeyInput::Enter,
                KeyInput::Enter,
                KeyInput::Character('a'),
                KeyInput::Character('a'),
                KeyInput::Character('é'),
                KeyInput::Character('🦀'),
            ]
        );
        assert_eq!(trace.wheels, [(0.0, -0.25), (0.25, 0.0)]);
        assert_eq!(
            trace.files,
            [
                PathBuf::from("C:\\한글.txt"),
                PathBuf::from("C:\\second.txt")
            ]
        );
    }

    #[test]
    #[ignore = "opens two Win32 windows in sequence by replacing one in a single poll_window drain"]
    fn window_can_replace_itself_in_one_poll_drain() {
        struct Replacer {
            replace_after_render: bool,
            requests: VecDeque<WindowRequest>,
            rendered: Rc<Cell<u32>>,
        }
        impl PixelApp for Replacer {
            fn render(&mut self, _: &mut WindowBuffer, _: Scale) {
                self.rendered.set(self.rendered.get() + 1);
                if self.replace_after_render {
                    self.replace_after_render = false;
                    self.requests.push_back(WindowRequest::Open {
                        config: WindowConfig::new("Replacement", 280.0, 180.0),
                        app: Box::new(Replacer {
                            replace_after_render: false,
                            requests: VecDeque::new(),
                            rendered: self.rendered.clone(),
                        }),
                    });
                    self.requests.push_back(WindowRequest::Close);
                }
            }
            fn poll_window(&mut self) -> Option<WindowRequest> {
                self.requests.pop_front()
            }
            fn should_exit(&self) -> bool {
                self.rendered.get() >= 2
            }
        }
        let rendered = Rc::new(Cell::new(0));
        let first = Replacer {
            replace_after_render: true,
            requests: VecDeque::new(),
            rendered: rendered.clone(),
        };
        run_app(first, WindowConfig::new("Original", 280.0, 180.0)).unwrap();
        assert_eq!(rendered.get(), 2);
    }
}
