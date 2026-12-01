# Retire one dependency at a time

Page 6 of 6 · [Plan overview](README.md)

Make each removal an independently reversible change with a named consumer configuration. Start with a small downstream fixture depending only on the facade. The workspace's dev dependencies, examples and builds for other operating systems can retain packages that a shipping Windows application never links. Store the target triple, enabled features, rustc version, lockfile revision and commands with every comparison.

## The order of work

| Candidate | First action | Evidence that would justify retirement |
| --- | --- | --- |
| winit on Windows | Make compatibility selectable and move winit-specific glue behind it across windowing, native and GPU crates. | Native CPU, native-controls, GPU and accessibility consumer graphs each omit winit and pass the page 5 checks. |
| accesskit_winit on native Windows | Substitute the platform adapter as part of closing the accessibility path to winit. Keep AccessKit semantics and the compatibility adapter on their respective paths. | Narrator actions, focus, activation/deactivation and multi-window shutdown pass. Accessibility-enabled native fixture resolves only its intended adapter. |
| softbuffer on Windows | After Windows host promotion, measure what the opaque presenter uses. Prototype one Win32 pixel-buffer blit behind the existing presenter interface only if there is a measurable cost. | Compare stride, resize recovery, color, resource use, CPU and GPU fallback. Retire the Windows dependency only when net maintenance and build costs improve. |
| winsafe, OS bindings and optional GPU stack | Inventory called APIs and duplicate binding versions per target. Trim features first. Review native children, DWM and optional GPU integrations independently. | An actual unused feature or duplicated implementation disappears. Preserve controls, materials, MSRV and optional rendering behavior in the relevant profile. |

Use `cargo tree --locked -p liminalkit --target x86_64-pc-windows-msvc -e normal,build` for the starting facade graph. Repeat with `--features native,gpu,accessibility` and with each feature individually. Use the same options on the downstream fixture with the proposed backend selection. Save full graphs and diff them. Inverse queries for winit help identify remaining parents. A missing-package diagnostic from an inverse query needs corroboration from the successful full tree. Count unique resolved packages, compare clean release build timings over repeated runs in fresh target directories, and measure the same stripped executable. Attribute any improvement to the specific change tested.

The facade currently defaults to `winit-host`. On Windows, `--no-default-features --features win32-host` selects the native runner. Measured on `x86_64-pc-windows-msvc` with `rustc 1.99.1` and `--locked` (`cargo tree --locked -p liminalkit --target x86_64-pc-windows-msvc -e normal,build`):

| Configuration | Unique crates | `winit` | `accesskit_winit` | `accesskit_windows` | `softbuffer` | `winsafe` |
| --- | ---: | --- | --- | --- | --- | --- |
| `default` (`winit-host`) | 40 | yes | no | no | yes | no |
| `default` + `native,gpu,accessibility` | 145 | yes | yes | yes | yes | yes |
| `win32-host` (CPU only) | 31 | **no** | **no** | no | yes | no |
| `win32-host,native` | 34 | **no** | **no** | no | yes | yes |
| `win32-host,gpu` | 128 | **no** | **no** | no | yes | no |
| `win32-host,accessibility` | 58 | **no** | **no** | yes | yes | no |
| `win32-host,native,gpu,accessibility` | 135 | **no** | **no** | yes | yes | yes |
| `liminalkit-desktop-resize` | 18 | **no** | **no** | no | no | no |

Release binary size for `panes.exe` (`cargo build -p liminalkit --example panes --release --locked`) dropped from 1,598,976 bytes (`winit-host`) to 1,236,480 bytes (`win32-host`), a 362,496-byte (-22.7%) reduction.

Binding audit (`cargo tree -d` on `win32-host,native,gpu,accessibility`): `liminalkit-windowing` and `softbuffer 0.4.8` share a single `windows-sys 0.61.2`, while `arboard 3.6.1` in `liminalkit-shell` brings `windows-sys 0.59.0`; `accesskit_windows 0.35.0`, `gpu-allocator 0.28.0`, and `wgpu-hal 30.0.2` share a single `windows 0.62.2`; `winsafe 0.0.27` adds 3 crates with trimmed features (`advapi`, `comctl`, `gdi`, `dwm`). Native accessibility uses `accesskit_windows` directly; Windows UI Automation client tests verified single- and two-window discovery, invocation, per-window close, and shutdown. Human Narrator and IME checks remain part of the default-switch gate before retiring `winit-host` as the Windows default.

The standalone KMS package and the facade's `--no-default-features --features kms` graph both exclude winit and softbuffer on Linux. Preserve the workspace Rust 1.85 floor and the existing higher floors for optional crates when choosing bindings.

## Expand desktop coverage in order of demonstrated demand

**AppKit.** Keep winit selectable while adding a main-thread application delegate, window and view ownership, backing-scale changes, text input, native menus/commands, accessibility and surface lifetime. Port the geometry policy in logical points. Start with interior chrome and preserve system controls. Validate on a Mac with VoiceOver, live resize, multiple displays and the existing native materials example.

**Wayland and TemplarOS.** Reuse the project's Wayland bindings where the versions line up. Model configure/acknowledge and the input serial for a compositor-mediated move or resize. Report placement and external-window management as capabilities. Test under TemplarOS and an independent compositor. Under TemplarOS let compositor-managed chrome own the exterior band so the client and compositor cannot both start a drag. [Wayland xdg-shell protocol](https://gitlab.freedesktop.org/wayland/wayland-protocols/-/blob/main/stable/xdg-shell/xdg-shell.xml)

**X11.** Start with the existing x11rb dependency, window-manager move/resize requests and environment-specific framing. Test at least two window managers, text input, focus, scale and reparenting before offering it as the Linux default. Keep bare DRM/KMS on its direct display path. Other targets can keep the compatibility backend according to actual consumer demand.

For each port, publish which combinations support native sizing, transient tabs, precise placement, IME, accessibility and GPU surfaces. A platform may earn the default for one configuration while another remains on compatibility. Remove the last workspace reference to winit only when all supported consumers have a tested successor and the deprecation window has elapsed.
