# Changelog

One version for the whole workspace. The method is the "Versioning" section
of `CONTRIBUTING.md`: before 1.0 the minor number counts API generations, and
a generation closes when a change lands after which an application had to
edit its own code. None of the versions below were published to crates.io;
applications consumed them from git, which is why they count. The dates are
the commits that closed each generation.

## 0.6.5 (unreleased)

This generation was opened as 0.6.0 and is numbered 0.6.5.

Changed since the first 0.6.5 commit, before any release:

- `LayoutOptions` is `#[non_exhaustive]`: make one with `LINE` or
  `wrapped` and the `with_` methods.
- A layout line's `width` no longer counts the tracking after its last
  letter, so tracked text centres and right-aligns on its ink. Text with
  tracking set through a layout moves by up to half its tracking.
- A class kerning pair whose value is zero now ends the lookup for that
  pair, as the OpenType specification has it.

The Insert key reaches the application.

### Breaking

- `KeyInput` has a new variant, `KeyInput::Insert`, and the windowing host
  delivers the Insert key as it instead of dropping it. A `match` on
  `KeyInput` that lists every variant without a catch-all arm needs one more
  arm. Nothing in the toolkit acts on the key.
- `WindowConfig` has a new public field, `transparent`. Code that builds a
  `WindowConfig` with a struct literal adds `transparent: false`; code that
  uses `WindowConfig::new` is unaffected.
- `Context` has a new public field, `see_through`. Only a test that builds a
  `Context` by hand is affected.
- `TextStyle` has a new public field, `features`. Code that builds a
  `TextStyle` with a struct literal adds `features: FontFeatures::DEFAULT`;
  `TextStyle::new` and `TextStyle::tracked` are unaffected.
- `text::TextRun` has a new public field, `id`, the run's `FaceId`.
- `TextCache::measure` no longer rasterizes, so it no longer adds to
  `TextCache::len` or `bitmap_bytes`; the width it returns is the same.

### Added

- **Experimental: a typesetting module, `liminalkit::text::typeset`.** Where
  glyphs go is decided apart from how they are drawn. A `Typesetter` (owned
  by the `TextCache`, reached with `TextCache::typesetter`) caches shaping,
  layouts and per-glyph coverage in separate layers. `TextLayout` gives
  lines, fractional glyph positions, `caret` and `byte_at` on cluster
  boundaries, and baseline, cap-height and x-height; `Typesetter::metrics`
  adds ink bounds. Paragraphs break `Greedy` or `Balanced`, at places a
  `Segmenter` offers: spaces, ZERO WIDTH SPACE, SOFT HYPHEN and line feeds by
  default, with NO-BREAK SPACE honoured. Thai still breaks between clusters;
  a dictionary is a future `Segmenter`. Glyph masks are cached at four
  horizontal subpixel phases, so text can start at a fractional x.
- **Paragraphs set as a whole, and justified.** From a review of four
  typesetting books (the 1979 TeX book chief among them):
  `BreakMode::Optimal` chooses the breaks that are least bad for the whole
  paragraph (TeX's total-fit method in its 1979 form: badness `100 r^3`,
  demerits `(badness + penalty + 1)^2`, 50 for a hyphen, 3000 for two
  running or one before the last line), and charges a last line of under
  six characters. Word spaces are `typeset::Glue` (the face's space,
  stretching by half and shrinking by a third, more readily after a
  sentence: `space_factor`). `LayoutOptions::with_justify` shares each
  line's slack among its spaces, the last line excepted, and
  `Ui::paragraph_justified` does both. A line that ends at a soft hyphen is
  set with a hyphen (`LayoutLine::hyphenated`); a `Segmenter` may offer
  hyphen points of its own (`BreakOpportunity::hyphen`). The default
  segmenter also breaks after a hyphen or dash between letters.
  `Typesetter::measure_for(style, characters)` gives the width of that many
  characters of running text.
- **Hyphenation.** `typeset::Hyphenator` finds where a word may break by
  Liang's pattern method, from a language's patterns in TeX's format;
  `typeset::Hyphenating` adds those points to any segmenter
  (`Typesetter::set_segmenter`). Two letters stay before a break and three
  go after, words under five letters and words with a capital are left
  whole, and a word with a soft hyphen breaks only there. The crate ships
  no patterns: an application embeds its language's file. TeX's American
  English patterns are in the unpublished fixtures crate for the tests and
  examples, under their own notice.
