//! The application contract shared by desktop hosts.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::SurfaceTarget;
use liminalkit_raster::WindowBuffer;
pub use liminalkit_shell::scroll::{GesturePhase, ScrollSettings, WheelSample};
pub use liminalkit_shell::CursorShape;
use liminalkit_shell::{
    KeyInput, Modifiers, MouseButton, PresentError, Presenter, Scale, TouchEvent,
};
#[cfg(feature = "winit-host")]
use liminalkit_winit_compat::winit::window::Window;

/// A handle that wakes the windows from another thread.
///
/// The reason this exists is latency. Without it a client that receives its
/// state over a socket has only one way to notice something arrived: ask on a
/// timer. A 33 ms timer costs an average of 16 ms between the daemon answering
/// a keystroke and the screen showing it — half a keystroke's worth of delay
/// that no amount of faster drawing recovers — and it costs thirty wakeups a
/// second forever, on a counter where nothing is happening.
///
/// Waking on arrival removes both at once: the redraw happens when there is
/// something new to draw, and an idle terminal sleeps.
///
/// Cloneable and `Send`, so the socket thread keeps one. Waking windows that
/// have already closed is a no-op rather than an error — a snapshot arriving
/// during shutdown is ordinary, not exceptional.
///
/// The winit host makes one from its event loop. A host that is not winit —
/// a direct KMS host, a test harness — makes one with [`Waker::from_fn`], so
/// the same [`PixelApp`] runs under either without knowing which.
#[derive(Clone)]
pub struct Waker {
    custom: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl std::fmt::Debug for Waker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Waker")
            .field("custom", &self.custom.is_some())
            .finish()
    }
}

/// The only user event: "look again". Deliberately carries nothing — the
/// application already owns its channels, and a payload here would be a second
/// path for state to arrive on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wake;

impl Waker {
    /// A waker attached to nothing, for tests and for the `screens` examples
    /// that render without an event loop.
    pub fn detached() -> Waker {
        Waker { custom: None }
    }

    /// A waker for another host: `wake` calls `wake`. It must be cheap,
    /// non-blocking and callable from any thread.
    pub fn from_fn(wake: impl Fn() + Send + Sync + 'static) -> Waker {
        Waker {
            custom: Some(Arc::new(wake)),
        }
    }

    /// Ask the windows to run a tick and repaint as soon as they can.
    pub fn wake(&self) {
        if let Some(wake) = &self.custom {
            wake();
        }
    }
}

/// One key transition, including release, the whole committed string, and the
/// physical key. [`PixelApp::on_key`] still receives presses only, as the
/// first character, so existing callers keep working.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: KeyInput,
    /// The whole string the key committed. Empty for navigation keys and for
    /// key-up. More than one scalar when the platform delivers one.
    pub text: String,
    /// Debug name of the physical key (`KeyA`, `F13`, …).
    pub physical: String,
    pub pressed: bool,
    pub repeat: bool,
    pub modifiers: Modifiers,
}

/// A scroll, reduced to pixels with the line deltas alongside.
///
/// Superseded by [`WheelSample`], which keeps the platform's own unit, a
/// timestamp and the modifiers, and is what [`PixelApp::on_wheel`] receives.
/// This stays, with [`PixelApp::on_scroll_event`], until the applications
/// that read it have moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollEvent {
    pub pixel_dx: f32,
    pub pixel_dy: f32,
    /// Set when the platform reported lines rather than pixels.
    pub line_dx: Option<f32>,
    pub line_dy: Option<f32>,
    pub phase: GesturePhase,
}

/// Where the IME candidate window should sit, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImeCursorArea {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// What the host knows about the frame it is about to ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameInfo {
    /// When the frame is being drawn. Anything that moves over time is drawn
    /// where it should be at this instant.
    pub now: Instant,
    /// How long the display takes to show one frame: the interval worth
    /// asking for while something is animating. A sixtieth of a second when
    /// the display does not say.
    pub interval: Duration,
}

/// A display's frame interval from its refresh rate in millihertz.
///
/// Kept between a thirtieth and a two-hundred-and-fortieth of a second: a
/// display that reports nonsense must not turn an animation into a slide show
/// or into a spin.
pub fn frame_interval(refresh_millihertz: Option<u32>) -> Duration {
    const DEFAULT: Duration = Duration::from_nanos(16_666_667);
    match refresh_millihertz {
        Some(millihertz) if millihertz > 0 => {
            Duration::from_secs_f64(1_000.0 / f64::from(millihertz))
                .clamp(Duration::from_secs(1) / 240, Duration::from_secs(1) / 30)
        }
        _ => DEFAULT,
    }
}

