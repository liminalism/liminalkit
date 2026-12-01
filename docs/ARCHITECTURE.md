# Architecture

liminalkit is an explicit-state, software-rendered GUI toolkit. This is the map of how a frame is produced, where state lives, and what each crate is responsible for. The README says why; this says how.

## The crates

```
liminalkit            front door: re-exports, prelude, App/Screen adapter, examples
├── liminalkit-game        EXPERIMENTAL layers, layer effects, warped windows; `game` feature  (effects, raster, text, shell, ui)
├── liminalkit-gpu         EXPERIMENTAL wgpu presenter: effects as shaders, see-through windows; `gpu` feature  (effects, shell, windowing)
├── liminalkit-ui          controls, focus, layout, popups     (raster, text, shell, effects)
├── liminalkit-windowing   OS windows via winit + softbuffer, in-app panes and windows  (raster, shell)
├── liminalkit-kms         Linux DRM/KMS + evdev host          (raster, shell, windowing's PixelApp)
├── liminalkit-shell       Input, Scale, Presenter, Clipboard, touch contacts  (raster)
├── liminalkit-effects     EXPERIMENTAL materials by role, effect kernels, tweens and springs  (raster, optional)
├── liminalkit-text        TrueType, OpenType shaping, glyph raster, string cache, typesetting  (raster)
└── liminalkit-raster      WindowBuffer, Painter, Rect, analytic coverage, PNG, SVG icons

liminalkit-test-fonts      Noto Sans + Noto Sans Thai as a FontSet; dev-only, never published  (text)
```

Dependencies point downward only. `raster` and `text` know nothing about windows or input; `shell` is what hosts and applications share; `ui` is the controls over those three; the two hosts sit beside each other and both drive the same `PixelApp`. The facade at the top re-exports everything as `liminalkit::{raster, text, shell, ui, windowing, kms}`.

## A frame

A host (desktop or KMS) owns a `WindowBuffer` of XRGB pixels at the window's device size and calls `PixelApp::render(&mut buffer, scale)` when something needs drawing: input arrived, a `Waker` fired from another thread, or an animation interval elapsed. There is no frame loop while idle.

Inside `render` the application:

1. Lets any open popup claim its input (`Dropdown`, `Menu`, `Overlay::handle_input`) on the frame's `Input`, before anything draws.
2. Builds a `Painter` over the buffer and a `Ui` over the painter, its `TextCache`, the `Input`, its `Theme`, the `Scale` and a `RasterKernel`. `Ui::with_focus` attaches Tab traversal; `Ui::with_semantics` attaches the accessibility collector.
3. Computes rectangles (stateless layout) and calls controls. Each control draws itself and returns what happened: pressed, changed, picked.
4. Draws popups last (`draw`), then calls `Input::end_frame`, which discards unclaimed clicks and keys. Unclaimed input is never carried to the next frame.

`App<S: Screen>` in the facade crate performs steps 2 and 4 and the resource ownership for a `Screen`, whose `before_frame` is step 1 and whose `draw` is step 3. It is a thin `PixelApp`; its source is the reference for writing one by hand.

## Where state lives

In the application's own structs. A control is a function that takes a rectangle and `&mut` to its state. The toolkit keeps no widget tree, no identity map and no per-widget storage:

- Scroll offsets: `ScrollState`, `TableState`.
- Text: `TextFieldState`, `TextAreaState` (caret as a byte offset on a grapheme boundary; the stored UTF-8 is never normalised).
- Selection and tabs: a `usize` or an `Option<Key>` the screen owns.
- Keyboard focus: `Focus<K>`. With the default `K = usize` the draw-order index is the name and `Ui` registers standard controls automatically. With an application enum, `register_id` keeps focus with the named control across insertions and reorders.
- Popups: `Dropdown`, `Menu`, `Overlay` hold open/closed, placement and this frame's claimed keys. A dialog owns its own `Focus`.
- In-app layout: `Panes` and `Windows` hold fractions and rectangles; the application draws into what they report.

