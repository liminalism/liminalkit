//! The presenter: a wgpu swapchain on a desktop surface target.
//!
//! [`GpuPresenter`] owns one surface, one device and one
//! [`EffectRenderer`]. A frame with no effects (the software path's XRGB
//! buffer, top byte zero) is uploaded and copied to the swapchain with its
//! alpha set to one. A frame with effects is drawn by the renderer into its
//! own texture, which is then copied to the swapchain as it is, or with its
//! alpha divided out for a swapchain that wants straight alpha.
//!
//! # Choosing the swapchain
//!
//! Every adapter that can present to the window is asked what it offers,
//! and the presenter takes, in order: one that offers a see-through alpha
//! mode (when [`GpuOptions::see_through`] asks for one), one that is not the
//! OpenGL backend, then an integrated GPU before a discrete one (a GUI does
//! not need to wake the larger GPU) and either before a software rasterizer.
//! `WGPU_BACKEND` and `WGPU_DX12_PRESENTATION_SYSTEM` still apply, as wgpu
//! reads them.
//!
//! The alpha mode is `PreMultiplied` where offered, else `PostMultiplied`,
//! else `Opaque`. What each platform offers, as wgpu 30.0.2's own code
//! reports it:
//!
//! * **Windows, DX12.** A swapchain made straight from the window handle
//!   is opaque only. One made from a DirectComposition visual offers
//!   pre- and post-multiplied alpha, so with `see_through` the presenter
//!   asks for that kind (`Dx12SwapchainKind::DxgiFromVisual`). Seen
//!   working on one Windows 11 machine (build 26300): with
//!   `WindowConfig::transparent`, which also removes the window's opaque
//!   GDI surface, clear pixels show the Mica backdrop behind the window.
//! * **Windows, Vulkan.** Whatever the driver reports. On the one machine
//!   this has run on, NVIDIA's driver reported `PreMultiplied` and Intel's
//!   only `Opaque` and `Inherit`; whether NVIDIA's swapchain really shows the
//!   desktop through has not been looked at. The `surface_probe` example
//!   prints what a machine's drivers report.
//! * **macOS, Metal.** Opaque and `PostMultiplied`. wgpu's next release
//!   reports `PreMultiplied` instead, because Core Animation composites a
//!   non-opaque layer as premultiplied; so on Metal the presenter writes
//!   premultiplied colour even into a `PostMultiplied` swapchain.
//!   **Unverified**: not run on a Mac.
//! * **Linux, Vulkan.** Whatever the driver and the window system report;
//!   Wayland compositors commonly offer pre-multiplied alpha, X11 needs a
//!   visual with alpha. **Unverified.**
//! * **OpenGL anywhere.** Opaque only.
//!
//! A see-through swapchain shows the desktop only where the window itself
//! was made transparent ([`WindowConfig::transparent`](liminalkit_windowing::WindowConfig::transparent));
//! elsewhere the window's own background fills in behind it. On Windows a
//! transparent window cannot be drawn into by the software presenter, so
//! there the fallback of [`surface_presenter_or_software`](crate::surface_presenter_or_software)
//! leaves such a window empty; it is reached only when no adapter at all,
//! not even the system's software one, can present.

use std::sync::{Arc, Mutex};

use liminalkit_effects::frame::EffectFrame;
use liminalkit_raster::WindowBuffer;
use liminalkit_shell::{PresentError, Presenter, PresenterBackend};
use liminalkit_windowing::SurfaceTarget;

use crate::renderer::{self, EffectRenderer, Stage, PRESENT_WGSL};

/// How a [`GpuPresenter`] sets up its swapchain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpuOptions {
    /// Ask for a swapchain whose clear pixels show what is behind the
    /// window. On Windows this picks DX12's DirectComposition swapchain,
    /// which graphics debuggers such as RenderDoc cannot capture; turn it
    /// off for an opaque window. On by default.
    pub see_through: bool,
    /// Wait for the display's refresh before showing a frame (`Fifo`), as
    /// softbuffer does in effect. Off presents as soon as possible where
    /// the platform allows (`AutoNoVsync`). On by default.
    pub vsync: bool,
}

impl Default for GpuOptions {
    fn default() -> GpuOptions {
        GpuOptions {
            see_through: true,
            vsync: true,
        }
    }
}

/// How colour leaves the drawn frame for the swapchain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Output {
    /// As drawn: premultiplied.
    Premultiplied,
    /// Divided by alpha, for a swapchain that composites straight alpha.
    Straight,
}

