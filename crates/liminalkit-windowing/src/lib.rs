//! liminalkit-windowing: windows at every level of a liminalkit application.
//!
//! - [`host`]: the OS window host — the event loop, [`PixelApp`], and the
//!   desktop runners for one window or several.
//! - `present`: the native softbuffer presenter; the generic Presenter seam
//!   stays in `liminalkit-shell`, so UI/compositor users do not import winit.
//! - [`panes`]: tiled in-app panes with draggable dividers.
//! - [`windows`]: floating in-app windows that move, resize, raise and close.
//! - `cursors`: pointer images the compatibility host uses for grab hands on Windows.
//!
//! The in-app pieces are caller-owned state, like the rest of the toolkit's
//! immediate-mode widgets: the application keeps a [`Panes`] or [`Windows`]
//! as an ordinary field, calls `update` once a frame **before drawing** (so a
//! grabbed divider or title bar claims its press ahead of the content
//! underneath), then draws each pane or window from the rects it reports.
//!
//! The host moved here from `liminalkit-shell`; the panes and the floating
//! windows are new. Provenance of the host: `pos-client-ui::shell`
//! (restaurant-pos), see `ATTRIBUTION.md`.

#[cfg(any(feature = "winit-host", all(windows, feature = "win32-host")))]
pub mod cursors;
#[cfg(feature = "winit-host")]
pub mod host;
#[cfg(not(feature = "winit-host"))]
pub mod host {
    //! Shared application types and the selected native runners.
    pub use crate::host_api::*;
    #[cfg(all(windows, feature = "win32-host"))]
    pub use crate::win32::{
        run_app, run_app_with_surface_presenter, run_window_service, run_windows,
        run_windows_with_surface_presenter,
    };
    pub use liminalkit_shell::scroll::host_time;
}
mod host_api;
pub mod panes;
#[cfg(feature = "software-presenter")]
pub mod present;
mod surface_target;
#[cfg(all(windows, feature = "win32-host"))]
#[allow(unsafe_code)]
pub mod win32;
pub use surface_target::{SurfaceTarget, WindowHandles};
pub mod windows;
pub use liminalkit_shell::resize;
#[cfg(feature = "software-presenter")]
pub use present::SoftbufferPresenter;

#[cfg(any(feature = "winit-host", all(windows, feature = "win32-host")))]
pub use host::{
    run_app, run_app_with_surface_presenter, run_window_service, run_windows,
    run_windows_with_surface_presenter,
};
#[cfg(feature = "winit-host")]
pub use host::{
    run_app_with_presenter, run_windows_with_presenter, MultiPresenterFactory, PresenterFactory,
};
pub use host_api::{
    CursorShape, FrameInfo, GesturePhase, ImeCursorArea, ImeEvent, KeyEvent,
    MultiSurfacePresenterFactory, PixelApp, ScrollEvent, ScrollSettings, SurfacePresenterFactory,
    Wake, Waker, WheelSample, WindowConfig, WindowIcon, WindowRequest,
};
pub use panes::{PaneId, PaneMetrics, Panes, Side};
pub use windows::{WindowId, WindowMetrics, Windows};