- **Paragraph indents, decimal columns, typed copy.**
  `LayoutOptions::with_indent` sets each paragraph's first line in.
  `typeset::decimal_split`, `Typesetter::decimal_anchor` and
  `Ui::text_decimal` set a column of numbers on the decimal point.
  `typeset::polish` turns typed quotes, dashes, number ranges and ellipses
  into their typographic forms, for prose an application chooses to pass
  through it; `typeset::space` names the fixed spaces.
  `typeset::optical_tracking` and `Typography::with_optical_tracking` space
  small type out, and `typeset::leading` is the compositors' rule for line
  spacing. None of these is applied unless asked for.
- **Letter spacing.** `typeset::TrackingCurve` is tracking as a table over
  size: `SCREEN` opens type below 12 pixels and draws larger type together
  (Apple's published values for its system face from 6 to 17 points, held
  level beyond), `SMALL_PRINT` is the earlier small-type rule.
  `Typography::with_tracking_curve` applies one to every role.
  `typeset::is_capitals` and `Typography::with_capital_spacing` space out
  any line set all in capitals; `Typography::style_for` is the style a
  role sets a given text in. `Feature::CapitalSpacing` selects a face's own
  `cpsp`.
- **Kerning.** `Feature::Kerning` is on in every feature set and can be
  taken out (`FontFeatures::without`) for columns of figures and code.
  `Feature::OpticalKerning` kerns a face that has no kerning of its own
  from its letters' shapes; a face with kerning keeps its designer's, and
  two figures are never kerned. The shaper now applies single adjustments
  (GPOS 1), mark-to-ligature attachment (5) and chained contextual
  positioning (8, format 3), and the vertical placement in value records.
- **Optical margins.** `LayoutOptions::with_optical_margins` hangs the
  punctuation at a line's ends outside the measure by the share
  `typeset::protrusion` gives each mark; `LayoutLine::hang` says how far.
- **Letterspacing in justification.** `LayoutOptions::with_letterspacing`
  lets a justified line whose word spaces are at their stretch take the
  rest between its letters, up to a cap. A line its spaces can fill is not
  letterspaced. With it a line with no space, Thai for one, can be
  justified.
- **Word-space limits.** `typeset::WordSpace` is how far a justified
  line's spaces may stretch and shrink: `CLOSE` (67% to 150% of the face's
  space, the default and what it was) or `EVEN` (85% to 125%), chosen
  with `LayoutOptions::with_word_space`. It governs justification and
  what `BreakMode::Optimal` counts as a loose line.
- **Line spacing.** `LayoutOptions::with_line_gap` keeps the ink of
  consecutive lines a least distance apart, moving down only a line whose
  marks or descenders would come closer. `LayoutOptions::with_baseline_grid`
  sets baselines on a grid. `typeset::leading_for` and `Ui::leading_for`
  give running text lead by its measure (Felici's rule: the measure in
  picas over the size in points) and more for a face with a large
  x-height. `Ui::paragraph_with` lays a paragraph out with any of
  these. `typeset::CAPITAL_TRACKING` is the books' value for capitals.
- **OpenType feature selection.** `TextStyle::with_features(FontFeatures)`:
  tabular, proportional, lining and old-style figures, fractions, small
  capitals, slashed zero, case-sensitive forms, stylistic sets 1 to 20, and
  ligatures off. `Face::has_feature` says whether a face carries one.
- **Text paints.** `TextPaint`: a solid, linear or radial `TextFill`,
  opacity, a `TextShadow` and a `TextOutline`, applied when a layout is
  drawn. Changing a paint reshapes and rasterizes nothing.
- **Text roles.** `ui::TextRole` (Display, WindowTitle, PageTitle,
  SectionHeading, Body, BodyEmphasis, Control, Caption, TableHeader,
  TableCell, Numeric, Code, Status, Tooltip) and `ui::Typography`, derived
  from `Theme::body` and `Theme::heading` unless `Ui::with_typography` sets
  another. `Ui::text`, `text_on`, `text_painted`, `paragraph` and
  `draw_layout` draw through the typesetter, a line centred by its capital
  height. `Drawn::ground` is the colour of the surface `Ui::material` drew.
- **GPU text.** With a GPU presenter and `Materials`, text drawn through the
  calls above is recorded and drawn by the GPU from a glyph atlas:
  `effects::glyph` (`GlyphAtlas`, `GlyphQuad`, `TextRun`, the scalar
  specification `glyph::pixel`), `EffectFrame::record_text`, `Op::Text`,
  `effects::gpu::text_wgsl`, and a glyph pipeline in `gpu::EffectRenderer`.
  Within one level of 255 of the CPU composite on an NVIDIA adapter over
  Vulkan on one Windows machine; other adapters and systems are not yet
  measured. `label` and the other string calls are painted as before.