The rule for anything new: ownership, allocations and any state kept between frames are visible in the signature.

## Game surfaces (experimental)

`liminalkit-game` is for the case the rest of the toolkit is not: an interface over a scene that changes every frame. It keeps the toolkit's rules and adds one idea, paint rarely and place every frame. A `Layer` owns a `Surface` (a premultiplied buffer painted by an ordinary `Ui`, with its own `Input` in the buffer's coordinates), a `Sheet` (flat on the screen, lying on a sphere, cylinder or plane, or peeling between) and `Effects`. Each frame a layer is turned into a screen-space mesh and a block of uniforms; a `GameFrame` lists the layers in band and z order; and that one list is drawn either by the CPU compositor, through `Painter::draw_textured_mesh`, or by the host's GPU with the reference shader. liminalkit still links no GPU code: the GPU path is data and shader text, and the scalar `effect::shade` and the integer mesh rasterizer are the specification both are held to.

`liminalkit-effects` is how a control gets more than a fill and a border. A screen asks for a surface by role; a `MaterialTheme` resolves the role, the control's hover, press and focus, and the system's appearance settings to a `SurfaceMaterial`; and a material placed on a rectangle becomes a few `Instance`s, fixed blocks of floats. One scalar function, `shade::pixel`, says what a pixel of an instance is. On the software path `EffectPainter` paints instances through `Painter` the moment they are asked for, with shortcuts that are tested for exact equality with that function. With `liminalkit-gpu` presenting, the `App` paints a premultiplied frame and `Materials` records instances into an `EffectFrame` instead, lifting anything already painted under an instance into a tile so that order survives; the presenter draws the tiles and instances with the reference shader, then the frame on top. What the frame leaves clear is see-through in a transparent window, which is where a system material from `liminalkit-native` shows: the Desktop Window Manager's backdrop on Windows, an effect view beneath winit's content view on macOS, a compositor blur region on Linux.

Input goes the other way through the same mesh. `Router` finds the topmost layer the pointer is on by inverting the triangles that were drawn, and delivers the event to that layer's `Input` in its own coordinates, so a button on a window bent over a planet is an ordinary button. It reports whether the interface consumed the event; what it did not consume belongs to the world. The router's state is three caller-chosen layer keys. Every layer, queue, tween and sheet is a value the application owns, and all of them are advanced by host time and settle at once without it. The crate's README has the frame and the GPU contract.

## Units

Every `Rect` a control or the painter takes is in device pixels: the pixels the buffer holds and the pointer reports. Layout is written in logical pixels and converted once at the call site (`Ui::px`, `Ui::rect`, `Scale::rect`). `Theme`'s sizes are logical and each control scales them itself. `Theme`'s two font styles are converted once by `Ui::new` so measuring and drawing share one cache key.

## Layout

Plain functions from a rectangle to rectangles, nothing retained: `vstack`/`hstack` with `Length::{Px, Flex, FlexMin}`, the `Flow` cursor, `Insets`, `place`/`centre`, and `grid`/`grid_visible_range` for identical cells. `Rect::split_*` and arithmetic mix freely with them. There is no constraint solver and no retained layout hierarchy.

## Text

`liminalkit-text` parses TrueType, applies the OpenType GSUB/GPOS lookups the bundled Latin and Thai faces use (ligatures, kerning, mark attachment), rasterises glyphs with the same analytic coverage kernel as vector paths, and caches shaped and rendered strings by `(text, style)`. The application embeds its faces and registers them in a `FontSet` with fallback chains. It is not a full Unicode shaper: unsupported lookups are skipped. Direction marks are never drawn. With the `bidi` feature, `shape` resolves each line with the Unicode Bidirectional Algorithm (`unicode-bidi`), shapes right-to-left runs in reverse with mirrored brackets, and places runs in display order; clusters still index the logical string, so fitting and wrapping are unchanged. Controls measure and edit in logical order, so a caret in right-to-left text sits at the logical prefix's width.