/// Whether an event that arrived at `now` probably waited in the queue.
///
/// `busy` is when the host last finished a tick or a frame and how long that
/// took. Events that pile up behind a slow frame are all delivered the moment
/// it ends, a fraction of a millisecond apart, whatever the spacing they were
/// made with. Their delivery times say nothing about how fast the wheel was
/// turning, and anything measuring that has to be told.
pub fn after_busy(now: Instant, busy: Option<(Instant, Duration)>) -> bool {
    const LONG: Duration = Duration::from_millis(4);
    const SOON: Duration = Duration::from_millis(1);
    busy.is_some_and(|(ended, took)| took >= LONG && now.saturating_duration_since(ended) <= SOON)
}

pub trait PixelApp {
    /// Paint the whole frame. `buffer` is the window's physical size;
    /// `scale` converts the logical units layout is written in.
    fn render(&mut self, buffer: &mut WindowBuffer, scale: Scale);

    /// A frame is about to be drawn: called immediately before
    /// [`PixelApp::render`], with the time to draw it for. An application
    /// that animates takes its clock from here rather than from the system,
    /// so that what it draws depends only on what it was told.
    fn on_frame(&mut self, _frame: &FrameInfo) {}

    /// The window moved to a display with a different scale factor. The
    /// next `render` receives it too; this is for caches keyed on scale.
    fn on_scale(&mut self, _scale: Scale) {}

    /// Layout geometry changes before the next render. Identity-sensitive
    /// surfaces should invalidate semantic targets here.
    fn on_layout_changed(&mut self) {}

    /// Take a handle that wakes this window from another thread.
    ///
    /// Called once, before the loop starts. An application whose state arrives
    /// on a socket should hand this to whatever owns the socket: it is the
    /// difference between the screen updating when the answer arrives and the
    /// screen updating on the next timer.
    fn attach(&mut self, _waker: Waker) {}

    /// Called once per native window creation, before initial presentation. Platform integration
    /// may borrow its raw handles here; it must retire associated resources in `on_exit`.
    #[cfg(feature = "winit-host")]
    fn on_native_window(&mut self, _window: &Window) {}

    /// Attach to a live native window using backend-neutral handles.
    /// The borrowed handle is scoped to this call. Retire native resources
    /// created here in [`Self::on_exit`] before the host tears down the window.
    fn on_window_attached(&mut self, _window: &dyn crate::WindowHandles) {}

    /// How soon the application wants the next unprompted redraw. `None` waits
    /// for input or a wake; a duration ticks.
    ///
    /// Prefer `None` and a [`Waker`]. A tick is for something the application
    /// itself is animating — a flash that has to end on time — not for
    /// noticing that a message arrived, which is what a wake is for. An
    /// interval here is thirty wakeups a second on a machine that is supposed
    /// to be idle between customers.
    fn animation_interval(&self) -> Option<Duration> {
        None
    }

    fn tick(&mut self) {}
    fn on_key(&mut self, _key: &KeyInput) {}

    /// Press and release, with the full committed string and the physical key.
    fn on_key_event(&mut self, _event: &KeyEvent) {}

    /// IME composition: CJK, emoji-picker, dictation. `Commit` text belongs
    /// in the focused field (see `TextFieldState::insert_str`); `Preedit` is
    /// for showing the in-progress composition. Direct-key typing — Thai
    /// stacks included — still arrives through `on_key`, unchanged.
    fn on_ime(&mut self, _ime: &ImeEvent) {}
    /// Native window keyboard focus changed. Cancel composition and pending
    /// asynchronous field edits on loss, without destroying logical field focus.
    fn on_focus_changed(&mut self, _focused: bool) {}

    /// A new window title to apply, or `None` for no change. The shell drains
    /// this every frame and calls `Window::set_title`, so per-section
    /// subtitles need no window access. One-shot by convention: return the
    /// title once, then `None`.
    fn poll_title(&mut self) -> Option<String> {
        None
    }

    /// A change of full-screen state the application wants. Polled like
    /// [`PixelApp::poll_title`]: return `Some(true)` once to enter borderless
    /// full screen on the current monitor, `Some(false)` once to leave it.
    fn poll_fullscreen(&mut self) -> Option<bool> {
        None
    }

