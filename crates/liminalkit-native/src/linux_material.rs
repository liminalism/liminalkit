//! System materials on Linux: compositor blur behind the window, and the
//! person's appearance settings from the XDG desktop portal. EXPERIMENTAL,
//! and untested on a compositor: this code has been compiled and its pure
//! parts unit-tested, but never run against KWin or any other compositor
//! that blurs.
//!
//! # Blur
//!
//! A Linux compositor offers one material, blur, behind a region of a
//! window: no choice of material, no tint, no corner radius. So every
//! [`NativeMaterial`] other than `None` is the same blur, a region's radius
//! is ignored, and [`MaterialSupport::glass`] and
//! [`MaterialSupport::frame`] are `false`. [`Backend::set_backdrop`] blurs
//! behind the whole window; [`Backend::set_regions`] blurs behind the union
//! of the regions' rectangles. [`Backend::set_frame`] does nothing: the
//! title bar belongs to the window manager or to winit's own decorations.
//!
//! On Wayland, on the display winit already opened (one `wl_display`,
//! this crate's own event queue on it):
//!
//! - `ext-background-effect-v1` (staging in wayland-protocols; the binding
//!   is in the `wayland-protocols` crate 0.32.13, feature `staging`). Its
//!   manager says in a `capabilities` event whether blur is available, and
//!   `set_blur_region` takes a `wl_region` in surface-local (logical)
//!   coordinates, clipped by the compositor to the surface; a null region
//!   removes the blur. Used when the compositor advertises it with the blur
//!   capability.
//! - `org_kde_kwin_blur` (KDE Plasma; binding in `wayland-protocols-plasma`
//!   0.3.12) otherwise. Its XML carries no description; what is done here
//!   (create on the surface, `set_region`, `commit`; `unset` to remove) is
//!   how KDE's own KWindowEffects uses it.
//!
//! Both are double-buffered: the change shows with the surface's next
//! commit, which the presenter makes when it presents the frame during
//! which the change was made (the host calls this backend after the
//! application's render and before the present).
//!
//! On X11, `_KDE_NET_WM_BLUR_BEHIND_REGION` on the window: CARDINAL,
//! format 32, x, y, width, height per rectangle in device pixels; an empty
//! property for the whole window (KWindowEffects writes an empty property
//! for an empty region); deleted for none. Set on an X connection of this
//! crate's own, opened on `$DISPLAY` as winit's is, since the property
//! belongs to the window id and not to a connection. Whether the
//! compositor blurs is decided the way KWindowEffects decides it: a
//! compositing manager owns `_NET_WM_CM_S<screen>`, and the atom is among
//! the root window's properties.
//!
//! # Appearance
//!
//! With the `portal` feature, [`Backend::take_appearance`] reads
//! `org.freedesktop.portal.Settings` on the session bus
//! (`org.freedesktop.portal.Desktop`, `/org/freedesktop/portal/desktop`),
//! namespace `org.freedesktop.appearance`
//! (<https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html>):
//! `color-scheme` (u: 1 is dark), `accent-color` ((ddd), sRGB 0 to 1, out
//! of range is no accent), `contrast` (u: 1 is higher contrast) and
//! `reduced-motion` (u: 1 is reduced); unknown values are "no preference".
//! The portal has no transparency setting, so `reduce_transparency` is
//! `false`. The settings are read once at attach (`ReadAll`, a blocking
//! D-Bus call) and the appearance is handed out on the next frame; after
//! that, `SettingChanged` signals for the namespace are collected without
//! blocking, each frame, and a changed appearance is handed out once.
//!
//! zbus runs its connection's executor on a thread of its own (its
//! blocking API is built on that); this crate adds no thread.
//!
//! # Invariants the unsafe code relies on
//!
//! - The `wl_display` and `wl_surface` pointers come from winit's raw
//!   handles for a window that is alive at attach; the surface is only
//!   named in requests made from [`Backend::set_backdrop`] and
//!   [`Backend::set_regions`], which the host calls while rendering a frame
//!   of that window, so while it exists.
//! - Dropping the backend sends requests on, and releases an event queue
//!   of, winit's display connection, so it must happen while that
//!   connection is open: the host detaches the materials in `on_exit`.
//!   When the windowing host calls `on_exit` only after its event loop has
//!   been dropped (it does for windows still open when the loop ends), the
//!   connection is already closed, and that is not safe; see the crate's
//!   notes on this.