/// A [`Presenter`] that draws with wgpu: the painted buffer as a texture,
/// and recorded effects drawn on the GPU. **EXPERIMENTAL**.
pub struct GpuPresenter {
    // Field order is drop order: the surface goes before the window it was
    // made from, and everything before the device.
    surface: wgpu::Surface<'static>,
    renderer: EffectRenderer,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// The format the swapchain is drawn through: the configured format
    /// with any sRGB suffix removed, so that encoded values pass unchanged.
    view_format: wgpu::TextureFormat,
    output: Output,
    see_through: bool,
    source_layout: wgpu::BindGroupLayout,
    opaque_pipeline: wgpu::RenderPipeline,
    copy_pipeline: wgpu::RenderPipeline,
    /// The last error wgpu reported outside a call that returns one.
    error: Arc<Mutex<Option<String>>>,
    backend: wgpu::Backend,
    adapter: String,
}

impl std::fmt::Debug for GpuPresenter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GpuPresenter")
            .field("adapter", &self.adapter)
            .field("backend", &self.backend)
            .field("format", &self.config.format)
            .field("alpha_mode", &self.config.alpha_mode)
            .field("see_through", &self.see_through)
            .field("output", &self.output)
            .finish_non_exhaustive()
    }
}

impl GpuPresenter {
    /// A presenter for `window` with the default [`GpuOptions`].
    pub fn new(window: impl Into<SurfaceTarget>) -> Result<GpuPresenter, PresentError> {
        GpuPresenter::with_options(window, GpuOptions::default())
    }

    /// A presenter for `window`. Fails when no adapter can present to the
    /// window, or when the device cannot run the shaders; the caller can
    /// then fall back to softbuffer, as [`crate::surface_presenter_or_software`]
    /// does.
    pub fn with_options(
        window: impl Into<SurfaceTarget>,
        options: GpuOptions,
    ) -> Result<GpuPresenter, PresentError> {
        let window = window.into();
        let (width, height) = window.initial_size();
        let mut descriptor =
            wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(window.clone()));
        if options.see_through && wgpu::Dx12SwapchainKind::from_env().is_none() {
            descriptor.backend_options.dx12.presentation_system =
                wgpu::Dx12SwapchainKind::DxgiFromVisual;
        }
        let instance = wgpu::Instance::new(descriptor);
        let surface = instance.create_surface(window).map_err(backend_error)?;
        let adapter = pick_adapter(&instance, &surface, options.see_through)?;
        let missing = wgpu::DownlevelFlags::VERTEX_STORAGE;
        if !adapter.get_downlevel_capabilities().flags.contains(missing) {
            return Err(PresentError::Backend(
                "the adapter cannot read storage buffers in the vertex stage".into(),
            ));
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("liminalkit"),
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .map_err(backend_error)?;
        let error = Arc::new(Mutex::new(None));
        let reported = error.clone();
        device.on_uncaptured_error(Arc::new(move |failure: wgpu::Error| {
            if let Ok(mut slot) = reported.lock() {
                *slot = Some(failure.to_string());
            }
        }));

        let capabilities = surface.get_capabilities(&adapter);
        let format = pick_format(&capabilities.formats)?;
        let view_format = format.remove_srgb_suffix();
        let info = adapter.get_info();
        let backend = info.backend;
        let (alpha_mode, output) = pick_alpha(&capabilities.alpha_modes, backend);
        let see_through = !matches!(
            alpha_mode,
            wgpu::CompositeAlphaMode::Opaque
                | wgpu::CompositeAlphaMode::Auto
                | wgpu::CompositeAlphaMode::Inherit
        );
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: width.max(1),
            height: height.max(1),
            present_mode: if options.vsync {
                wgpu::PresentMode::Fifo
            } else {
                wgpu::PresentMode::AutoNoVsync
            },
            desired_maximum_frame_latency: 2,
            alpha_mode,
            view_formats: if view_format == format {
                Vec::new()
            } else {
                vec![view_format]
            },
        };