### Typesetting (EXPERIMENTAL)

`liminalkit_text::typeset` separates where glyphs go from how they are drawn. A `Typesetter`, owned by the `TextCache`, keeps three caches, each keyed by what it depends on and nothing else: shaping (text, style), layout (shaping, width, break mode, leading, alignment) and glyph coverage (glyph, size, quarter-pixel phase, hinting, darkening). Measuring stops at the first and rasterises nothing. A `TextLayout` holds lines, glyph positions at full precision, caret stops and vertical metrics, and no pixels; positions are rounded in one place, `Typesetter::place`, which both the CPU painter and the GPU recorder go through. Where a line may break is asked of a `Segmenter` (spaces, zero-width space, soft hyphen and line feeds by default; a Thai dictionary would be another implementation), and which breaks are taken is `BreakMode::Greedy` or `Balanced`. `TextStyle::features` selects optional OpenType features (`tnum`, `zero`, `smcp`, stylistic sets). A `TextPaint` (solid, linear or radial fill, opacity, shadow, outline) is applied when a layout is drawn and is in no cache key.

Paragraphs can be set as a whole. `BreakMode::Optimal` is TeX's total-fit method in its 1979 form: each candidate line has a badness (`100 r^3`, where `r` is the share of its spaces' stretch or shrink it uses) and demerits (`(badness + penalty + 1)^2`, with penalties for hyphens and for two running), and the breaks of least total are found by walking back from each break only as far as a line could still fit. A word space is `Glue`: the face's own space, stretching by half and shrinking by a third, more readily after a sentence. Words break where a `Hyphenator` says, by Liang's pattern method over a language's TeX patterns, which the application supplies; a break offered inside a ligature has the text measured with its ligatures apart. `LayoutOptions::with_justify` shares each line's slack among its spaces in proportion; the last line keeps its own. A line that ends at a soft hyphen or a hyphen point is set with a hyphen. The rules and numbers are cited in the modules from the books they were taken from.

Spacing is policy laid over shaping, and every part of it is asked for. Tracking follows size through a `TrackingCurve`; a line of capitals is spaced out; a face without kerning can be kerned from its outlines (`optical.rs`: the white between two glyphs, averaged over the height they share, against the white between two upright stems, halved, and limited by their nearest points). A layout can hang punctuation outside its measure, letterspace a justified line once its word spaces are spent, move a line down whose ink would touch the one above, and set baselines on a grid. A hung mark stands outside the layout's box; lines are broken as if nothing hung.

The string path is unchanged and stays the default for labels: one cached bitmap per string, placed on whole pixels. Text set through a layout is placed to a quarter of a pixel, so the two can differ by that much in where an edge falls.

`liminalkit-ui` names text by purpose: `TextRole` and `Typography` resolve a role to a style, as `MaterialRole` and `MaterialTheme` do for surfaces, and `Ui::text`, `text_on`, `text_painted`, `paragraph` and `draw_layout` draw through the typesetter, centring a line by its capital height. `liminalkit-text` does not depend on `liminalkit-effects`; `liminalkit-ui` converts between the text fill and the surface fill.