use liminalkit_raster::Rect;
use liminalkit_shell::SystemAppearance;
use winit::raw_window_handle::{
    HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
};
use winit::window::Window;

use crate::material::{FrameStyle, MaterialSupport, NativeMaterial, Region};

/// What should have blur behind it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Wanted {
    Nothing,
    /// The whole window.
    Whole,
    /// These rectangles, device pixels from the window content's top-left.
    Rects(Vec<Rect>),
}

/// What to blur for a whole-window backdrop of `whole` and these regions:
/// the whole window covers any region.
pub(crate) fn wanted(whole: bool, regions: &[Region]) -> Wanted {
    if whole {
        return Wanted::Whole;
    }
    let rects: Vec<Rect> = regions
        .iter()
        .map(|region| region.rect)
        .filter(|rect| !rect.is_empty())
        .collect();
    if rects.is_empty() {
        Wanted::Nothing
    } else {
        Wanted::Rects(rects)
    }
}

/// A device-pixel rectangle in logical (surface-local) pixels, as
/// `(x, y, width, height)`, grown outwards to whole pixels so that the blur
/// covers at least the rectangle.
pub(crate) fn logical(rect: Rect, scale: f64) -> (i32, i32, i32, i32) {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let left = (f64::from(rect.x) / scale).floor();
    let top = (f64::from(rect.y) / scale).floor();
    let right = (f64::from(rect.x + rect.w) / scale).ceil();
    let bottom = (f64::from(rect.y + rect.h) / scale).ceil();
    (
        left as i32,
        top as i32,
        (right - left) as i32,
        (bottom - top) as i32,
    )
}

/// The X11 property's values for `rects`: x, y, width, height each, cut to
/// the window (a CARDINAL cannot be negative), empty rectangles left out.
pub(crate) fn cardinals(rects: &[Rect]) -> Vec<u32> {
    let mut values = Vec::with_capacity(rects.len() * 4);
    for rect in rects {
        let left = rect.x.max(0);
        let top = rect.y.max(0);
        let right = rect.x.saturating_add(rect.w);
        let bottom = rect.y.saturating_add(rect.h);
        if right <= left || bottom <= top {
            continue;
        }
        values.extend([left, top, right - left, bottom - top].map(|value| value as u32));
    }
    values
}

/// The portal's appearance settings as read.
#[cfg(any(feature = "portal", test))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct PortalSettings {
    color_scheme: u32,
    accent: Option<[f64; 3]>,
    contrast: u32,
    reduced_motion: u32,
}

#[cfg(any(feature = "portal", test))]
impl PortalSettings {
    /// The appearance these settings ask for.
    pub(crate) fn appearance(&self) -> SystemAppearance {
        SystemAppearance {
            dark: self.color_scheme == 1,
            accent: self.accent.and_then(accent_colour),
            reduce_motion: self.reduced_motion == 1,
            // The portal has no such setting.
            reduce_transparency: false,
            high_contrast: self.contrast == 1,
        }
    }
}

/// An accent colour from the portal's sRGB triple, if every channel is in
/// range; one that is not means "no accent".
#[cfg(any(feature = "portal", test))]
fn accent_colour(rgb: [f64; 3]) -> Option<liminalkit_effects::geom::Argb> {
    if !rgb.iter().all(|channel| (0.0..=1.0).contains(channel)) {
        return None;
    }
    let [red, green, blue] = rgb.map(|channel| channel as f32);
    Some(liminalkit_effects::geom::Argb::from_f32([
        red, green, blue, 1.0,
    ]))
}

/// The connection between one window and the system's materials.
pub(crate) struct Backend {
    blur: Option<Blur>,
    #[cfg(feature = "portal")]
    portal: Option<portal::Portal>,
    whole: bool,
    regions: Vec<Region>,
    scale: f64,
}

enum Blur {
    Wayland(wayland::Blur),
    X11(x11::Blur),
}

