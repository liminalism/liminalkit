//! System materials on this platform: not written yet. Every request is accepted
//! and nothing is drawn by the system, so the application draws its own.

use liminalkit_shell::SystemAppearance;
use liminalkit_windowing::WindowHandles;

use crate::material::{FrameStyle, MaterialSupport, NativeMaterial, Region};

/// The connection between one window and the system's materials.
pub(crate) struct Backend;

impl Backend {
    /// Connect to `window`.
    pub(crate) fn attach(_window: &dyn WindowHandles) -> Result<Backend, String> {
        Err("system materials are not implemented on this platform".to_owned())
    }

    /// What this system provides.
    pub(crate) fn support(&self) -> MaterialSupport {
        MaterialSupport::default()
    }

    /// Put `material` behind the whole window.
    pub(crate) fn set_backdrop(&mut self, _material: NativeMaterial) {}

    /// Set the look of the window's frame.
    pub(crate) fn set_frame(&mut self, _style: &FrameStyle) {}

    /// The regions wanted now, all of them: `scale` is the window's scale
    /// factor, and rectangles are device pixels from the top-left of the
    /// window's content.
    pub(crate) fn set_regions(&mut self, _regions: &[Region], _scale: f64) {}

    /// The presenter does, or does not, write premultiplied alpha. Nothing
    /// here depends on it: the system composites the material under
    /// whatever the frame leaves clear.
    pub(crate) fn set_premultiplied(&mut self, _premultiplied: bool) {}

    /// The system's appearance, if it has been read since this was last
    /// asked.
    pub(crate) fn take_appearance(&mut self) -> Option<SystemAppearance> {
        None
    }
}
