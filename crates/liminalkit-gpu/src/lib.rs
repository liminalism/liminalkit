//! liminalkit-gpu: a wgpu presenter for liminalkit. **EXPERIMENTAL** — run
//! on one Windows desktop; the macOS and Linux paths are written to wgpu's
//! documentation and have not been run.
//!
//! liminalkit paints on the CPU and, by default, hands the finished buffer to
//! the window through softbuffer. That stays the toolkit's path: it needs no
//! GPU, and what is on screen is exactly what the painter wrote. This crate
//! is for two things softbuffer cannot do.
//!
//! * **Effects drawn on the GPU.** With [`liminalkit-effects`] materials, an
//!   application whose presenter is a GPU one records its surfaces, shadows
//!   and backdrops into an [`EffectFrame`] instead of painting them, and
//!   paints the rest of the frame (text, icons, images) premultiplied into a
//!   buffer that starts clear. [`GpuPresenter`] draws the recorded effects,
//!   in order, from the same reference shader the effects crate ships, then
//!   the buffer on top. A backdrop blurs what was drawn before it on the GPU,
//!   by the CPU's own algorithm.
//! * **A see-through window.** Where the platform offers a swapchain with
//!   alpha (DX12 through DirectComposition on Windows; Metal; most Wayland
//!   compositors), what the application leaves clear shows the desktop,
//!   or a system material, behind the window. See [`present`] for what each
//!   platform offers.
//!
//! A frame with no effects is the softbuffer path's frame, uploaded as a
//! texture and shown opaque.
//!
//! # Use
//!
//! ```no_run
//! # use liminalkit_windowing::{PixelApp, SurfacePresenterFactory, WindowConfig};
//! # fn run(app: impl PixelApp + 'static) -> Result<(), Box<dyn std::error::Error>> {
//! let config = WindowConfig::new("glass", 800.0, 600.0).transparent(true);
//! let presenter: SurfacePresenterFactory = liminalkit_gpu::surface_presenter_or_software();
//! # let _ = (app, config, presenter);
//! # Ok(())
//! # }
//! ```
//!
//! Pass the factory to `run_app_with_surface_presenter`. It falls back to
//! softbuffer if GPU setup fails and logs the reason to standard error.
//! [`GpuPresenter::surface_factory`] is called once per window.
//!
//! # Correctness
//!
//! The CPU is the specification. The shader is
//! `liminalkit_effects::shade` written again in WGSL, the frame is drawn
//! into an 8-bit UNORM target so that every blend rounds as the CPU's does,
//! and the `gallery_parity` test draws every effect in the catalogue on a
//! real adapter and compares it, pixel by pixel, with
//! [`EffectFrame::composite`]. It is `#[ignore]`d, since it needs a GPU; run
//! it with `cargo test -p liminalkit-gpu -- --ignored`.
//!
//! # Cost
//!
//! The whole buffer is uploaded every frame: no dirty rectangles yet. A
//! frame with effects is drawn into a texture of the window's size and then
//! copied to the swapchain, one extra full-window pass, so that a backdrop
//! can read what is under it.
//!
//! [`liminalkit-effects`]: liminalkit_effects
//! [`EffectFrame`]: liminalkit_effects::frame::EffectFrame
//! [`EffectFrame::composite`]: liminalkit_effects::frame::EffectFrame

pub mod present;
pub mod renderer;

pub use present::{GpuOptions, GpuPresenter};
pub use renderer::{EffectRenderer, TARGET_FORMAT};
/// The wgpu this crate is built on, for a host that drives
/// [`EffectRenderer`] with a device of its own.
pub use wgpu;

use liminalkit_shell::{PresentError, Presenter};
#[cfg(feature = "winit-host")]
use liminalkit_windowing::{MultiPresenterFactory, PresenterFactory};
use liminalkit_windowing::{
    MultiSurfacePresenterFactory, SoftbufferPresenter, SurfacePresenterFactory, SurfaceTarget,
};