impl Blur {
    fn connect(window: &Window) -> Result<Blur, String> {
        let display = window
            .display_handle()
            .map_err(|error| error.to_string())?
            .as_raw();
        let handle = window
            .window_handle()
            .map_err(|error| error.to_string())?
            .as_raw();
        match (display, handle) {
            (RawDisplayHandle::Wayland(display), RawWindowHandle::Wayland(surface)) => {
                // SAFETY: winit's handles to its own display and to the
                // surface of a window that is alive for this call; the
                // backend's use of them later is bounded as the module
                // invariants say.
                unsafe {
                    wayland::Blur::connect(display.display.as_ptr(), surface.surface.as_ptr())
                }
                .map(Blur::Wayland)
            }
            (_, RawWindowHandle::Xlib(window)) => u32::try_from(window.window)
                .map_err(|_| "an X window id above 32 bits".to_owned())
                .and_then(x11::Blur::connect)
                .map(Blur::X11),
            (_, RawWindowHandle::Xcb(window)) => {
                x11::Blur::connect(window.window.get()).map(Blur::X11)
            }
            _ => Err("the window is neither a Wayland nor an X11 window".to_owned()),
        }
    }

    fn available(&self) -> bool {
        match self {
            Blur::Wayland(blur) => blur.available(),
            Blur::X11(blur) => blur.available(),
        }
    }

    fn apply(&mut self, wanted: &Wanted, scale: f64) {
        match self {
            Blur::Wayland(blur) => blur.apply(wanted, scale),
            Blur::X11(blur) => blur.apply(wanted),
        }
    }
}

impl Backend {
    /// Connect to `window`: its compositor's blur, and the portal. Either
    /// is enough; with neither there is nothing to do.
    pub(crate) fn attach(window: &Window) -> Result<Backend, String> {
        let blur = Blur::connect(window);
        #[cfg(feature = "portal")]
        let portal = portal::Portal::connect();
        #[cfg(feature = "portal")]
        if let (Err(blur), Err(portal)) = (&blur, &portal) {
            return Err(format!("{blur}; {portal}"));
        }
        #[cfg(not(feature = "portal"))]
        if let Err(blur) = &blur {
            return Err(blur.clone());
        }
        Ok(Backend {
            blur: blur.ok(),
            #[cfg(feature = "portal")]
            portal: portal.ok(),
            whole: false,
            regions: Vec::new(),
            scale: 1.0,
        })
    }

    /// What this system provides.
    pub(crate) fn support(&self) -> MaterialSupport {
        let blur = self.blur.as_ref().is_some_and(Blur::available);
        MaterialSupport {
            backdrop: blur,
            regions: blur,
            glass: false,
            frame: false,
        }
    }

    fn apply(&mut self) {
        let wanted = wanted(self.whole, &self.regions);
        if let Some(blur) = &mut self.blur {
            blur.apply(&wanted, self.scale);
        }
    }

    /// Blur behind the whole window, for any material but `None`.
    pub(crate) fn set_backdrop(&mut self, material: NativeMaterial) {
        self.whole = material != NativeMaterial::None;
        self.apply();
    }

    /// The window frame is not this backend's to style.
    pub(crate) fn set_frame(&mut self, _style: &FrameStyle) {}

    /// Blur behind the union of the regions' rectangles; their material
    /// and radius are not something the compositor can be told.
    pub(crate) fn set_regions(&mut self, regions: &[Region], scale: f64) {
        self.regions.clear();
        self.regions.extend_from_slice(regions);
        self.scale = scale;
        self.apply();
    }

    /// The presenter does, or does not, write premultiplied alpha. Nothing
    /// here depends on it: the system composites the material under
    /// whatever the frame leaves clear.
    pub(crate) fn set_premultiplied(&mut self, _premultiplied: bool) {}

    /// The system's appearance, if it has been read since this was last
    /// asked. Called every frame, so it also catches up with the
    /// compositor's news.
    pub(crate) fn take_appearance(&mut self) -> Option<SystemAppearance> {
        if let Some(Blur::Wayland(blur)) = &mut self.blur {
            if blur.dispatch() {
                // The compositor's capabilities changed: say it again.
                self.apply();
            }
        }
        #[cfg(feature = "portal")]
        return self.portal.as_mut()?.take();
        #[cfg(not(feature = "portal"))]
        None
    }
}

mod wayland {
    //! Blur through `ext-background-effect-v1` or `org_kde_kwin_blur`.

    use std::ffi::c_void;