- **Rendering per text role.** `ui::TypeStyle::rendering` gives a role its
  own `TextRendering`; `Typography::with_device_rendering(scale)` fills every
  role from `TextRendering::for_device`, so captions can be fitted to the
  grid while headings keep their outlines. Switching rendering drops no
  cache: curves are keyed by gamma and contrast, masks by hinting and
  darkening. Nothing applies it by default.
- `TextRendering::for_device(size_px, scale)`: an opt-in starting point for
  hinting and stem darkening by device pixel size.
- **Experimental: vector text for game layers, `game::vector`.** A layer's
  text drawn by the GPU from its glyph outlines (the Slug algorithm, whose
  patent was dedicated to the public domain in March 2026), so it stays
  sharp on a window that is warped, turned or zoomed. `VectorText` holds the
  outlines as banded quadratic curves and the glyphs placed
  (`push_layout` takes a `TextLayout`); `vector_wgsl()` is the shader and
  `VectorText::sample` its fragment stage in Rust. `Layer::vector_text` and
  `GpuDraw::VectorText` hand it to the host with the layer's own mesh. As
  with the rest of the game crate, liminalkit links no GPU for it; the
  shader is validated, and run on a real adapter against the Rust reference,
  from `liminalkit-gpu`'s tests. Measured against the exact-area rasterizer
  on the test face: straight edges match, a glyph's ink is within 6% at
  12 px and 0.5% at 48 px. The CPU compositor does not draw it, and no host
  in this repository does yet.
- `Face::quadratics` and `sfnt::Outline::quadratics`: a glyph's outline as
  the quadratic curves the font stores.
- `effects::glyph::GlyphAtlas::resize`.
- **Dispersion.** `SurfaceMaterial::dispersion(pixels)`: a refracting
  backdrop bends blue further than red along its rim, the colour fringe of
  thick glass. In the CPU kernel (`shade::backdrop_fringe_at`,
  `shade::fringed`) and in `effects.wgsl`, equal on the one adapter tried.
  It rides in a spare slot of the instance block (`border[3]`), so the
  block's size and layout are unchanged.
- `gpu::render_offscreen(buffer, frame)`: a recorded frame drawn by the
  shaders with no window and read back, for screenshots and checks.
- `Typesetter::note_ground`: a recorded surface says what colour it is, so
  text over it is blended for that colour. `Ui` does this for every
  material it records, which is what makes labels on GPU-drawn buttons
  match the painted ones (they were blended for an unknown background and
  came out up to 33 levels of 255 off at their edges).
  `Materials::is_recording`.
- `Face::cap_height` and `Face::x_height`, measured from the glyphs.
- `cargo run -p liminalkit --example type_lab`: roles, both break modes, the
  size ladder through both text paths, paints, figures, enlarged coverage and
  cache statistics; `--png`, `--2x`, `--dark`, `--hinted`, `--recorded`, and
  `--gpu` with the `gpu` feature.

- **Experimental: surface materials and effects, as a new crate.**
  `liminalkit-effects`, re-exported as `liminalkit::effects`. An application
  asks for a surface by role (`MaterialRole::PrimaryButton`, `Sidebar`,
  `StatusWarning`) and a `MaterialTheme` resolves it to a `SurfaceMaterial`,
  following the control's hover, press and focus and the system's reduced
  transparency and increased contrast. Thirty effects, one method each, listed
  in `effects::catalog`: rounded surfaces, gradients, borders, raised, sunken
  and inset looks, tints, specular edge, gloss, grain; Gaussian drop, contact
  and inner shadows, glow, elevation; focus ring, sliding selection, hover,
  press, ripple, disabled, shimmer, stripes, pulse; backdrop blur, frosted
  glass, scrim, refraction, edge fade. Drawn by CPU kernels that are checked
  pixel for pixel against one scalar specification, `effects::shade::pixel`.
  `cargo run -p liminalkit-effects --example effects_sheet` renders them all.
- `liminalkit::ui::Materials` and `Ui::with_materials`: a screen that keeps a
  `Materials` has its buttons, tabs, text fields, menus, popups and tooltips
  drawn as materials. Without one, every control looks as it did.
  `Ui::material`, `Ui::paint_material` and `Ui::material_button` (which
  animates between looks through a caller-owned `Interact`) draw them
  directly.
- With materials, `badge`, `checkbox`, `toggle`, `text_button`, `segmented`
  and `pill` draw as materials too, in the colours the caller gave them.
  `MaterialTheme::control` and `MaterialTheme::well` give a theme's raised
  and recessed looks in any colours.