    /// Open another OS window, or close this one. Drained every frame, so an
    /// application that wants two windows returns `Some` twice (usually across
    /// two frames, one-shot like [`PixelApp::poll_title`]); the host keeps
    /// draining until it sees `None`.
    ///
    /// A window that closes itself and opens another in the same drain
    /// replaces itself: the close removes only the window that asked.
    fn poll_window(&mut self) -> Option<WindowRequest> {
        None
    }

    /// The pointer shape the application wants over its window now. Polled
    /// after input; the shell only touches the window when it changes.
    fn cursor_shape(&self) -> CursorShape {
        CursorShape::Default
    }

    fn on_exit(&mut self) {}

    /// Window creation or presentation failed. Called before this window is
    /// retired; applications with pending requests must report infrastructure
    /// failure rather than treating `on_exit` as user cancellation.
    fn on_host_error(&mut self, _error: &str) {}

    /// The modifier state changed. Delivered separately from the keys it
    /// modifies, because shift-clicking is a mouse event that needs to know.
    fn on_modifiers(&mut self, _modifiers: Modifiers) {}

    /// The cursor moved to a position in the buffer's pixel coordinates.
    fn on_cursor(&mut self, _x: f32, _y: f32) {}

    /// The cursor left the window, so nothing is hovered any more. Without
    /// this a highlight stays lit under a cursor that has gone.
    fn on_cursor_left(&mut self) {}

    fn on_mouse(&mut self, _button: MouseButton, _pressed: bool) {}

    /// Touchscreen contact in physical buffer pixels, timestamped on host receipt.
    /// Delivery is immediate, not frame-paced. No mouse events are synthesized
    /// here; opt into shell's TouchPointer for existing press-based controls.
    /// Focus loss, layout changes, suspension and exit cancel active contacts.
    fn on_touch(&mut self, _event: &TouchEvent) {}

    /// A file was dropped onto the window from the OS (a file-manager
    /// drag-and-drop). One call per file, in the order the platform
    /// reported them; a multi-file drop is N calls, not a batch, so the
    /// host keeps no drop state. Hover highlighting is intentionally not
    /// offered — drops either land or they do not.
    fn on_file_drop(&mut self, _path: PathBuf) {}

    /// One wheel or touchpad movement, exactly as the platform reported it:
    /// its own unit, its phase, the modifiers held, and when it arrived.
    /// Positive `y` is the wheel turning away from the user.
    ///
    /// This is the hook to implement. The two below are the same event
    /// reduced to pixels, and all three are called for every movement, so an
    /// application that feeds more than one of them into its scrolling moves
    /// twice.
    fn on_wheel(&mut self, _sample: &WheelSample) {}

    /// The system's wheel settings, when something has read them: how many
    /// lines a notch scrolls, or a page, or nothing. The plain host does not
    /// read them and never calls this, so three lines a notch is assumed;
    /// `liminalkit-native` reads them on Windows and calls this at start-up
    /// and whenever the user changes them.
    fn on_scroll_settings(&mut self, _settings: &ScrollSettings) {}

    /// Wheel or trackpad movement, in physical pixels. Positive `y` scrolls
    /// content down — the direction the wheel turns, not the direction the
    /// view moves. A line is worth the system default at the window's scale.
    /// Prefer [`PixelApp::on_wheel`].
    fn on_scroll(&mut self, _dx: f32, _dy: f32) {}

    /// Scroll with its phase and, when the platform sent lines, those lines
    /// kept separate from the pixel conversion. Prefer [`PixelApp::on_wheel`].
    fn on_scroll_event(&mut self, _event: &ScrollEvent) {}

    /// Pinch / magnify. `delta` is the platform's magnification step.
    fn on_magnify(&mut self, _phase: GesturePhase, _delta: f64) {}

    /// Whether a text input currently owns IME. The default preserves legacy
    /// applications; focused-control surfaces should override it.
    fn ime_allowed(&self) -> bool {
        true
    }

    /// Caret rectangle for the IME candidate window, in physical pixels.
    /// `None` leaves the platform's last rectangle alone.
    fn ime_cursor_area(&self) -> Option<ImeCursorArea> {
        None
    }

    /// Whether the application wants the windows closed. Checked after every
    /// tick, so an application can quit itself. In a multi-window run one
    /// vote closes everything; a window that only wants itself gone returns
    /// [`WindowRequest::Close`] from [`PixelApp::poll_window`] instead.
    fn should_exit(&self) -> bool {
        false
    }