    use wayland_client::backend::{Backend as WaylandBackend, ObjectId};
    use wayland_client::globals::{registry_queue_init, GlobalListContents};
    use wayland_client::protocol::wl_compositor::WlCompositor;
    use wayland_client::protocol::wl_region::WlRegion;
    use wayland_client::protocol::wl_registry::{self, WlRegistry};
    use wayland_client::protocol::wl_surface::WlSurface;
    use wayland_client::{
        delegate_noop, Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum,
    };
    use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_manager_v1::{
        self as manager, ExtBackgroundEffectManagerV1,
    };
    use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1;
    use wayland_protocols_plasma::blur::client::org_kde_kwin_blur::OrgKdeKwinBlur;
    use wayland_protocols_plasma::blur::client::org_kde_kwin_blur_manager::OrgKdeKwinBlurManager;

    use super::{logical, Wanted};

    /// What the compositor has said, on this crate's queue.
    #[derive(Default)]
    pub(super) struct State {
        /// The background-effect manager can blur.
        ext_blur: bool,
    }

    impl Dispatch<WlRegistry, GlobalListContents> for State {
        fn event(
            _: &mut State,
            _: &WlRegistry,
            _: wl_registry::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<State>,
        ) {
            // Globals that come and go after attach are not followed.
        }
    }

    impl Dispatch<ExtBackgroundEffectManagerV1, ()> for State {
        fn event(
            state: &mut State,
            _: &ExtBackgroundEffectManagerV1,
            event: manager::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<State>,
        ) {
            let manager::Event::Capabilities { flags } = event else {
                return;
            };
            state.ext_blur = match flags {
                WEnum::Value(flags) => flags.contains(manager::Capability::Blur),
                WEnum::Unknown(bits) => bits & 1 != 0,
            };
        }
    }

    delegate_noop!(State: ignore WlCompositor);
    delegate_noop!(State: ignore WlRegion);
    delegate_noop!(State: ignore ExtBackgroundEffectSurfaceV1);
    delegate_noop!(State: ignore OrgKdeKwinBlurManager);
    delegate_noop!(State: ignore OrgKdeKwinBlur);