- **Experimental: a wgpu presenter, as a new crate.** `liminalkit-gpu`,
  re-exported as `liminalkit::gpu` behind the `gpu` feature (wgpu 30; Rust
  1.87). `App::run_with_presenter(config, gpu::presenter_or_software())`
  draws materials on the GPU from the reference shader in
  `effects::gpu`, and everything else from the CPU-painted frame as a
  texture. Compared with the CPU kernels on six adapter and backend
  combinations on one Windows machine: within one level of 255. With
  `WindowConfig::transparent(true)` the window is see-through where the
  frame is left clear; seen working on Windows 11 with DX12, unverified on
  macOS and Linux.
- `effects::frame::EffectFrame` records a frame's effects in drawing order for
  such a presenter, lifting already-painted pixels into tiles so one content
  texture stays correct; `EffectFrame::composite` is its CPU statement.
  `Presenter::present_frame` and `Presenter::see_through`,
  `PixelApp::on_presenter` and `PixelApp::effects` carry it, all with
  defaults. `Context::see_through` tells a screen its clear pixels show
  through.
- **Experimental: the system's own materials**, in `liminalkit::native`.
  `NativeControls::materials()` gives a `NativeMaterials`: `set_backdrop`
  (Mica and Acrylic on Windows 11, `NSVisualEffectView` on macOS, compositor
  blur on Linux), `set_frame` (dark title bar, corners, border and caption
  colours on Windows 11; dark appearance on macOS), `region` (vibrancy and,
  on macOS 26, Liquid Glass behind a rectangle; blur regions on Linux), and
  `support` for what the running system provides. Windows was exercised by
  `native_materials --selftest` and seen under a GPU-presented sidebar; the
  macOS and Linux backends compile for their targets and have not been run
  on a Mac or on a compositor that blurs.
- `PixelApp::on_appearance` and `Screen::on_appearance` deliver a
  `SystemAppearance`: dark mode, accent colour, reduced motion, reduced
  transparency, increased contrast. Read by `liminalkit::native`'s host on
  Windows (tested), macOS (untested) and, with the new `portal` feature, from
  the XDG desktop portal on Linux (untested on a desktop). An `App` with
  materials applies it to them.
- `App::materials`, `App::window_title`, `App::run_with_presenter`.
- `material_lab` example: every role and effect, the theme's four strengths
  on sliders, the system settings as switches; `--gpu` for the GPU presenter
  and a system backdrop under the sidebar.
- `Painter::over_row` composites a row of premultiplied pixels,
  `Painter::read_row` reads one back, and `Painter::is_premultiplied` is
  public.

### Fixed

- GSUB and GPOS extension lookups (types 7 and 9) are resolved to the lookups
  they wrap. Noto Sans reaches part of its mark positioning through them, and
  it was skipped without a word.
- A recorded backdrop blurs what is painted just outside it. Its blur reads
  a margin past its own bounds, and recording lifted only what was inside
  them, so beside a painted edge a GPU frame was up to 27 levels of 255
  from the same screen painted by the CPU.
- A backdrop that blurs clear ground no longer panics: a blurred sample a
  hair below zero made `effects::shade::saturate` clamp to an upper bound
  under its lower one.
- ZERO WIDTH SPACE and SOFT HYPHEN draw nothing, where they drew the face's
  missing-glyph box or a hyphen.
- A line no longer breaks between a Thai consonant and a vowel written after
  it (ะ า ำ), before ๆ or ฯ, or after a vowel written before its consonant
  (เ แ โ ใ ไ). `text::wrap` follows the same rule. Where Thai words end is
  still not known without a dictionary.

### Changed

- The windowing host tells applications they are exiting, and drops their
  windows, while the event loop is still running, not after it returns.
  `PixelApp::on_exit` is still called exactly once.
- `liminalkit::game::anim` and `liminalkit::game::geom` now live in
  `liminalkit-effects` and are re-exported from the game crate under the same
  paths. They are the same types; no application code changes.

## 0.5.0 (unreleased)

The adoptability generation: the toolkit became something a project other
than the one it was extracted from can pick up.

### Breaking

- Interaction and host lifecycle transitions are explicit (`6ba1d36`):
  `Input` has interaction epochs and `PixelApp` has lifecycle callbacks. A
  host or test that drove `Input` by hand follows the new sequence.
- Every rectangle a control takes is in device pixels; `Theme` sizes are
  logical and the controls scale them (`2d8fbfd`, `ee8b35d`). A layout that
  pre-scaled theme tokens itself now double-scales; use `Ui::rect`,
  `Ui::px` or `Scale::rect` once and pass the result.
- `Focus` is `Focus<K>`; `Focus::new()` with no `Ui` nearby needs a type.
- Popups (`Dropdown`, `Menu`, `Overlay`) claim input in a pre-frame step
  before the `Ui` is built and draw last; under `App` that step is
  `Screen::before_frame`.
