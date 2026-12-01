//! What each wgpu backend offers for a window on this machine: the
//! adapters that can present to it, their formats, and their alpha modes,
//! which decide whether a window can be see-through.
//!
//! ```sh
//! cargo run -p liminalkit-gpu --example surface_probe
//! ```
//!
//! Opens one hidden, transparent window, asks, prints, then presents two
//! frames to it through a [`GpuPresenter`] (one plain, one with a recorded
//! backdrop) and says how that went, and quits. Nothing is shown.

use std::sync::Arc;

use liminalkit_effects::frame::{EffectFrame, Op};
use liminalkit_effects::geom::RectF;
use liminalkit_effects::instance::Instance;
use liminalkit_gpu::{wgpu, GpuPresenter};
use liminalkit_raster::WindowBuffer;
use liminalkit_shell::Presenter;
use liminalkit_windowing::SurfaceTarget;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

struct Probe;

impl ApplicationHandler for Probe {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let attributes = Window::default_attributes()
            .with_title("surface probe")
            .with_visible(false)
            .with_transparent(true);
        match event_loop.create_window(attributes) {
            Ok(window) => {
                let target = SurfaceTarget::from(Arc::new(window));
                probe(target.clone());
                present(target);
            }
            Err(error) => eprintln!("no window: {error}"),
        }
        event_loop.exit();
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

fn probe(window: SurfaceTarget) {
    let kinds = [
        (
            "DX12, swapchain from the window handle",
            wgpu::Backends::DX12,
            wgpu::Dx12SwapchainKind::DxgiFromHwnd,
        ),
        (
            "DX12, swapchain from a composition visual",
            wgpu::Backends::DX12,
            wgpu::Dx12SwapchainKind::DxgiFromVisual,
        ),
        (
            "Vulkan",
            wgpu::Backends::VULKAN,
            wgpu::Dx12SwapchainKind::DxgiFromHwnd,
        ),
        (
            "Metal",
            wgpu::Backends::METAL,
            wgpu::Dx12SwapchainKind::DxgiFromHwnd,
        ),
        (
            "OpenGL",
            wgpu::Backends::GL,
            wgpu::Dx12SwapchainKind::DxgiFromHwnd,
        ),
    ];
    for (name, backends, swapchain) in kinds {
        println!("{name}");
        let mut descriptor =
            wgpu::InstanceDescriptor::new_with_display_handle(Box::new(window.clone()));
        descriptor.backends = backends;
        descriptor.backend_options.dx12.presentation_system = swapchain;
        let instance = wgpu::Instance::new(descriptor);
        let surface = match instance.create_surface(window.clone()) {
            Ok(surface) => surface,
            Err(error) => {
                println!("  no surface: {error}");
                continue;
            }
        };
        let adapters = pollster::block_on(instance.enumerate_adapters(backends));
        if adapters.is_empty() {
            println!("  no adapter");
        }
        for adapter in adapters {
            let info = adapter.get_info();
            if !adapter.is_surface_supported(&surface) {
                println!(
                    "  {} ({:?}): cannot present here",
                    info.name, info.device_type
                );
                continue;
            }
            let capabilities = surface.get_capabilities(&adapter);
            println!("  {} ({:?})", info.name, info.device_type);
            println!("    alpha modes: {:?}", capabilities.alpha_modes);
            println!("    formats:     {:?}", capabilities.formats);
        }
    }
}

fn main() {
    let event_loop = EventLoop::new().expect("an event loop");
    event_loop.run_app(&mut Probe).expect("run");
}

/// Present a plain frame and a frame with effects through the presenter.
fn present(window: SurfaceTarget) {
    let (width, height) = window.initial_size();
    let mut presenter = match GpuPresenter::new(window) {
        Ok(presenter) => presenter,
        Err(error) => {
            println!("GpuPresenter: {error}");
            return;
        }
    };
    println!("{presenter:?}");
    println!("see-through: {}", presenter.see_through());
    let mut buffer = WindowBuffer::new(width.max(1), height.max(1));
    buffer.pixels.fill(0x00E6_E8EC);
    println!("plain frame: {:?}", presenter.present(&buffer));
    buffer.pixels.fill(0);
    let glass = Instance::surface(
        RectF::new(20.0, 20.0, 200.0, 120.0),
        12.0,
        [1.0, 1.0, 1.0, 0.3],
    )
    .with_backdrop(16.0, 1.2);
    let frame = EffectFrame {
        ops: vec![Op::Instance {
            instance: glass,
            clip: [0, 0, buffer.width as i32, buffer.height as i32],
        }],
        ..EffectFrame::default()
    };
    println!(
        "frame with effects: {:?}",
        presenter.present_frame(&buffer, Some(&frame))
    );
    println!("resized: {:?}", presenter.resize(320, 200));
}
