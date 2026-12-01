# liminalkit-gpu

**EXPERIMENTAL.** A [wgpu](https://wgpu.rs) presenter for liminalkit.

liminalkit paints on the CPU and, by default, shows the finished buffer
through softbuffer. That stays the toolkit's path. This crate is for an
application that wants two things softbuffer cannot give it:

- **Material effects drawn on the GPU.** An application whose presenter is a
  GPU one records its `liminalkit-effects` surfaces, shadows and backdrops
  instead of painting them, and paints everything else (text, icons, images)
  into a buffer that starts clear. `GpuPresenter` draws the recorded effects
  in order, with the reference shader `liminalkit-effects` ships, then the
  buffer on top. A backdrop blurs what is under it on the GPU.
- **A see-through window.** Where the platform has a swapchain with alpha,
  what the application leaves clear shows the desktop behind the window.

A frame with no effects is uploaded and shown opaque, as softbuffer shows it.

```rust
use liminalkit::windowing::{run_app_with_presenter, WindowConfig};

let config = WindowConfig::new("glass", 800.0, 600.0).transparent(true);
run_app_with_presenter(app, config, Some(liminalkit::gpu::presenter_or_software()))?;
```

`presenter()` fails the run when there is no GPU to present with;
`presenter_or_software()` falls back to softbuffer and says why on standard
error. `GpuPresenter::factory(options)` does the same for every window of a
`run_windows_with_presenter` run. Through the facade, enable the `gpu`
feature of `liminalkit`; the material lab shows it:

```sh
cargo run -p liminalkit --example material_lab --features gpu -- --gpu
```

## The CPU is the specification

The shader is `liminalkit_effects::shade` written again in WGSL, function
for function. Frames are drawn into an 8-bit UNORM target in sRGB-encoded,
premultiplied colour, and every fragment is rounded to bytes as the CPU
rounds it, so a blend on the GPU is the blend the CPU does. A backdrop's
blur is the CPU's own algorithm, pass for pass (shrink, three box passes
along each axis, bilinear sample), not an approximation of it.

`tests/parity.rs` draws a small screen, one sample of every effect in the
catalogue and two awkward backdrops on a real adapter, reads the frame back
and compares it with `EffectFrame::composite` on the CPU. It needs a GPU, so
it is ignored by default:

```sh
cargo test -p liminalkit-gpu --test parity -- --ignored --nocapture
WGPU_BACKEND=dx12 WGPU_ADAPTER_NAME=Intel cargo test -p liminalkit-gpu --test parity -- --ignored
```

Largest difference of any channel, in levels of 255, on the one machine it
has been run on (Windows 11):

| adapter | backend | surfaces | shadows | state | backdrops |
|---|---|---|---|---|---|
| NVIDIA RTX 4060 Laptop | DX12, Vulkan, GL | 1 | 0 | 0 | 0 |
| Intel Iris Xe | DX12, Vulkan | 1 | 0 | 0 | 0 |
| Microsoft Basic Render (WARP) | DX12 | 0 | 1 | 1 | 0 |

The test allows 2 for surfaces, shadows and state effects and 3 for
backdrops.

`tests/wgsl.rs` validates both shader modules with naga, the compiler wgpu
uses, without a GPU.

## Platforms

Which alpha modes a swapchain offers decides whether a window can be
see-through. `cargo run -p liminalkit-gpu --example surface_probe` prints
them for the machine it runs on.

| platform | what the presenter does | status |
|---|---|---|
| Windows, DX12 | Asks for a DirectComposition swapchain (`Dx12SwapchainKind::DxgiFromVisual`), which offers `PreMultiplied`; the plain window-handle swapchain is `Opaque` only. | Configures and presents on this machine; that the desktop shows through has not been looked at. |
| Windows, Vulkan | Uses what the driver reports. Here NVIDIA reports `PreMultiplied`, Intel `Opaque` and `Inherit` only. | Presents; see-through unverified. |
| Windows, OpenGL | `Opaque`. | Presents. |
| macOS, Metal | wgpu 30.0.2 reports `PostMultiplied`, but Core Animation composites a non-opaque layer as premultiplied (wgpu's next release says so), so premultiplied colour is written. | **Unverified**: type-checked only. |
| Linux, Vulkan / GL | Uses what the driver and window system report: Wayland compositors commonly offer pre-multiplied alpha; X11 needs a visual with alpha. | **Unverified**: type-checked only. |

Every adapter that can present to the window is asked; the presenter prefers
one with a see-through alpha mode (when asked for one), then anything but
OpenGL, then an integrated GPU before a discrete one. `WGPU_BACKEND` and
`WGPU_DX12_PRESENTATION_SYSTEM` still apply. `GpuOptions { see_through:
false, .. }` keeps DX12 on the window-handle swapchain, which graphics
debuggers such as RenderDoc can capture.

A see-through swapchain shows the desktop only where the window itself was
made transparent (`WindowConfig::transparent`). Seen working on Windows 11
with DX12: clear pixels show the Mica backdrop set through
`liminalkit-native`. On Windows a transparent window has no surface for the
software presenter, so the fallback leaves it empty; it is reached only when
no adapter at all can present. macOS and Linux are unverified.

## Costs and limits

- The whole buffer is uploaded every frame; there are no dirty rectangles
  yet.
- A frame with effects is drawn into a texture of the window's size and then
  copied to the swapchain: one extra full-window pass, so that a backdrop can
  read what is under it.
- Each backdrop ends the render pass and runs seven small passes over its
  shrunken copy.
- Instances are read from a storage buffer in the vertex stage, which needs
  the `VERTEX_STORAGE` downlevel capability (DX12, Vulkan and Metal adapters
  have it; on OpenGL it depends on the driver, and NVIDIA's had it here);
  without it the presenter reports an error and `presenter_or_software()`
  falls back.
- Untested: high-DPI resizing in a running window, surface loss, multiple
  windows, and the native-controls host together with this presenter.

## License

MIT OR Apache-2.0.
