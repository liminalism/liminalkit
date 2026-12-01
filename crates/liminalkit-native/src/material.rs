//! Materials the operating system draws: the window's own backdrop, and
//! regions of it. EXPERIMENTAL.
//!
//! A drawn surface can only imitate what is behind a window; the system can
//! show it. [`NativeMaterials`] asks the system for its materials where it
//! has them — Mica and Acrylic on Windows 11, vibrancy and Liquid Glass on
//! macOS, compositor blur on Linux — at rectangles the application's layout
//! chose, the way [`NativeControls`](crate::NativeControls) does for
//! controls.
//!
//! # What is asked, and what is got
//!
//! * [`NativeMaterials::set_backdrop`]: a material behind the whole window.
//! * [`NativeMaterials::set_frame`]: the window frame's own look: dark
//!   title bar, corner rounding, border and caption colours.
//! * [`NativeMaterials::region`]: a material behind one rectangle, placed
//!   every frame it is wanted.
//!
//! [`NativeMaterials::support`] says which of these the running system
//! provides. Anything it does not provide is simply not drawn by the
//! system, and the application draws its own: a
//! `liminalkit_effects::material::SurfaceMaterial` that asks for a native
//! material still carries its drawn form.
//!
//! # Showing through
//!
//! A system material lies *behind* the application's frame, so it shows
//! only where the frame is clear: the window must be created
//! [transparent](liminalkit_windowing::WindowConfig::transparent) and
//! presented by a presenter that is
//! [see-through](liminalkit_shell::Presenter::see_through). The frame's
//! look ([`FrameStyle`]) needs neither.
//!
//! # Platforms
//!
//! | Platform | Backdrop | Regions | Frame |
//! |---|---|---|---|
//! | Windows 11 | Mica, Acrylic, tabbed Mica | no (one backdrop a window) | yes |
//! | macOS | `NSVisualEffectView` | `NSVisualEffectView`; Liquid Glass on 26 | title bar only |
//! | Linux | compositor blur behind the window | blur regions | no |
//!
//! Each column is "where the system has it": [`MaterialSupport`] is the
//! truth for the running one.

use std::cell::RefCell;

use liminalkit_effects::geom::Argb;
use liminalkit_raster::Rect;
use liminalkit_shell::SystemAppearance;
use liminalkit_windowing::WindowHandles;

pub use liminalkit_effects::material::NativeMaterial;

#[cfg(target_os = "linux")]
use crate::linux_material as os;
#[cfg(target_os = "macos")]
use crate::mac_material as os;
#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
use crate::no_material as os;
#[cfg(target_os = "windows")]
use crate::win_material as os;

/// How the corners of the window frame are rounded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrameCorners {
    /// As the system chooses.
    #[default]
    Default,
    /// Square.
    Square,
    /// Rounded.
    Round,
    /// Rounded, with a small radius.
    RoundSmall,
}

/// The look of the window's frame: the parts the system draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameStyle {
    /// A dark or light title bar; `None` leaves it to the system.
    pub dark: Option<bool>,
    /// How the frame's corners are rounded.
    pub corners: FrameCorners,
    /// The colour of the frame's border; `None` is the system's.
    pub border: Option<Argb>,
    /// The colour of the title bar; `None` is the system's.
    pub caption: Option<Argb>,
    /// The colour of the title bar's text; `None` is the system's.
    pub caption_text: Option<Argb>,
}

/// A rectangle of the window with a system material behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    /// The application's own number for it, steady from frame to frame.
    pub id: u32,
    /// Where, in device pixels from the top-left of the window's content.
    pub rect: Rect,
    /// Which material.
    pub material: NativeMaterial,
    /// The corner radius, in device pixels.
    pub radius: f32,
}

/// Which system materials the running system provides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MaterialSupport {
    /// A material behind the whole window.
    pub backdrop: bool,
    /// Materials behind regions of it.
    pub regions: bool,
    /// Liquid Glass, as [`NativeMaterial::Glass`]; elsewhere that material
    /// is the nearest blurred one.
    pub glass: bool,
    /// The frame's look: [`FrameStyle`].
    pub frame: bool,
}

/// What the application has asked for, and what has been passed on.
#[derive(Debug, Default)]
pub(crate) struct Model {
    backdrop: NativeMaterial,
    frame: FrameStyle,
    /// Regions placed this frame.
    regions: Vec<Region>,
    /// What the backend was last told.
    applied_backdrop: Option<NativeMaterial>,
    applied_frame: Option<FrameStyle>,
    applied_regions: Vec<Region>,
}

/// The state native materials keep beside a window.
#[derive(Default)]
pub(crate) struct State {
    pub(crate) model: RefCell<Model>,
    backend: RefCell<Option<os::Backend>>,
}

impl State {
    /// The window exists: connect to the system. Failing is not an error to
    /// the application; it draws its own materials.
    pub(crate) fn attach(&self, window: &dyn WindowHandles) -> Result<(), String> {
        let backend = os::Backend::attach(window)?;
        *self.backend.borrow_mut() = Some(backend);
        Ok(())
    }

    /// The window is going: let go of everything the system was given.
    pub(crate) fn detach(&self) {
        self.backend.borrow_mut().take();
    }

    /// A frame begins: nothing is placed until the application places it.
    pub(crate) fn begin_frame(&self) {
        self.model.borrow_mut().regions.clear();
    }