- The `test-fonts` feature is gone from `liminalkit-text`, `liminalkit-ui`
  and `liminalkit`. The Noto fixtures live in `liminalkit-test-fonts`, an
  unpublished dev-only crate, so no published crate and no application
  carries them. Applications embed their own faces, as they always should
  have.
- Cross-crate examples moved to the `liminalkit` facade crate;
  `liminalkit-ui` and `liminalkit-windowing` no longer dev-depend on each
  other.
- Direction marks and embeddings (U+200E, U+200F, U+202A..U+202E,
  U+2066..U+2069, U+061C) are never drawn; they used to render as `.notdef`
  boxes.
- Text is drawn with gamma-corrected coverage by default
  (`TextRendering::DEFAULT`: gamma 1.8, contrast 0.5), so glyph edges land
  on different pixel values than before; layout and measurements do not
  change. An application that compares pixels against renders from earlier
  versions, or wants the old look, sets
  `TextCache::set_rendering(TextRendering::UNCORRECTED)`.

- A wheel line is no longer 24 physical pixels. `PixelApp::on_scroll` and
  `ScrollEvent`'s pixel fields now give a notch three lines of 100/3
  logical pixels at the window's scale: 100 logical pixels a notch, the
  same distance on screen at any display scale. An application that
  tuned its own multiplier against the old 24 moves about four times as far
  per notch at 100% scale.
- `App` takes wheel input through `PixelApp::on_wheel` and no longer
  implements `on_scroll`. A host that drove an `App` by calling
  `on_scroll` by hand calls `on_wheel` with a `WheelSample`.
- `ScrollState` is no longer `Eq` (it carries a fraction of a pixel), and
  the table, scroll list and text area move by a wheel *line* of their own
  content: a table by rows, a text area by lines of text, three to a notch.
- `GesturePhase` lives in `liminalkit_shell::scroll`;
  `liminalkit_windowing::GesturePhase` is the same type re-exported.
- A drag no longer ends when the pointer leaves the window.
  `Input::cursor_left` with a button held keeps the button held and the
  cursor reported (the platform goes on delivering both while it has the
  pointer captured); `Input::hovering` is false until the release, after
  which the cursor is gone. Focus loss (`Input::blur`) and
  `Input::cancel_pointer` still end it. Code that relied on leaving the
  window to cancel a drag watches for the release.
- `ScrollState` is no longer plain data: it holds the wheel interpreter and
  a motion controller for each axis, and lives in `liminalkit_ui::scroll`
  (still re-exported from the crate root). With a frame clock
  (`Input::begin_frame`, which `App` supplies) the table, scroll list and
  text area ease a wheel notch in over a few frames, accelerate a spun
  wheel, and ask for those frames themselves; a host that never calls
  `begin_frame` gets the old immediate movement. `ScrollState::reveal`
  measures from where the view is heading.
- `CursorShape` lives in `liminalkit_shell`; `liminalkit_windowing`
  re-exports it. Under `App`, a control's `Input::request_cursor` overrides
  `Context::cursor` for that frame.
- A focused `text_area` follows its caret only when the caret moved, the
  text changed or it has just taken focus. It used to bring the caret back
  into view on every frame, which undid any wheel scroll away from it.

### Added

- **Window icons.** `WindowConfig::icon` takes a `WindowIcon`: straight
  RGBA pixels (X11 and Windows), or `WindowIcon::WindowsResource(ordinal)`,
  which loads an icon compiled into the executable at the small and large
  sizes for the window's scale factor, so Windows picks the matching image
  instead of stretching one. Wayland and macOS take the icon from the desktop
  entry or app bundle and ignore it. The field is additive; code that builds
  `WindowConfig` with a struct literal adds `icon: None`.