    /// Which protocol carries the blur now.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Route {
        Ext,
        Kde,
        Neither,
    }

    pub(super) struct Blur {
        connection: Connection,
        queue: EventQueue<State>,
        state: State,
        surface: WlSurface,
        compositor: WlCompositor,
        ext: Option<ExtBackgroundEffectManagerV1>,
        kde: Option<OrgKdeKwinBlurManager>,
        ext_surface: Option<ExtBackgroundEffectSurfaceV1>,
        kde_blur: Option<OrgKdeKwinBlur>,
        /// What the compositor's capabilities were when last applied.
        route: Route,
    }

    impl Blur {
        /// # Safety
        ///
        /// `display` is winit's `wl_display` and `surface` a `wl_surface`
        /// on it, both alive now; see the module invariants for later.
        pub(super) unsafe fn connect(
            display: *mut c_void,
            surface: *mut c_void,
        ) -> Result<Blur, String> {
            // SAFETY: a live wl_display (the caller's promise); the backend
            // does not take ownership of it and never disconnects it.
            let backend = unsafe { WaylandBackend::from_foreign_display(display.cast()) };
            let connection = Connection::from_backend(backend);
            // SAFETY: a live wl_proxy (the caller's promise); `from_ptr`
            // checks its interface is wl_surface.
            let id = unsafe { ObjectId::from_ptr(WlSurface::interface(), surface.cast()) }
                .map_err(|_| "the window's surface is not a wl_surface".to_owned())?;
            let surface = WlSurface::from_id(&connection, id)
                .map_err(|_| "the window's surface is not usable".to_owned())?;
            let (globals, mut queue) =
                registry_queue_init::<State>(&connection).map_err(|error| error.to_string())?;
            let handle = queue.handle();
            let ext: Option<ExtBackgroundEffectManagerV1> = globals.bind(&handle, 1..=1, ()).ok();
            let kde: Option<OrgKdeKwinBlurManager> = globals.bind(&handle, 1..=1, ()).ok();
            if ext.is_none() && kde.is_none() {
                return Err("the compositor offers no blur protocol".to_owned());
            }
            // Version 1 has `create_region`, all that is used.
            let compositor: WlCompositor = globals
                .bind(&handle, 1..=1, ())
                .map_err(|error| format!("wl_compositor: {error}"))?;
            let mut state = State::default();
            if ext.is_some() {
                // The manager sends its capabilities when it is bound.
                queue
                    .roundtrip(&mut state)
                    .map_err(|error| error.to_string())?;
            }
            Ok(Blur {
                connection,
                queue,
                state,
                surface,
                compositor,
                ext,
                kde,
                ext_surface: None,
                kde_blur: None,
                route: Route::Neither,
            })
        }

        fn route(&self) -> Route {
            if self.ext.is_some() && self.state.ext_blur {
                Route::Ext
            } else if self.kde.is_some() {
                Route::Kde
            } else {
                Route::Neither
            }
        }

        pub(super) fn available(&self) -> bool {
            self.route() != Route::Neither
        }

        /// Handle what the compositor has sent since last asked, without
        /// waiting. Whether which protocol to use has changed.
        pub(super) fn dispatch(&mut self) -> bool {
            let _ = self.queue.dispatch_pending(&mut self.state);
            self.route() != self.route
        }

        /// A region of `wanted`, in surface-local pixels; `None` for none.
        fn region(&self, wanted: &Wanted, scale: f64) -> Option<WlRegion> {
            let rects = match wanted {
                Wanted::Nothing => return None,
                // Clipped to the surface by the compositor.
                Wanted::Whole => vec![(0, 0, i32::MAX, i32::MAX)],
                Wanted::Rects(rects) => rects.iter().map(|rect| logical(*rect, scale)).collect(),
            };
            let region = self.compositor.create_region(&self.queue.handle(), ());
            for (x, y, width, height) in rects {
                region.add(x, y, width, height);
            }
            Some(region)
        }

        pub(super) fn apply(&mut self, wanted: &Wanted, scale: f64) {
            let route = self.route();
            let region = self.region(wanted, scale);
            if route != Route::Ext {
                self.clear_ext();
            }
            if route != Route::Kde {
                self.clear_kde();
            }
            match route {
                Route::Ext => self.apply_ext(region.as_ref()),
                Route::Kde => self.apply_kde(region.as_ref()),
                Route::Neither => {}
            }
            // Both protocols copy the region; it is not needed after.
            if let Some(region) = region {
                region.destroy();
            }
            self.route = route;
            let _ = self.connection.flush();
        }

        fn apply_ext(&mut self, region: Option<&WlRegion>) {
            let Some(manager) = &self.ext else {
                return;
            };
            let handle = self.queue.handle();
            let effect = self
                .ext_surface
                .get_or_insert_with(|| manager.get_background_effect(&self.surface, &handle, ()));
            effect.set_blur_region(region);
        }

        fn clear_ext(&mut self) {
            if let Some(effect) = self.ext_surface.take() {
                // "The effect regions will be removed on the next commit."
                effect.destroy();
            }
        }

        fn apply_kde(&mut self, region: Option<&WlRegion>) {
            let Some(manager) = &self.kde else {
                return;
            };
            let Some(region) = region else {
                self.clear_kde();
                return;
            };
            let handle = self.queue.handle();
            let blur = self
                .kde_blur
                .get_or_insert_with(|| manager.create(&self.surface, &handle, ()));
            blur.set_region(Some(region));
            blur.commit();
        }

        fn clear_kde(&mut self) {
            let Some(blur) = self.kde_blur.take() else {
                return;
            };
            if let Some(manager) = &self.kde {
                manager.unset(&self.surface);
            }
            blur.release();
        }
    }

    impl Drop for Blur {
        /// Let go of this crate's objects. Nothing here names the surface,
        /// which may already be gone: an effect object whose surface was
        /// destroyed is inert and can still be destroyed.
        fn drop(&mut self) {
            if let Some(effect) = self.ext_surface.take() {
                effect.destroy();
            }
            if let Some(blur) = self.kde_blur.take() {
                blur.release();
            }
            if let Some(manager) = self.ext.take() {
                manager.destroy();
            }
            let _ = self.connection.flush();
        }
    }
}

