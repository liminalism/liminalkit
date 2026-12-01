//! Dependencies shared by the winit compatibility host and its accessibility adapter.

#[cfg(feature = "accessibility")]
pub use accesskit_winit;
pub use winit;