- **Experimental: game UI, as a new crate.** `liminalkit-game`, re-exported as
  `liminalkit::game` behind the facade's `game` feature, is an interface over
  a rendered scene. A `Layer` is a `Surface` (a premultiplied buffer the
  ordinary `Ui` paints into, with its own `Input` in its own coordinates), a
  `Sheet` (where that picture goes this frame) and `Effects` (shimmer, flash,
  glow, scanlines, pop). Moving, fading and every effect are done to the
  painted picture, so nothing is repainted to animate. `anim` has `Tween`,
  `Spring`, `Ease` and `Envelope`, driven by host time and settling at once
  when there is no clock; `notify::NoticeQueue` is a notification stack with
  priorities, lifetimes that pause on hover, coalescing and animated
  enter, leave and make-room; `anchor::place` puts a popover beside a moving
  screen point. `input::Router` gives each pointer event to the topmost layer
  it is really on and reports whether the interface took it.
  A `Sheet` can lie on a `Sphere`, `Cylinder` or `Plane` seen through the
  host's camera (`view::View`, with a ready `Pinhole`): a window pinned to a
  planet turns with it, slides over the surface when dragged with the held
  point under the cursor, peels off into a flat window past the horizon, and
  lays back down when dropped. Its controls work throughout, because input is
  carried back through the mesh that was drawn.
  One `GameFrame` is drawn by `composite::composite` on the CPU or by a host's
  GPU from `GameFrame::gpu` and the reference WGSL in `gpu`: textures with
  revisions and damage, meshes, and a 144-byte uniform block. The crate has no
  GPU dependency. With `default-features = false` it needs only `std` and
  keeps animation, effect parameters, notifications, anchoring and geometry.
  Not known: the shader is validated and mirrored in Rust but has not run on a
  GPU from this workspace; durations and fades are judged by eye on one
  desktop; the CPU compositor measured about 13 ms a frame for the example's
  interface at 1280×720, and is a reference and fallback rather than a way to
  run a busy interface at 4K. `cargo run --release -p liminalkit --example
  planet --features game`.
- `liminalkit_raster::mesh`: `Painter::draw_textured_mesh` draws a
  premultiplied buffer through a mesh of screen-space triangles, each vertex
  naming its texel, opacity and light: the one primitive that is not
  axis-aligned. Positions snap to 1/256 px and coverage is by integer edge
  functions under the top-left rule, so a translucent mesh has no doubly
  blended seams; a one-to-one mesh reproduces its texture byte for byte; the
  texture's edge is anti-aliased analytically; optional smaller levels are
  sampled where texels land smaller than pixels.
  `sample_bilinear_premultiplied` is its sampler.
- `Painter::draw_buffer` composites a region of a premultiplied
  `WindowBuffer` at an opacity: an offscreen layer onto a frame.
  `blend::over_span_faded` is its row, and `blend::scale_premultiplied` is now
  public.
- Wheel input arrives whole. `liminalkit_shell::scroll::WheelSample` is one
  wheel or touchpad movement in the unit the platform reported (120ths of a
  notch on Windows, lines, or pixels), with its phase, the modifiers held
  and when the host received it; `PixelApp::on_wheel` delivers it and
  `Input::wheel` collects it. `Input` keeps each sample of a frame rather
  than their sum: `Input::consume_wheel` hands them over one by one,
  `Input::take_scroll_pixels` converts them with the caller's own line and
  page size and rounds nothing, and `Input::take_scroll` is unchanged for
  callers that want the simple form. `ScrollSettings` holds the system's
  lines-per-notch (default three). `ScrollState::scroll_by_precise` moves
  both axes by fractional distances and carries what does not yet make a
  pixel, so a touchpad reporting a third of a pixel a frame scrolls slowly
  instead of not at all; `ScrollState::offset_x` is the horizontal offset.
  `scrollbar_thumb` is the one thumb calculation, in 64-bit arithmetic,
  with a minimum length that follows the display scale. Experimental: not
  yet calibrated against real devices.
- `liminalkit_shell::scroll::WheelTrace` writes wheel samples as text and
  reads them back exactly, and the `scroll_capture` example records what a
  device sends to a file. `WheelTrace::frames` cuts a recording into the
  frames a window redrawing at a given interval would have seen.
- `liminalkit_shell::scroll::WheelInterpreter` says how far a wheel
  movement goes, and nothing else: it holds no position, so an application
  with its own scroll model can use it alone. It classes each sample from
  its value (`InputClass::Notched` for whole notches, `Fine` for fractions,
  `Precise` for pixel or phased input), converts it with the caller's own
  line, page and pixel (`Units`, in any unit: pixels or pages), and
  accelerates whole notches by how quickly they follow one another
  (`Cadence`), never by how large one is. Continuous input is never
  accelerated. `WheelProfile::{precision, natural, accelerated,
  rapid_navigation}` are the presets; Ctrl+wheel comes back as
  `Interpreted::Zoom` unconverted, Shift turns the wheel sideways, and Alt
  multiplies. The classifier and the presets were written against three
  recordings kept in `crates/liminalkit-shell/tests/scroll_traces` (a
  coarse wheel, a finely graded wheel and a precision touchpad on Windows)
  and are otherwise uncalibrated.
- `liminalkit_shell::scroll::MotionController`: one axis of position in any
  unit, moved over time. A wheel movement is added to a target when it
  arrives and the position closes on it by a formula in elapsed time
  (`Smoothing::Exponential`, or `Smoothing::None`), so smoothing changes how
  a scroll looks and never how far it goes, and a recording replays to the
  same positions at any frame rate. Also `nudge` (direct), `jump_to`,
  `animate_to`, `halt`, a speed limit, and a `Ledger` of what was asked for,
  accepted, refused at an end and dropped on reversing.
