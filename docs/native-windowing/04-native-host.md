# A native host behind existing LiminalKit entry points

Page 4 of 6 · [Plan overview](README.md)

Keep application-facing behavior in `liminalkit-windowing`. Put the Win32 message pump and window procedure in a small target-specific module or leaf crate with reviewed unsafe boundaries. The workspace forbids unsafe code by default and the existing native crate opts in selectively. Give OS callbacks, pointer validity, thread affinity and teardown the same narrow treatment. Keep the geometry functions safe and runnable without a desktop.

| Current seam | Proposed migration |
| --- | --- |
| `PixelApp::on_native_window(&Window)` | Add a neutral attachment callback with a scoped native-window reference. Keep the existing callback on the compatibility host for a deprecation cycle. |
| Two presenter factories accepting `Arc<Window>` | Add parallel factories accepting an owned surface target implementing the raw display/window handle traits. The target keeps its OS resources valid through surface destruction. |
| `SoftbufferPresenter`, GPU surface and probe | Construct each from the new target. Exercise resize, surface failure, retry and fallback on both hosts. |
| Native controls and materials | Adapt parent-window lookup, child creation and subclass teardown. Keep the current material support report and native/drawn fallbacks. |
| `Host`, cursor mapping and public input helpers | Put winit translations behind the compatibility feature. Inventory public re-exports and existing users before changing signatures. |
| AccessKit trees and actions | Keep the semantic callbacks. Feed them through a Windows platform adapter on the UI thread, with an adapter per window. |

[Host and application callbacks](../../crates/liminalkit-windowing/src/host.rs) · [Software presenter](../../crates/liminalkit-windowing/src/present.rs) · [GPU presenter](../../crates/liminalkit-gpu/src/present.rs) · [Native controls host](../../crates/liminalkit-native/src/host.rs)

The compatibility host now calls `PixelApp::on_window_attached` with a borrowed `WindowHandles` and accepts owned `SurfaceTarget` values through the single- and multi-window surface factories. The GPU and software presenters both accept that target. The materials and controls wrapper uses the borrowed handles for its attachment, while the existing winit callback and factories remain available to callers. The GPU examples exercise the new presenter interface.

First implement the neutral interface **on winit**. Build the tutorial and native/GPU examples through it. Mark consumers of the old callback or factory as requiring the compatibility backend during migration. Preserve single-window, multiple-window and window-service entry points, including creation after the last visible window closes where the service supports it. A backend failure may trigger a fallback before the first window is created. Once native windows exist, report the failure through the host and offer a compatibility restart.

## Win32 lifecycle

The Win32 runner is available on Windows with the `win32-host` feature. Select it through the ordinary facade entry points by disabling default features. Try the same panes app on either host.

```powershell
cargo run -p liminalkit --example panes --no-default-features --features win32-host
cargo run -p liminalkit --example panes
```

The Win32 path presents through softbuffer by default and accepts a custom surface factory. It supports single and multiple windows, single-drain window replacement (`Open` + `Close`), and a producer-backed window service. Desktop smoke tests verify corner hit codes at all eight half-sides, softbuffer presentation, worker wakes, teardown, window replacement, and reopening the service after its last window closes. Integration tests on the winit-free facade (`--no-default-features --features win32-host,native,gpu,accessibility`) additionally verify `App<S>`, `NativeControls` (39/39 checks in `native_selftest`), `NativeMaterials` (22/22 checks in `native_materials --selftest`), and `GpuPresenter` (both opaque and see-through `WS_EX_NOREDIRECTIONBITMAP` + DirectComposition frames).

The native runner applies application cursor, system theme (`on_theme` on startup and `WM_SETTINGCHANGE`), and fullscreen requests. Entering fullscreen covers the current monitor, and leaving restores the prior Win32 placement and frame styles. Live smoke tests verify exact restoration of both normal and maximized windows, a client cursor request, and both installed RGBA window icons. Resource icons are loaded at the window DPI. The drawn grab cursor is separately checked through the native cursor API. [Microsoft window-placement contract](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowplacement)

With `win32-host,accessibility`, each window exposes its tree through the Windows AccessKit adapter. Live Windows UI Automation client tests verified both single-window and two-window discovery, button invocation on the UI thread, closing the focused window while keeping the sibling window accessible, and retiring active accessibility sessions on close and shutdown. Live Narrator traversal and interactive IME composition still need human desktop verification before switching the default. [Microsoft WM_GETOBJECT contract](https://learn.microsoft.com/en-us/windows/win32/winauto/wm-getobject)

On the UI thread, register the class, create the top-level window, attach its state and create the presenter. Have worker wakeups enqueue work and wake the pump. Dispatch from an owned queue at safe points so native reentrancy never gives two mutable borrows of application state. Implement sleep-until-deadline, paint invalidation, close requests, monitor/DPI changes and multi-window routing before adding transient chrome. On destruction, detach accessibility and native children, drop surfaces, then release the last native owner. A late wake addressed to a closed window must be harmless.

For custom frames, retain sizing styles and consult DWM for system frame controls. Use the shared policy for the remaining `WM_NCHITTEST` regions and translate selected corners to native diagonal hit codes. Let Windows run the sizing loop. Observe enter/exit sizing, minimum tracking size, suggested DPI bounds and final client size. Verify system menu, maximize/restore, keyboard sizing, taskbar work area, Snap and caption-button behavior on a real desktop. Handle redraw during the modal sizing loop explicitly. A pump that paints only after the drag ends can pass unit tests and still feel broken. [Microsoft custom frame guidance](https://learn.microsoft.com/en-us/windows/win32/dwm/customframe)

Preserve ordered key transitions, committed text, preedit and candidate positioning, dead keys, focus/modifier resets, file drops, wheel precision and touch cancellation. Use a replayable event trace on both hosts and an actual IME and screen reader on Windows. Record lifecycle, focus, semantic actions and final text for the same task. Make any keyboard-layout or accessibility mismatch a release blocker for the affected feature.

The native input smoke test sends Win32 messages to a live window and checks navigation-key and printable-key down, repeat and up transitions (with scan codes and committed text), `WM_DEADCHAR` suppression followed by composed text, a UTF-16 surrogate pair, exact quarter-notch wheel deltas on each axis (with `after_busy` tracking), ordered Unicode file paths, initial system theme delivery, and IME start, clear and end callbacks. The native IME path reads composition and whole commits through IMM32 and sets the candidate exclusion rectangle from the application's caret. Interactive verification with installed CJK/dead-key input methods remains part of the default-switch gate.

Native touchscreen input uses Win32 pointer contacts and forwards available coalesced samples in chronological order. The host cancels active contacts on capture loss, focus loss, client resize and suspension. Unit tests cover per-contact cancellation, ID reuse, and pressure normalization. On Windows 11 Build 26300 without a virtual touch HID driver, `InjectTouchInput` failed on phase 0 with `ERROR_FILE_NOT_FOUND` (os error 2) even when the test window was exposed on the active desktop, so live touch hardware/driver validation remains pending physical touchscreen hardware.