mod x11 {
    //! Blur through the KDE window property.

    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode};
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    use super::{cardinals, Wanted};

    const BLUR_PROPERTY: &[u8] = b"_KDE_NET_WM_BLUR_BEHIND_REGION";

    pub(super) struct Blur {
        connection: RustConnection,
        window: u32,
        atom: u32,
        available: bool,
        /// The property is on the window.
        set: bool,
    }

    impl Blur {
        pub(super) fn connect(window: u32) -> Result<Blur, String> {
            let (connection, screen) = x11rb::connect(None).map_err(|error| error.to_string())?;
            let atom = intern(&connection, BLUR_PROPERTY)?;
            let available = announced(&connection, screen, atom);
            Ok(Blur {
                connection,
                window,
                atom,
                available,
                set: false,
            })
        }

        pub(super) fn available(&self) -> bool {
            self.available
        }

        pub(super) fn apply(&mut self, wanted: &Wanted) {
            let values = match wanted {
                Wanted::Nothing => {
                    self.remove();
                    return;
                }
                Wanted::Whole => Vec::new(),
                Wanted::Rects(rects) => cardinals(rects),
            };
            let changed = self.connection.change_property32(
                PropMode::REPLACE,
                self.window,
                self.atom,
                AtomEnum::CARDINAL,
                &values,
            );
            self.set = changed.is_ok();
            let _ = self.connection.flush();
        }

        fn remove(&mut self) {
            if !std::mem::take(&mut self.set) {
                return;
            }
            let _ = self.connection.delete_property(self.window, self.atom);
            let _ = self.connection.flush();
        }
    }

    impl Drop for Blur {
        fn drop(&mut self) {
            // A window that is already gone makes this an error reply on
            // this crate's own connection, which nobody reads.
            self.remove();
        }
    }

    fn intern(connection: &RustConnection, name: &[u8]) -> Result<u32, String> {
        let reply = connection
            .intern_atom(false, name)
            .map_err(|error| error.to_string())?
            .reply()
            .map_err(|error| error.to_string())?;
        Ok(reply.atom)
    }

    /// Whether a compositing manager runs and has announced the blur
    /// property on the root window, as KWin's blur effect does.
    fn announced(connection: &RustConnection, screen: usize, atom: u32) -> bool {
        let Some(root) = connection.setup().roots.get(screen).map(|root| root.root) else {
            return false;
        };
        let Ok(selection) = intern(connection, format!("_NET_WM_CM_S{screen}").as_bytes()) else {
            return false;
        };
        let owner = connection
            .get_selection_owner(selection)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map_or(0, |reply| reply.owner);
        if owner == 0 {
            return false;
        }
        connection
            .list_properties(root)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|reply| reply.atoms.contains(&atom))
    }
}

#[cfg(feature = "portal")]
mod portal {
    //! The XDG desktop portal's appearance settings.

    use std::collections::HashMap;

    use futures_lite::{future, StreamExt};
    use liminalkit_shell::SystemAppearance;
    use zbus::zvariant::{OwnedValue, Value};

    use super::PortalSettings;

    const DESTINATION: &str = "org.freedesktop.portal.Desktop";
    const PATH: &str = "/org/freedesktop/portal/desktop";
    const INTERFACE: &str = "org.freedesktop.portal.Settings";
    const NAMESPACE: &str = "org.freedesktop.appearance";

    impl PortalSettings {
        /// Take in one setting of the namespace; keys and values this does
        /// not know are left alone.
        fn set(&mut self, key: &str, value: &Value<'_>) {
            // A value can arrive wrapped in a variant once more.
            if let Value::Value(inner) = value {
                return self.set(key, inner);
            }
            match key {
                "color-scheme" => self.color_scheme = u32::try_from(value).unwrap_or(0),
                "contrast" => self.contrast = u32::try_from(value).unwrap_or(0),
                "reduced-motion" => self.reduced_motion = u32::try_from(value).unwrap_or(0),
                "accent-color" => {
                    self.accent = <(f64, f64, f64)>::try_from(value)
                        .ok()
                        .map(|(red, green, blue)| [red, green, blue]);
                }
                _ => {}
            }
        }
    }

    pub(super) struct Portal {
        _proxy: zbus::blocking::Proxy<'static>,
        changes: zbus::proxy::SignalStream<'static>,
        settings: PortalSettings,
        /// Read or changed since last handed out.
        fresh: bool,
    }

    impl Portal {
        pub(super) fn connect() -> Result<Portal, String> {
            Portal::try_connect().map_err(|error| format!("XDG desktop portal: {error}"))
        }