    /// A frame was drawn: tell the system what changed.
    pub(crate) fn end_frame(&self, scale: f64) {
        let mut backend = self.backend.borrow_mut();
        let Some(backend) = backend.as_mut() else {
            return;
        };
        let mut model = self.model.borrow_mut();
        let model = &mut *model;
        if model.applied_backdrop != Some(model.backdrop) {
            backend.set_backdrop(model.backdrop);
            model.applied_backdrop = Some(model.backdrop);
        }
        if model.applied_frame != Some(model.frame) {
            backend.set_frame(&model.frame);
            model.applied_frame = Some(model.frame);
        }
        if model.applied_regions != model.regions {
            backend.set_regions(&model.regions, scale);
            model.applied_regions.clone_from(&model.regions);
        }
    }

    /// The window's presenter is, or is not, see-through: its frames carry
    /// premultiplied alpha, and what they leave clear shows the material.
    pub(crate) fn set_see_through(&self, see_through: bool) {
        if let Some(backend) = self.backend.borrow_mut().as_mut() {
            backend.set_premultiplied(see_through);
        }
    }

    /// The system's appearance, if the backend has read it since this was
    /// last asked.
    pub(crate) fn take_appearance(&self) -> Option<SystemAppearance> {
        self.backend.borrow_mut().as_mut()?.take_appearance()
    }

    fn support(&self) -> MaterialSupport {
        self.backend
            .borrow()
            .as_ref()
            .map(os::Backend::support)
            .unwrap_or_default()
    }
}

/// The system materials of one window. A cheap handle from
/// [`NativeControls::materials`](crate::NativeControls::materials), for the
/// UI thread; it does something once the application runs under
/// [`NativeControls::host`](crate::NativeControls::host).
#[derive(Clone)]
pub struct NativeMaterials {
    pub(crate) shared: std::rc::Rc<crate::Shared>,
}

impl std::fmt::Debug for NativeMaterials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeMaterials")
            .field("support", &self.support())
            .finish()
    }
}

impl NativeMaterials {
    fn state(&self) -> &State {
        &self.shared.materials
    }

    /// Which materials the running system provides. All `false` until the
    /// window exists.
    pub fn support(&self) -> MaterialSupport {
        self.state().support()
    }

    /// Put `material` behind the whole window, or
    /// [`NativeMaterial::None`] for none. It stays until changed.
    pub fn set_backdrop(&self, material: NativeMaterial) {
        self.state().model.borrow_mut().backdrop = material;
    }

    /// Set the look of the window's frame. It stays until changed.
    pub fn set_frame(&self, style: FrameStyle) {
        self.state().model.borrow_mut().frame = style;
    }

    /// Put `material` behind `rect` (device pixels) for this frame. Call it
    /// every frame the region is wanted; one not placed is removed. `id` is
    /// the application's own number for the region, the same from frame to
    /// frame, so the system's view of it is moved and not rebuilt.
    pub fn region(&self, id: u32, rect: Rect, material: NativeMaterial, radius: f32) {
        if material == NativeMaterial::None || rect.is_empty() {
            return;
        }
        let mut model = self.state().model.borrow_mut();
        let region = Region {
            id,
            rect,
            material,
            radius,
        };
        match model.regions.iter_mut().find(|placed| placed.id == id) {
            Some(placed) => *placed = region,
            None => model.regions.push(region),
        }
    }

    /// Whether `material` would be drawn by the system if asked for as a
    /// region: so that the application knows to leave that rectangle clear
    /// and not draw its own.
    pub fn provides(&self, material: NativeMaterial) -> bool {
        material != NativeMaterial::None && self.support().regions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn materials() -> NativeMaterials {
        crate::NativeControls::drawn().materials()
    }

    #[test]
    fn nothing_is_supported_before_there_is_a_window() {
        let materials = materials();
        assert_eq!(materials.support(), MaterialSupport::default());
        assert!(!materials.provides(NativeMaterial::Sidebar));
    }

    #[test]
    fn a_region_placed_twice_in_a_frame_is_one_region_and_is_gone_next_frame() {
        let materials = materials();
        let state = materials.state();
        state.begin_frame();
        materials.region(7, Rect::new(0, 0, 100, 50), NativeMaterial::Sidebar, 0.0);
        materials.region(7, Rect::new(0, 0, 120, 50), NativeMaterial::Sidebar, 0.0);
        materials.region(8, Rect::new(0, 0, 0, 50), NativeMaterial::Menu, 0.0);
        materials.region(9, Rect::new(0, 0, 10, 10), NativeMaterial::None, 0.0);
        assert_eq!(state.model.borrow().regions.len(), 1);
        assert_eq!(state.model.borrow().regions[0].rect.w, 120);
        state.begin_frame();
        assert!(state.model.borrow().regions.is_empty());
    }

    #[test]
    fn what_is_asked_is_kept_until_a_backend_takes_it() {
        let materials = materials();
        materials.set_backdrop(NativeMaterial::Window);
        materials.set_frame(FrameStyle {
            dark: Some(true),
            ..FrameStyle::default()
        });
        let state = materials.state();
        // No window, so nothing is applied and nothing is lost.
        state.end_frame(1.0);
        let model = state.model.borrow();
        assert_eq!(model.backdrop, NativeMaterial::Window);
        assert_eq!(model.applied_backdrop, None);
        assert_eq!(model.frame.dark, Some(true));
    }
}
