use std::sync::Arc;

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};

/// Native handles borrowed from a live window on its UI thread.
pub trait WindowHandles: HasWindowHandle + HasDisplayHandle {}

impl<T: HasWindowHandle + HasDisplayHandle + ?Sized> WindowHandles for T {}

/// An owned window and display for a desktop presenter. The backing object
/// keeps its handles alive until the last target and its surfaces are dropped.
#[derive(Clone)]
pub struct SurfaceTarget {
    owner: Arc<dyn WindowHandles + Send + Sync>,
    initial_size: (u32, u32),
}

impl std::fmt::Debug for SurfaceTarget {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SurfaceTarget")
            .field("initial_size", &self.initial_size)
            .finish_non_exhaustive()
    }
}

impl SurfaceTarget {
    /// The size is in device pixels. Later changes arrive through
    /// [`Presenter::resize`](liminalkit_shell::Presenter::resize).
    pub fn new(
        owner: Arc<impl WindowHandles + Send + Sync + 'static>,
        initial_size: (u32, u32),
    ) -> Self {
        Self {
            owner,
            initial_size,
        }
    }

    pub fn initial_size(&self) -> (u32, u32) {
        self.initial_size
    }
}

impl HasDisplayHandle for SurfaceTarget {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.owner.display_handle()
    }
}

impl HasWindowHandle for SurfaceTarget {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.owner.window_handle()
    }
}