        fn try_connect() -> zbus::Result<Portal> {
            let connection = zbus::blocking::Connection::session()?;
            let proxy =
                zbus::blocking::proxy::Builder::<zbus::blocking::Proxy<'static>>::new(&connection)
                    .destination(DESTINATION)?
                    .path(PATH)?
                    .interface(INTERFACE)?
                    .cache_properties(zbus::proxy::CacheProperties::No)
                    .build()?;
            // Listen before reading, so that a change between the two is
            // not lost.
            let changes = future::block_on(
                proxy
                    .inner()
                    .receive_signal_with_args("SettingChanged", &[(0, NAMESPACE)]),
            )?;
            let all: HashMap<String, HashMap<String, OwnedValue>> =
                proxy.call("ReadAll", &(vec![NAMESPACE],))?;
            let mut settings = PortalSettings::default();
            for (key, value) in all.get(NAMESPACE).into_iter().flatten() {
                settings.set(key, value);
            }
            Ok(Portal {
                _proxy: proxy,
                changes,
                settings,
                fresh: true,
            })
        }

        /// The appearance, if it was read or changed since last asked.
        /// Never waits.
        pub(super) fn take(&mut self) -> Option<SystemAppearance> {
            while let Some(Some(message)) = future::block_on(future::poll_once(self.changes.next()))
            {
                let body = message.body();
                let Ok((_, key, value)) = body.deserialize::<(String, String, OwnedValue)>() else {
                    continue;
                };
                self.settings.set(&key, &value);
                self.fresh = true;
            }
            std::mem::take(&mut self.fresh).then(|| self.settings.appearance())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use liminalkit_effects::geom::Argb;

    fn region(id: u32, rect: Rect) -> Region {
        Region {
            id,
            rect,
            material: NativeMaterial::Sidebar,
            radius: 8.0,
        }
    }

    #[test]
    fn a_backdrop_covers_the_regions_and_no_regions_is_nothing() {
        let regions = [
            region(1, Rect::new(0, 0, 200, 600)),
            region(2, Rect::new(0, 0, 0, 10)),
        ];
        assert_eq!(wanted(true, &regions), Wanted::Whole);
        assert_eq!(
            wanted(false, &regions),
            Wanted::Rects(vec![Rect::new(0, 0, 200, 600)])
        );
        assert_eq!(wanted(false, &regions[1..]), Wanted::Nothing);
        assert_eq!(wanted(false, &[]), Wanted::Nothing);
    }

    #[test]
    fn a_region_in_logical_pixels_covers_at_least_the_device_pixels() {
        assert_eq!(logical(Rect::new(0, 0, 200, 100), 2.0), (0, 0, 100, 50));
        assert_eq!(logical(Rect::new(3, 3, 3, 3), 2.0), (1, 1, 2, 2));
        assert_eq!(logical(Rect::new(10, 20, 30, 40), 1.0), (10, 20, 30, 40));
        assert_eq!(logical(Rect::new(15, 0, 15, 15), 1.5), (10, 0, 10, 10));
        assert_eq!(logical(Rect::new(10, 10, 10, 10), 0.0), (10, 10, 10, 10));
    }

    #[test]
    fn the_x11_property_is_four_cardinals_a_rectangle_inside_the_window() {
        let rects = [
            Rect::new(0, 0, 200, 600),
            Rect::new(-10, 5, 30, 10),
            Rect::new(-50, 0, 20, 20),
        ];
        assert_eq!(cardinals(&rects), vec![0, 0, 200, 600, 0, 5, 20, 10]);
        assert!(cardinals(&[]).is_empty());
    }

    #[test]
    fn the_portals_settings_become_an_appearance() {
        assert_eq!(
            PortalSettings::default().appearance(),
            SystemAppearance::default()
        );
        let settings = PortalSettings {
            color_scheme: 1,
            accent: Some([1.0, 0.5, 0.0]),
            contrast: 1,
            reduced_motion: 1,
        };
        let appearance = settings.appearance();
        assert!(appearance.dark && appearance.high_contrast && appearance.reduce_motion);
        assert!(!appearance.reduce_transparency);
        assert_eq!(appearance.accent, Some(Argb(0xFFFF_8000)));
        // "Prefer light" and unknown values are no preference for dark.
        for scheme in [2, 7] {
            let light = PortalSettings {
                color_scheme: scheme,
                ..settings
            };
            assert!(!light.appearance().dark);
        }
        let unset = PortalSettings {
            accent: Some([1.2, 0.0, 0.0]),
            ..settings
        };
        assert_eq!(unset.appearance().accent, None);
    }
}