    /// The window's system theme is `dark`. Called once at startup (if the
    /// platform reports one) and again on every change, so a screen can
    /// switch light/dark colours without polling.
    fn on_theme(&mut self, _dark: bool) {}

    /// The window's presenter is ready: how frames reach the screen, and
    /// whether clear pixels of a premultiplied frame are see-through.
    /// Called once per window, before its first frame. An application that
    /// records effects for a GPU ([`PixelApp::effects`]) starts doing so
    /// when `backend` is [`PresenterBackend::Gpu`](liminalkit_shell::PresenterBackend::Gpu).
    fn on_presenter(&mut self, _backend: liminalkit_shell::PresenterBackend, _see_through: bool) {}

    /// The effects recorded while rendering the frame just drawn, for a GPU
    /// presenter to draw under and around it; `None` when everything was
    /// painted into the buffer. Asked for after every [`PixelApp::render`].
    fn effects(&self) -> Option<&liminalkit_effects::frame::EffectFrame> {
        None
    }

    /// What the person has asked of their system, when something has read
    /// it: dark mode, the accent colour, reduced motion, reduced
    /// transparency and increased contrast. The plain host knows only light
    /// or dark and reports that through [`PixelApp::on_theme`], never
    /// through this; `liminalkit-native` reads the rest and calls this at
    /// start-up and whenever the person changes a setting.
    fn on_appearance(&mut self, _appearance: &liminalkit_shell::SystemAppearance) {}

    /// The application's semantic tree for assistive technology, or `None`
    /// for an application that has none.
    ///
    /// Asked for once when a screen reader attaches and again after every
    /// paint while one is attached, so it describes the frame that was just
    /// drawn: the same widgets, with the same bounds in physical pixels.
    /// The toolkit keeps no widget identity — that is the immediate-mode
    /// bargain — so the ids in the tree are the application's own, chosen
    /// from what a control means rather than where it sits.
    #[cfg(feature = "accessibility")]
    fn accessibility_tree(&mut self) -> Option<accesskit::TreeUpdate> {
        None
    }

    /// Assistive technology asked for an action on a node the application
    /// published, such as a click on a button.
    #[cfg(feature = "accessibility")]
    fn on_accessibility_action(&mut self, _request: accesskit::ActionRequest) {}
    #[cfg(feature = "accessibility")]
    fn on_accessibility_deactivated(&mut self) {}
}

/// A window an application wants opened or closed. See
/// [`PixelApp::poll_window`].
pub enum WindowRequest {
    /// Open a window with its own application. The new window gets its own
    /// buffer, presenter and scale; events route to it by its window id.
    Open {
        config: WindowConfig,
        app: Box<dyn PixelApp>,
    },
    /// Close the window that asked. Its application gets `on_exit`; when the
    /// last window closes, the event loop ends.
    Close,
}

impl std::fmt::Debug for WindowRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WindowRequest::Open { config, .. } => f
                .debug_struct("Open")
                .field("config", config)
                .field("app", &format_args!(".."))
                .finish(),
            WindowRequest::Close => write!(f, "Close"),
        }
    }
}

/// How the window is opened. Sizes are logical pixels.
#[derive(Debug, Clone)]
pub struct WindowConfig {
    pub title: String,
    pub width: f64,
    pub height: f64,
    pub min_width: Option<f64>,
    pub min_height: Option<f64>,
    pub resizable: bool,
    /// Windows compatibility host: use the client perimeter for diagonal
    /// resizing, with Alt+left drag also available in the client interior.
    pub corner_resize: bool,
    /// macOS: draw the titlebar transparent, so content can show through it.
    /// Ignored on every other platform.
    pub titlebar_transparent: bool,
    /// macOS: hide the title text in the titlebar. Ignored elsewhere.
    pub title_hidden: bool,
    /// macOS: let content extend under the titlebar's full-size content
    /// view, the usual companion to `titlebar_transparent`. Ignored
    /// elsewhere.
    pub fullsize_content_view: bool,
    /// Per-window startup token; concurrent requests never race global env.
    pub activation_token: Option<String>,
    /// Linux: the Wayland app_id and the X11 `WM_CLASS` general/instance
    /// name (reverse-DNS, e.g. `org.example.App`). Without it the window
    /// carries no identity, so the taskbar cannot group it with its launcher
    /// icon. Ignored on every other platform.
    pub app_id: Option<String>,
    /// The title-bar, taskbar and switcher icon. `None` leaves the platform
    /// default. Wayland and macOS take an application's icon from its
    /// desktop entry and app bundle, so there it is ignored.
    pub icon: Option<WindowIcon>,
    /// Ask the system for a window whose clear pixels show what is behind
    /// it. Needed for a system material under drawn content; it shows only
    /// with a presenter that is [see-through](liminalkit_shell::Presenter::see_through),
    /// and the default software presenter is not.
    ///
    /// On Windows such a window has no surface for the software presenter
    /// to draw into at all: set this only together with a presenter that
    /// draws through a composition swapchain (`liminalkit-gpu`). The host
    /// reports the mismatch through [`PixelApp::on_host_error`].
    pub transparent: bool,
}