- The `scroll_tuning` example: a long document driven by the two, with the
  profile, smoothing, lead, device mode and speed limit on the keys, a
  readout of what each wheel movement was taken for, and record and replay.
- Scroll regions. `ScrollState::update` is one frame of anything that
  scrolls: it takes the wheel that belongs to the region, moves, and
  returns the whole-pixel offset to draw and hit-test at. A press on the
  content stops a scroll where it was drawn. `ScrollState::scrollbar` makes
  a bar interactive: the thumb drags one to one, including off the bar and
  out of the window, and a press beside it pages towards the pointer and
  repeats while held; the table's and the list's bars now do both.
  `Ui::scroll_area` scrolls arbitrary content on both axes with bars where
  needed. `ScrollTuning` (kept in the state) sets the wheel profile,
  smoothing, lead, page time, `MiddleButton` (`Pan` by default; `Off`,
  `Autoscroll`, `Both`) and `ScrollBoundary`. Also `animate_to`, `jump_to`,
  `reveal_animated`, `target`, `is_animating`, `halt`.
- Nested regions. `Input::route_wheel` gives the wheel to the region inside
  another even though the outer one draws and asks first, by remembering
  for one frame which regions were drawn. `ScrollBoundary::Auto` (default)
  lets a roll that starts at an inner region's end move the outer one, but
  keeps a roll that runs out part-way where it is; `Contain` never passes
  it on; `Chain` hands the unused distance outward at once.
- `Input`: `is_middle_held`, `take_middle_click`, `middle_press_position`,
  `released` (the button that came up this frame and where),
  `request_cursor`/`take_cursor_request`; `liminalkit_shell::scroll::
  host_time` is the clock samples and frames share.
- `MotionController::fling`: let go at a velocity and coast to a stop the
  controller knows from the moment of launch (`target`), stopping dead at
  an end. `ScrollTuning::fling` (off by default) makes content dragged with
  the pointer carry on when it is let go while moving, and
  `ScrollTuning::drag_pan` makes the left button drag the content like a
  hand tool, with the open and closed hand cursors. There is no overscroll
  in the new controller; `scroll_physics::ScrollAxis` keeps its elastic
  ends for a touch surface that wants them.
- With `liminalkit-native` on Windows the system's wheel settings are read
  (lines per notch, a page per notch, or the wheel off; characters
  sideways) at start-up and whenever they change, and delivered through the
  new `PixelApp::on_scroll_settings`, which `App` passes to `Input`. The
  plain host still assumes three lines. Experimental: a wheel sample is
  marked `SourceHint::Touchpad` when the system says a touchpad sent the
  message. On the one machine tried it said so for none of 89 touchpad
  messages, which matches the documented need for the thread to register
  as touchpad-aware; no registration is done, and the classifier does not
  depend on the hint. Build `scroll_capture` with `--features native` to
  see what a machine reports.
- A clock for anything that moves. `PixelApp::on_frame` is called before
  each `render` with `FrameInfo { now, interval }`, where `interval` is one
  frame of the window's display (from its refresh rate, a sixtieth of a
  second when it does not say). `Input::begin_frame` and `Input::now` carry
  the time to the controls, and `Context::now` and `Context::frame_interval`
  to a `Screen`. `Input::request_frame`, or `Context::request_frame`, asks
  for one more frame; `App` turns that into an `animation_interval` of one
  display frame for as long as something keeps asking and goes back to
  sleeping when nothing does. The KMS host calls `on_frame` too, with the
  panel's frame as the interval (`Pacer::frame`).
- A wheel sample delivered straight after a slow tick or frame is marked
  `after_busy`: it waited in the queue, so its distance in time from its
  neighbours is not how fast the wheel was turning.
- `FrameTimer::record_wheel` and `FrameSnapshot::wheel_to_present`: the time
  from a wheel movement to the frame that showed it, printed with the frame
  log. A `FrameSnapshot` built by hand needs the new field.

- `liminalkit-native`: operating-system controls inside a liminalkit window.
  On Windows, declared buttons, toggles, check boxes, combos, text fields
  and labels are Win32 child controls (through `winsafe`) placed each frame
  at device-pixel rectangles on top of the drawn frame, in the ordinary
  winit window; elsewhere `NativeControls::is_native()` is `false` and the
  application draws them. `liminalkit` feature `native` adds
  `liminalkit::native::{button, toggle, label}`, which place the native
  control or draw liminalkit's. The workspace's `unsafe_code = "forbid"`
  now has one exception: this crate denies unsafe and allows it in its
  Windows-only backend module.