impl GpuPresenter {
    /// A factory for `run_windows_with_presenter`: a GPU presenter with
    /// `options` for every window, failing where there is none.
    #[cfg(feature = "winit-host")]
    pub fn factory(options: GpuOptions) -> MultiPresenterFactory {
        Box::new(move |window| boxed(GpuPresenter::with_options(window, options)))
    }

    /// [`GpuPresenter::factory`], falling back to softbuffer for a window
    /// the GPU cannot present to.
    #[cfg(feature = "winit-host")]
    pub fn factory_or_software(options: GpuOptions) -> MultiPresenterFactory {
        Box::new(move |window| or_software(window.into(), options))
    }

    /// Make a GPU presenter per window, with an optional software fallback.
    pub fn surface_factory(options: GpuOptions, fallback: bool) -> MultiSurfacePresenterFactory {
        Box::new(move |window| {
            if fallback {
                or_software(window, options)
            } else {
                boxed(GpuPresenter::with_options(window, options))
            }
        })
    }
}

/// A factory for `run_app_with_presenter`: a GPU presenter with the default
/// [`GpuOptions`]. The run fails if there is no GPU to present with.
#[cfg(feature = "winit-host")]
pub fn presenter() -> PresenterFactory {
    Box::new(|window| boxed(GpuPresenter::new(window)))
}

/// [`presenter`], falling back to the softbuffer presenter when no adapter
/// can present to the window or the device cannot run the shaders. The
/// reason is written to standard error, since the window has no other
/// place to say it yet.
#[cfg(feature = "winit-host")]
pub fn presenter_or_software() -> PresenterFactory {
    Box::new(|window| or_software(window.into(), GpuOptions::default()))
}

/// A backend-neutral GPU presenter with softbuffer fallback.
pub fn surface_presenter_or_software() -> SurfacePresenterFactory {
    Box::new(|window| or_software(window, GpuOptions::default()))
}

/// Draw a recorded frame with no window: `frame`, then `buffer` on top, on
/// the adapter the environment names (`WGPU_BACKEND`, `WGPU_ADAPTER_NAME`)
/// or the default one, read back as premultiplied `0xAARRGGBB`.
///
/// For screenshots and checks of what the shaders draw, where there is no
/// display or no need of one. It makes a device for the one frame and
/// blocks until the GPU is done, so it is not for a frame loop: a host
/// that draws every frame keeps an [`EffectRenderer`].
pub fn render_offscreen(
    buffer: &liminalkit_raster::WindowBuffer,
    frame: &liminalkit_effects::frame::EffectFrame,
) -> Result<liminalkit_raster::WindowBuffer, String> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(wgpu::util::initialize_adapter_from_env_or_default(
        &instance, None,
    ))
    .map_err(|error| format!("no GPU adapter: {error}"))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("liminalkit offscreen"),
        required_limits: adapter.limits(),
        ..Default::default()
    }))
    .map_err(|error| format!("no device: {error}"))?;
    let mut renderer = EffectRenderer::new(&device, &queue);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    renderer.encode(&mut encoder, buffer, frame);
    queue.submit([encoder.finish()]);
    let mut drawn = liminalkit_raster::WindowBuffer::new(buffer.width, buffer.height);
    drawn.pixels = renderer.read_back()?;
    Ok(drawn)
}

fn boxed(
    presenter: Result<GpuPresenter, PresentError>,
) -> Result<Box<dyn Presenter>, PresentError> {
    presenter.map(|presenter| Box::new(presenter) as Box<dyn Presenter>)
}

fn or_software(
    window: SurfaceTarget,
    options: GpuOptions,
) -> Result<Box<dyn Presenter>, PresentError> {
    match GpuPresenter::with_options(window.clone(), options) {
        Ok(presenter) => Ok(Box::new(presenter)),
        Err(error) => {
            eprintln!("liminalkit-gpu: presenting with softbuffer instead: {error}");
            SoftbufferPresenter::new(window)
                .map(|presenter| Box::new(presenter) as Box<dyn Presenter>)
        }
    }
}