On a frame recorded for a GPU presenter that text is recorded too. `liminalkit-effects::glyph` defines what the CPU and a GPU must agree on, with no knowledge of fonts: a `GlyphAtlas` (one single-channel image the masks are packed into, kept between frames, uploaded by generation and version), a `GlyphQuad` per glyph and a `TextRun` per run as plain blocks with layout tables, and `glyph::pixel`, the scalar specification. `EffectFrame::record_text` lifts what is painted under the glyphs, as `record` does for an instance, and `composite` draws them through `glyph::pixel`. Coverage is corrected by one 256-entry curve per run, chosen on the CPU from the lightness of the text and of what is under it (read from the frame, else the ground colour the caller passes, else the text's opposite), and by nothing else. `liminalkit-gpu` draws the quads with `shaders/text.wgsl` in one call per uninterrupted stretch of text. When the atlas is full the text is painted by the CPU instead and the atlas is emptied at the next frame. A `label` is still painted into the buffer the GPU receives as a texture.

A text role may carry its own `TextRendering` (`TypeStyle::rendering`); the typesetter's rendering is switched for that draw and put back, which drops nothing because every cache that depends on it is keyed by it.

For game layers there is a third way to draw text. `liminalkit_game::vector` keeps a layer's glyphs as outlines (banded quadratic curves, as the Slug algorithm has them) and hands a host the layer's own warp mesh to draw a second time with `vector_wgsl()`, which computes each screen pixel's coverage from the curves. The text is then as sharp as the screen allows however the layer is warped. `VectorText::sample` is the specification; `liminalkit-gpu`'s tests validate the shader and compare it with that on a real adapter, since the game crate links no GPU. It is for transformed text: flat text at small sizes is better served by the rasterizer.

## Rendering

`Painter` draws fills, strokes, rounded rectangles, closed paths under non-zero or even-odd rules, bitmaps and prepared images into the XRGB buffer with a clip stack. Coverage for paths and glyphs comes from one analytic kernel. SIMD paths are checked byte for byte against the scalar specification and can be disabled with `LIMINALKIT_SIMD=scalar`. Cost scales with resolution and redraw area.

## The two hosts

`liminalkit-windowing::run_app` opens a winit window and presents the buffer through softbuffer (or any `Presenter` the application supplies). It tracks the scale factor, forwards keys, IME, pointer, scroll, touch, file drops and theme changes, sleeps until a wake, and with `accessibility` publishes the application's AccessKit tree. `run_windows` shares one event loop between several windows, each with its own `PixelApp`.

`liminalkit-kms::run_kms` runs the same `PixelApp` full screen on a bare Linux display: one copy into a DRM scan-out buffer per frame, paced by the page flip, with evdev multi-touch and no window system. It gives up the keyboard, IME, clipboard, cursor and multiple windows. The application cannot tell which host called it.

## Touch

The application owns hit testing and gesture policy. `on_touch` delivers contacts in device pixels; `TouchState` tracks them and reports pan and pinch; `TouchPointer` turns the first contact into a pointer press for controls that already understand one. The gesture recogniser and scroll physics in `shell` are a separate layer that compiles and is unit-tested but has not been run on a touchscreen.

Wheel and touchpad movement arrives as `shell::scroll::WheelSample` through `PixelApp::on_wheel`: the platform's own unit (120ths of a notch on Windows, lines, or pixels), its phase, the modifiers held and the time the host received it. Nothing is converted or rounded on the way, and `Input` keeps each sample of a frame. From there scrolling is three separable pieces. `shell::scroll::WheelInterpreter` says how far a sample goes: it classes the input from its value, converts it with the caller's own line and page in any unit, and accelerates whole notches by how fast they arrive. `shell::scroll::MotionController` is one axis of position moved over time, with a target that input adds to and a position that closes on it by a formula in elapsed time, so smoothing never changes distance and a recording replays identically at any frame rate. `ui::ScrollState` puts the two behind every control that scrolls, rounds to a whole pixel once a frame for drawing and hit-testing, drives the scrollbar, and routes the wheel between nested regions. An application with its own scroll model uses the interpreter alone; the applications own navigation, the toolkit only says how far and how it looks. Time comes from the host (`PixelApp::on_frame`), never from the clock. It is experimental: the classifier and presets were written against four recordings from one Windows machine, kept in `crates/liminalkit-shell/tests/scroll_traces`, and `scroll_capture` and `scroll_tuning` are the tools for recording and judging more.

## Accessibility

With the `accessibility` feature, `Ui` records every control it draws into a `Semantics` collector (role, label, bounds, focus, value, text selection). The host publishes it through AccessKit after each paint and delivers action requests back, which `Semantics::action` turns into ordinary input: a click at the control's centre, a focus request, a text edit. There is no second widget tree.