- `CursorShape::Grab` and `CursorShape::Grabbing`: an open and a closed hand
  for something that can be picked up and dragged. Windows has no hand cursor
  (winit maps `Grab` to the four-way move arrows), so the host draws the hands
  itself (`cursors::hand_cursor`), sized to the display scale and redrawn
  when it changes; macOS and Linux use the cursor theme's hands.
- A table cell can show a colour rather than name it:
  `Cell::swatch(text, fill)` (`CellAppearance::Swatch`) draws a small square
  of `fill` at the cell's leading edge and the text after it, and
  `Ui::swatch` draws the same outside a table. A `match` over
  `CellAppearance` needs the new arm.
- The system clipboard works on Windows: `Clipboard` text read, write and
  clear go through the Win32 clipboard (CF_UNICODETEXT) via arboard's
  clipboard-win backend, so Ctrl+V in a `TextFieldState` with an attached
  `ClipboardWorker` pastes there as it does on Linux and macOS. Image copy
  on Windows returns an error that says it is not implemented.
- Text rendering options, `liminalkit_text::TextRendering`, held by the
  `TextCache` (`with_rendering`, `set_rendering`, `rendering`): coverage
  corrected for the sRGB blend against the background each string is drawn
  on (`gamma`, `contrast`); opt-in vertical grid fitting that puts the
  baseline, x-height, cap height and ascender of Latin faces on whole pixels
  and folds small overshoots onto them (`hinting: Hinting::Vertical`); and
  opt-in horizontal stem darkening (`stem_darkening`). `text::render_with`
  and `text::render_shaped_with` rasterize with them. Underneath,
  `liminalkit_raster::gamma` builds the coverage curves, and
  `Painter::blend_coverage_row_mapped`, `Painter::backdrop` and
  `blend::blend_coverage_span_mapped` (with its scalar specification) apply
  them.
- `liminalkit`, the facade crate: re-exports the component crates as
  `liminalkit::{raster, text, shell, ui, windowing, kms}`, a prelude, and
  `App`/`Screen`/`Context`, the short road from a type that draws a screen to
  a running window or a bare display.
- Stateless layout solvers in `liminalkit-ui`: `Length`, `vstack`, `hstack`,
  `Flow`, `Insets`, `Anchor`, `place` and `centre`, beside the existing grids.
- Typed keyboard focus: `Focus<K>` accepts a caller-supplied key so
  conditional and reordered controls keep their focus.
- Modal dialogs and popovers (`Overlay`), context menus (`Menu`), drag and
  drop (`Drag<T>`), and a multi-line text area (`TextAreaState`).
- Unicode bidirectional reordering and bracket mirroring for right-to-left
  text, behind the `bidi` feature of `liminalkit-text`.
- A tutorial (`docs/TUTORIAL.md`, `examples/tutorial.rs`), an architecture
  guide, a contributing guide with the versioning method, a README per
  crate, crates.io metadata on every crate, a headless frame benchmark
  (`examples/frame_bench.rs`), the gallery screenshot in the README, and a
  CI workflow.

## 0.4.0 — 2026-10-28

Renamed from pixelkit to liminalkit (`cccde64`): every crate, path and
import changed. Added `liminalkit-kms`, the Linux DRM/KMS and evdev host, so
the same `PixelApp` runs on a bare display. The README gained the account of
how a screen is composed.

## 0.3.0 — 2026-09-29

The window host left the shell for its own crate, `pixelkit-windowing`
(`593e10d`): a dependant adds the crate and moves its imports. With it came
several OS windows on one event loop, draggable panes and floating in-app
windows. The 2026-10-08 additions (`614c9c6`: more windowing, the clipboard
on every platform, and the controls an operational screen needs) were
additive and belong to this generation.

## 0.2.0 — 2026-09-24

The shell was reworked for a real application (the `legeos-toolkit-additions`
branch, merged in `7492c49`): full text input, IME and scroll phases, and
presenter injection changed `Input` and `PixelApp`; the clipboard and
platform modules arrived; AccessKit accessibility behind a feature;
`Modifiers::logo`/`accel`, `OperationalPalette` and `Theme`; full-screen and
pointer-shape requests; selection on `TextFieldState`; and measured SIMD
coverage merging in the rasterizer.

## 0.1.0 — 2026-08-17

Extracted from `restaurant-pos`/`thai-text` as pixelkit (`d02493c`): raster,
text, shell and ui. The same week brought single-pass cached wrapping, span
blends and shadows; on 2026-08-21 raster images, keyboard focus, form
widgets and grid layout for the LegeOS shell, all additive.