        // Everything that can fail validation, in one scope, so that a
        // device that cannot run the shaders is an error and not a panic.
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        surface.configure(&device, &config);
        let renderer = EffectRenderer::new(&device, &queue);
        let source_layout = renderer::source_layout(&device);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("liminalkit present"),
            source: wgpu::ShaderSource::Wgsl(PRESENT_WGSL.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&source_layout)],
            immediate_size: 0,
        });
        let to_window = |fragment| Stage {
            layout: &layout,
            module: &module,
            vertex: "vs_full",
            fragment,
            format: view_format,
            blend: None,
        };
        let opaque_pipeline =
            renderer::pipeline(&device, "liminalkit opaque", to_window("fs_opaque"));
        let copy_entry = match output {
            Output::Premultiplied => "fs_copy",
            Output::Straight => "fs_straight",
        };
        let copy_pipeline =
            renderer::pipeline(&device, "liminalkit to window", to_window(copy_entry));
        if let Some(failure) = pollster::block_on(scope.pop()) {
            return Err(backend_error(failure));
        }

        Ok(GpuPresenter {
            surface,
            renderer,
            device,
            queue,
            config,
            view_format,
            output,
            see_through,
            source_layout,
            opaque_pipeline,
            copy_pipeline,
            error,
            backend,
            adapter: info.name,
        })
    }

    /// The wgpu backend presenting: DX12, Vulkan, Metal or OpenGL.
    pub fn wgpu_backend(&self) -> wgpu::Backend {
        self.backend
    }

    /// The swapchain's alpha mode.
    pub fn alpha_mode(&self) -> wgpu::CompositeAlphaMode {
        self.config.alpha_mode
    }

    /// Present `buffer`, after drawing `frame` under it when there is one.
    fn draw(
        &mut self,
        buffer: &WindowBuffer,
        frame: Option<&EffectFrame>,
    ) -> Result<(), PresentError> {
        if buffer.width == 0 || buffer.height == 0 {
            return Err(PresentError::InvalidSize);
        }
        if (buffer.width, buffer.height) != (self.config.width, self.config.height) {
            self.resize(buffer.width, buffer.height)?;
        }
        let Some((texture, suboptimal)) = self.acquire()? else {
            // Hidden or timed out: nothing to show this time.
            return Ok(());
        };
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.view_format),
            ..Default::default()
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let (pipeline, source) = match frame {
            Some(frame) => {
                self.renderer.encode(&mut encoder, buffer, frame);
                let source = self.renderer.target_view().expect("drawn above").clone();
                (&self.copy_pipeline, source)
            }
            None => {
                let source = self.renderer.upload_content(buffer).clone();
                (&self.opaque_pipeline, source)
            }
        };
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("liminalkit to window"),
            layout: &self.source_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&source),
            }],
        });
        {
            let mut pass = renderer::begin(
                &mut encoder,
                "liminalkit to window",
                &view,
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            );
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        self.queue.present(texture);
        if suboptimal {
            self.surface.configure(&self.device, &self.config);
        }
        self.take_error()
    }

    /// The next swapchain texture and whether it is suboptimal, or `None`
    /// when there is nothing to draw into this time.
    fn acquire(&mut self) -> Result<Option<(wgpu::SurfaceTexture, bool)>, PresentError> {
        // A lost or outdated swapchain is made again once, then given up on.
        for _ in 0..2 {
            match self.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(texture) => return Ok(Some((texture, false))),
                wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                    return Ok(Some((texture, true)))
                }
                wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                    return Ok(None)
                }
                wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                    self.surface.configure(&self.device, &self.config);
                }
                wgpu::CurrentSurfaceTexture::Validation => {
                    return Err(self
                        .take_error()
                        .err()
                        .unwrap_or_else(|| backend_error("the swapchain refused a texture")));
                }
            }
        }
        Err(backend_error(
            "the swapchain was lost and could not be made again",
        ))
    }

    /// An error wgpu reported since the last call, as a result.
    fn take_error(&self) -> Result<(), PresentError> {
        let failure = self.error.lock().ok().and_then(|mut slot| slot.take());
        match failure {
            Some(failure) => Err(PresentError::Backend(failure)),
            None => Ok(()),
        }
    }
}

impl Presenter for GpuPresenter {
    fn resize(&mut self, width: u32, height: u32) -> Result<(), PresentError> {
        if width == 0 || height == 0 {
            return Err(PresentError::InvalidSize);
        }
        if (width, height) == (self.config.width, self.config.height) {
            return Ok(());
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.take_error()
    }

    fn present(&mut self, buffer: &WindowBuffer) -> Result<(), PresentError> {
        self.draw(buffer, None)
    }

    fn present_frame(
        &mut self,
        buffer: &WindowBuffer,
        effects: Option<&EffectFrame>,
    ) -> Result<(), PresentError> {
        self.draw(buffer, effects)
    }

    fn backend(&self) -> PresenterBackend {
        PresenterBackend::Gpu
    }

    fn see_through(&self) -> bool {
        self.see_through
    }
}

/// The adapter to present with: see [the module docs](self).
fn pick_adapter(
    instance: &wgpu::Instance,
    surface: &wgpu::Surface<'_>,
    see_through: bool,
) -> Result<wgpu::Adapter, PresentError> {
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()));
    let rank = |adapter: &wgpu::Adapter| {
        let info = adapter.get_info();
        let alpha = surface.get_capabilities(adapter).alpha_modes;
        let clear = alpha.iter().any(|mode| {
            matches!(
                mode,
                wgpu::CompositeAlphaMode::PreMultiplied | wgpu::CompositeAlphaMode::PostMultiplied
            )
        });
        let kind = match info.device_type {
            wgpu::DeviceType::IntegratedGpu => 3,
            wgpu::DeviceType::DiscreteGpu => 2,
            wgpu::DeviceType::VirtualGpu | wgpu::DeviceType::Other => 1,
            wgpu::DeviceType::Cpu => 0,
        };
        (
            see_through && clear,
            info.backend != wgpu::Backend::Gl,
            kind,
        )
    };
    adapters
        .into_iter()
        .filter(|adapter| adapter.is_surface_supported(surface))
        .max_by_key(rank)
        .ok_or_else(|| backend_error("no GPU adapter can present to this window"))
}