/// Where a window's icon comes from.
#[derive(Debug, Clone)]
pub enum WindowIcon {
    /// Straight (non-premultiplied) RGBA8 pixels, row-major,
    /// `width * height * 4` bytes. Used on X11 and Windows; the window
    /// manager scales it to each slot it draws.
    Rgba {
        rgba: Vec<u8>,
        width: u32,
        height: u32,
    },
    /// Windows: an icon resource compiled into the executable, by ordinal
    /// (1 is the one Explorer shows). Loaded at the small and large icon
    /// sizes for the window's scale factor, so Windows picks the matching
    /// image from the group instead of stretching one. Ignored elsewhere.
    WindowsResource(u16),
}

impl WindowConfig {
    pub fn new(title: &str, width: f64, height: f64) -> WindowConfig {
        WindowConfig {
            title: title.to_owned(),
            width,
            height,
            min_width: None,
            min_height: None,
            resizable: true,
            corner_resize: false,
            titlebar_transparent: false,
            title_hidden: false,
            fullsize_content_view: false,
            activation_token: None,
            app_id: None,
            icon: None,
            transparent: false,
        }
    }

    pub fn icon(mut self, icon: WindowIcon) -> WindowConfig {
        self.icon = Some(icon);
        self
    }

    /// See [`WindowConfig::transparent`].
    pub fn transparent(mut self, transparent: bool) -> WindowConfig {
        self.transparent = transparent;
        self
    }

    pub fn min_size(mut self, width: f64, height: f64) -> WindowConfig {
        self.min_width = Some(width);
        self.min_height = Some(height);
        self
    }

    /// Enable TemplarOS-style corner selection on the Windows client band.
    pub fn corner_resize(mut self) -> Self {
        self.corner_resize = true;
        self
    }
}

/// IME composition, as the application sees it: a dependency-free mirror of
/// `winit::event::Ime`, so tests never need a window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImeEvent {
    /// The input method attached; expect `Preedit`/`Commit` to follow.
    Enabled,
    /// In-progress composition and an optional byte-indexed cursor range.
    /// An empty string clears the composition.
    Preedit(String, Option<(usize, usize)>),
    /// Finished text to insert into the focused field.
    Commit(String),
    /// The input method detached; drop any pending composition.
    Disabled,
}

/// Presenter created once for a single-window run.
pub type SurfacePresenterFactory =
    Box<dyn FnOnce(SurfaceTarget) -> Result<Box<dyn Presenter>, PresentError>>;

/// Presenter created separately for each window, including windows opened later.
pub type MultiSurfacePresenterFactory =
    Box<dyn Fn(SurfaceTarget) -> Result<Box<dyn Presenter>, PresentError>>;

/// The pixel reduction of a sample, for [`PixelApp::on_scroll`] and
/// [`PixelApp::on_scroll_event`]. A line is worth the default at `scale`, so
/// a notch covers the same distance on screen at any display scale.
pub fn scroll_event(sample: &WheelSample, scale: Scale) -> ScrollEvent {
    let settings = ScrollSettings::default();
    let line = settings.default_line_px(f64::from(scale.0));
    // No page to speak of here; the default setting never asks for one.
    let (dx, dy) = sample.pixels(&settings, (line, line), (0.0, 0.0));
    let lines = sample.notches();
    ScrollEvent {
        pixel_dx: dx as f32,
        pixel_dy: dy as f32,
        line_dx: lines.map(|(x, _)| x as f32),
        line_dy: lines.map(|(_, y)| y as f32),
        phase: sample.phase,
    }
}
