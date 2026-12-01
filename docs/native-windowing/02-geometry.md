# The four-side resize contract

Page 2 of 6 · [Plan overview](README.md)

In TemplarOS, the client rectangle is the stable reference. Its resize band lies outside the client and extends eight logical pixels from each side. Every point in that band selects both a horizontal and a vertical edge. The choice is made once on press. Moving the pointer across a midpoint during the drag keeps the original corner active. Reproduce the rule as a pure function and share its fixtures between the in-app example, the native host and the Windows utility. The upstream geometry file includes the midpoint, margin and priority rules and tests for several frame sizes. [TemplarOS geometry at the inspected revision](https://github.com/liminalism/TemplarOS/blob/1a81c64cd4ebe6c600f18850f81cf7df0de192f8/crates/templar-window/src/geometry.rs)

| Press along | First half | Second half, including the midpoint |
| --- | --- | --- |
| Top, reading left to right | Top left | Top right |
| Bottom, reading left to right | Bottom left | Bottom right |
| Left, reading top to bottom | Top left | Bottom left |
| Right, reading top to bottom | Top right | Bottom right |

For a client spanning x = 100…499 and y = 80…379, a press at (97, 229) grabs top left. One pixel lower grabs bottom left. In the first case, dragging 40 pixels left and 20 up leaves the opposite boundary at (500, 380). Once the minimum width is reached, clamp the moving edge while preserving that anchor. Calculate each proposal from the press rectangle and total pointer displacement. Accumulating rounded movement between frames causes drift on a scaled monitor.

## Input ownership

Represent the window bounds, visible chrome, current pointer and active grab explicitly. Hidden tabs have no input region. Preserve the corner resize squares where a close button could otherwise steal a diagonal press. Visible controls take their own documented regions before the remaining general band. On release, finish once. On capture loss, focus loss, destruction or display removal, retire the gesture and clear the cursor. A subsequent press starts with fresh bounds.

Start the owned-window demo with an interior overlay for title and controls. Revealing a tab damages its old and new pixels and leaves the client's layout dimensions fixed. An ordinary Win32 window only receives hit tests in the region Windows assigns to it. First map the rule to the available native frame or a deliberately reserved frame strip. Measure and label the effective width at each DPI. Keep an exterior compositor band as the reference specification. An owned popup could extend reach later if tests justify the focus and stacking costs.

Offer anywhere-in-content resizing as a separately enabled gesture. A held modifier plus a deliberate press chooses the corner from the pointer's client quadrant. Plain text selection, scrollbar dragging, touch scrolling and native child controls keep their normal behavior when that gesture is inactive. Keep keyboard sizing and system-menu access available when transient chrome is hidden.

## Fixtures to write before Win32 work

Use all eight half-sides, exact midpoints, the four exterior corners, just inside the client and just beyond the band. Repeat with tiny and odd-sized clients, negative screen origins, 100%, 125% and 200% scale, and a monitor seam. Include overlapping windows, a hidden close tab, a revealed close tab beside a resize square and a maximized window. In the in-app host, enable the new policy explicitly on a floating window and preserve the current title-bar layout for existing callers. [Current floating-window implementation](../../crates/liminalkit-windowing/src/windows.rs)