/// An 8-bit UNORM format, or its sRGB twin to be viewed as UNORM.
fn pick_format(formats: &[wgpu::TextureFormat]) -> Result<wgpu::TextureFormat, PresentError> {
    let eight_bit = |format: &wgpu::TextureFormat| {
        matches!(
            format.remove_srgb_suffix(),
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
        )
    };
    formats
        .iter()
        .copied()
        .find(|format| eight_bit(format) && !format.is_srgb())
        .or_else(|| formats.iter().copied().find(eight_bit))
        .ok_or_else(|| backend_error("the window offers no 8-bit RGBA format"))
}

/// The alpha mode to configure, and how to write colour for it.
fn pick_alpha(
    modes: &[wgpu::CompositeAlphaMode],
    backend: wgpu::Backend,
) -> (wgpu::CompositeAlphaMode, Output) {
    use wgpu::CompositeAlphaMode as Mode;
    if modes.contains(&Mode::PreMultiplied) {
        return (Mode::PreMultiplied, Output::Premultiplied);
    }
    if modes.contains(&Mode::PostMultiplied) {
        // Core Animation composites a non-opaque Metal layer as
        // premultiplied whatever wgpu 30.0.2 calls the mode (wgpu #9922).
        let output = if backend == wgpu::Backend::Metal {
            Output::Premultiplied
        } else {
            Output::Straight
        };
        return (Mode::PostMultiplied, output);
    }
    if modes.contains(&Mode::Opaque) || modes.is_empty() {
        return (Mode::Opaque, Output::Premultiplied);
    }
    (modes[0], Output::Premultiplied)
}

fn backend_error(error: impl std::fmt::Display) -> PresentError {
    PresentError::Backend(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::CompositeAlphaMode as Mode;
    use wgpu::TextureFormat as Format;

    #[test]
    fn premultiplied_alpha_is_preferred_and_opaque_is_the_floor() {
        let all = [
            Mode::Opaque,
            Mode::PostMultiplied,
            Mode::PreMultiplied,
            Mode::Inherit,
        ];
        assert_eq!(
            pick_alpha(&all, wgpu::Backend::Dx12),
            (Mode::PreMultiplied, Output::Premultiplied)
        );
        let post = [Mode::Opaque, Mode::PostMultiplied];
        assert_eq!(
            pick_alpha(&post, wgpu::Backend::Vulkan),
            (Mode::PostMultiplied, Output::Straight)
        );
        assert_eq!(
            pick_alpha(&post, wgpu::Backend::Metal),
            (Mode::PostMultiplied, Output::Premultiplied)
        );
        assert_eq!(
            pick_alpha(&[Mode::Opaque], wgpu::Backend::Gl),
            (Mode::Opaque, Output::Premultiplied)
        );
        assert_eq!(
            pick_alpha(&[Mode::Inherit], wgpu::Backend::Vulkan).0,
            Mode::Inherit
        );
    }

    #[test]
    fn a_unorm_format_is_preferred_and_an_srgb_one_is_viewed_as_unorm() {
        let formats = [
            Format::Bgra8UnormSrgb,
            Format::Bgra8Unorm,
            Format::Rgba16Float,
        ];
        assert_eq!(pick_format(&formats).unwrap(), Format::Bgra8Unorm);
        let srgb_only = [Format::Rgba16Float, Format::Rgba8UnormSrgb];
        let picked = pick_format(&srgb_only).unwrap();
        assert_eq!(picked, Format::Rgba8UnormSrgb);
        assert_eq!(picked.remove_srgb_suffix(), Format::Rgba8Unorm);
        assert!(pick_format(&[Format::Rgba16Float]).is_err());
    }
}
