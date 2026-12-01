//! The presenter seam: how a finished pixel buffer reaches the window.
//!
//! The application paints into a [`WindowBuffer`]; a [`Presenter`] owns the
//! platform surface and copies the buffer onto it. Today that is softbuffer.
//! A GPU presenter would implement the same trait — first as a texture upload
//! of the same buffer (vsync'd presents for free), later as a compositor if
//! profiling ever asks for one — without touching the application.

use liminalkit_raster::WindowBuffer;

#[derive(Debug)]
pub enum PresentError {
    /// The platform surface refused; the message is the backend's.
    Backend(String),
    /// A zero-sized window; nothing to present to.
    InvalidSize,
}

impl std::fmt::Display for PresentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PresentError::Backend(message) => write!(f, "presenter backend failed: {message}"),
            PresentError::InvalidSize => write!(f, "invalid surface size"),
        }
    }
}

impl std::error::Error for PresentError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresenterBackend {
    Software,
    Gpu,
}

pub trait Presenter {
    /// The surface now has this physical size.
    fn resize(&mut self, width: u32, height: u32) -> Result<(), PresentError>;
    /// Copy the whole buffer to the window. `buffer` matches the last resize.
    fn present(&mut self, buffer: &WindowBuffer) -> Result<(), PresentError>;
    fn backend(&self) -> PresenterBackend;

    /// Present a frame whose effects were recorded and not painted: draw
    /// `effects` in order, then `buffer` on top. `buffer` is then
    /// premultiplied ARGB, clear wherever nothing was painted. Only a
    /// presenter whose [`backend`](Presenter::backend) is
    /// [`PresenterBackend::Gpu`] is given effects; the default ignores them
    /// and presents the buffer.
    fn present_frame(
        &mut self,
        buffer: &WindowBuffer,
        effects: Option<&liminalkit_effects::frame::EffectFrame>,
    ) -> Result<(), PresentError> {
        let _ = effects;
        self.present(buffer)
    }

    /// Whether what is left clear in a premultiplied frame shows the
    /// desktop, or the system's own material, through the window.
    fn see_through(&self) -> bool {
        false
    }
}
