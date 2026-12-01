# Four-side resizing in other Windows programs

Page 3 of 6 · [Plan overview](README.md)

A native LiminalKit window can answer hit tests for its own frame. Explorer, a browser and a third-party editor each own theirs. Deliver a separately launched, opt-in desktop utility for the latter case. It can be prototyped before the native LiminalKit host exists. Its first useful claim is four-side resizing for ordinary resizable top-level windows in the user's interactive Windows session. Publish actual application results alongside that claim.

## Run the armed prototype

```powershell
cargo run -p liminalkit-desktop-resize --locked
```

Focus a restored, resizable window and press **Alt+Shift+R**. Grab the highlighted outer band. Arming expires after eight seconds. Press Escape to cancel, or press the shortcut again to dismiss the overlay. Return to the terminal and press Ctrl+C to exit the utility. Pass `-- --key=Y` to change the shortcut letter, `-- --interior` to arm a one-drag overlay across the foreground client area, or `-- --hold` to show a nonactivating inner-band overlay while holding **Ctrl+Shift** over any exposed eligible window (withdrawing immediately when released before a drag starts, and keeping the overlay strictly beneath overlapping windows).

The prototype uses a single shaped Win32 overlay backed by the shared `liminalkit_shell::resize::ResizeCorner` rules. The visible and input region is a four-side ring in perimeter/hold mode and locks the diagonal cursor for the duration of an active drag. The utility's Windows dependency graph was checked without winit.

### Observed compatibility results (Windows 11 Pro 10.0.26300, 96 DPI / 100% scale)

| Target | Version | DWM border (L, R, B) | Half-sides | Max anchor drift | Min-size clamp | Notes |
| --- | --- | --- | ---: | ---: | --- | --- |
| External Win32 fixture (separate process) | workspace test | standard | 8 / 8 | 0 px | 320×240 (honored) | Fixed-size dialog and maximized window rejected; z-order overlay stayed strictly below overlapping occluder; rapid 12-step reversal, Escape restore, focus retention, and mid-drag exit detection passed. |
| Notepad | 11.2609.11.0 | (5, 5, 5) px | 8 / 8 | 0 px | 332×202 (honored) | Restored cleanly after every half-side drag. |
| File Explorer | 10.0.26100.10068 | (7, 7, 7) px | 8 / 8 | 0 px | 161×243 (honored) | Restored cleanly after every half-side drag. |
| Microsoft Edge (Chromium) | 158.0.4370.45 | (7, 7, 7) px | 8 / 8 | 0 px | 516×90 (honored) | Restored cleanly after every half-side drag. |

Reproduce with `cargo test -p liminalkit-desktop-resize -- --ignored --test-threads=1 --nocapture`. Mixed-DPI scaling, multi-monitor seams, snapped targets, and elevated/fullscreen desktop transitions still require interactive verification on matching hardware.

## First prototype

1. Give the utility an enable switch, a configurable activation shortcut and a visible exit action. Start with an explicit sizing mode for the foreground window, activated by a registered hotkey. Show four narrow, nonactivating affordances around that target. Record a shortcut conflict and let the user pick another binding. This design can be exercised without continuously intercepting the desktop's pointer stream.
2. Resolve the foreground root window when the mode starts. Ignore the utility's own surfaces, the shell desktop, hidden or minimized targets, and transient menus. Read the target's bounds, visible frame and monitor DPI in a consistent coordinate system. Keep the offset between visible and positioning bounds so an invisible Win32 border never becomes a jump on the first drag.
3. Position the four affordances and take the press in one of them. Apply the page 2 half-side rule. Capture the pointer in the utility for the active drag. A second activation mode can show a temporary client-sized input surface for one explicitly armed interior drag. Remove it immediately on completion or cancellation. Check the cursor, focus and the first subsequent client click.
4. From the original positioning bounds, compute a proposed outer rectangle with the opposite corner anchored. Ask Windows to position the target while preserving activation and stacking. Read back the actual bounds. An application may clamp the size, maintain an aspect ratio, or reject movement. Accept the observed geometry and stop on repeated refusal. Limit outstanding requests so a busy target cannot build a backlog. [Microsoft's SetWindowPos contract](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowpos)
5. Dismiss the affordances on release, Escape, foreground change, target destruction, desktop switch or loss of capture. Revalidate target identity before each write because Windows can reuse handles. Escape attempts to restore the starting bounds only while the same target is still eligible. On identity change, release all state immediately.

## Compatibility experiment

Run first against a resizable Win32 fixture in another process where expected bounds, min/max rules and focus events are observable. Then record exact Windows build, app version, scaling and result for Explorer, Notepad, a Chromium browser, a custom-frame editor, and a GPU-rendered window in windowed mode. Include a fixed-size dialog, maximized and snapped targets, a higher-integrity application and fullscreen content as distinct cases. Start with fixed-size, maximized, elevated and fullscreen targets ineligible. For snapped windows, explicitly test whether resizing preserves or exits the arrangement before advertising support.

For each eligible app, exercise both halves of each side, a minimum-size clamp, rapid reversal, cross-monitor movement, Alt-Tab and target closure mid-drag. Pass requires the intended corner, a stationary opposite corner within one physical pixel where constraints permit, usable focus after release, and no interference with an overlapping foreground window. Record “declined”, “constrained”, “lost focus” or “unsupported” separately from success. Leave protected desktops and application-imposed restrictions in place.

The first prototype requires arming a target. The preferred everyday behavior is grabbing any *exposed* side of the window under the pointer with minimal preparation. After the compatibility run, prototype automatic affordances gated by a user-held activation key. Verify overlap and occlusion before showing them, withdraw them immediately on release, and compare time-to-grab with explicit mode. Ship activation-free perimeter handling only if adjacent windows, taskbar edges and popup menus remain reliably clickable. An ordinary desktop utility cannot promise compositor-wide authority over every Windows program.
