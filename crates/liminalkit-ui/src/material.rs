//! Materials for the controls: surfaces drawn by `liminalkit-effects`.
//!
//! By default every control here is a flat fill with a border, which costs
//! almost nothing and is right for a kiosk or a Raspberry Pi. A screen that
//! wants lit, shadowed, rounded controls keeps a [`Materials`] beside its
//! other state and hands it to the frame with [`Ui::with_materials`]. The
//! standard controls then draw through it, and the screen can ask for a
//! surface by what it is for with [`Ui::material`].
//!
//! Like `Focus`, a `Materials` is caller-owned and optional: without one,
//! nothing here runs and the controls look exactly as they did.
//!
//! EXPERIMENTAL: the API is new and the looks are tuned by eye.

use std::time::{Duration, Instant};

use liminalkit_effects::frame::EffectFrame;
use liminalkit_effects::geom::{Argb, RectF};
use liminalkit_effects::material::{Border, SurfaceMaterial};
use liminalkit_effects::paint::EffectPainter;
use liminalkit_effects::theme::{Interaction, MaterialRole, MaterialTheme, SystemAppearance};
use liminalkit_effects::transition::{ControlState, Interact, Timing};
use liminalkit_raster::Rect;
use liminalkit_shell::KeyInput;
use liminalkit_text::{Align, TextStyle};

use crate::widget::{Theme, Ui};

/// What a screen keeps to have its controls drawn as materials: the theme,
/// what the system asks for, and the scratch memory drawing needs.
#[derive(Debug)]
pub struct Materials {
    /// The materials for each role. Change its fields freely.
    pub theme: MaterialTheme,
    /// What the person has asked of their system. Reduced transparency and
    /// increased contrast change what each role resolves to.
    pub appearance: SystemAppearance,
    /// How long transitions take; [`Materials::set_appearance`] makes them
    /// instant when motion is to be reduced.
    pub timing: Timing,
    painter: EffectPainter,
    /// The first frame time seen: transitions count from it.
    epoch: Option<Instant>,
    /// This frame's effects, when they are recorded for a GPU.
    pub(crate) frame: EffectFrame,
    pub(crate) recording: bool,
}

impl Materials {
    /// Materials in `theme`, with nothing asked of the system.
    pub fn new(theme: MaterialTheme) -> Materials {
        Materials {
            theme,
            appearance: SystemAppearance::default(),
            timing: Timing::DEFAULT,
            painter: EffectPainter::new(),
            epoch: None,
            frame: EffectFrame::new(),
            recording: false,
        }
    }

    /// Start a frame whose effects are recorded for a GPU presenter and not
    /// painted. The frame's `Painter` must then be premultiplied and its
    /// buffer clear; see [`EffectFrame`]. With `record` false, effects are
    /// painted by the CPU kernels, as they are when this is never called.
    pub fn begin_frame(&mut self, record: bool) {
        self.frame.clear();
        self.recording = record;
    }

    /// Whether this frame's effects are being recorded for a GPU.
    pub fn is_recording(&self) -> bool {
        self.recording
    }

    /// Make the glyph atlas recorded text is packed into `size` texels
    /// square (the default is [`GlyphAtlas::DEFAULT_SIZE`]). Masks already
    /// in it are dropped. Text that does not fit is painted by the CPU, so a
    /// small atlas costs speed and never correctness.
    ///
    /// [`GlyphAtlas::DEFAULT_SIZE`]: liminalkit_effects::glyph::GlyphAtlas::DEFAULT_SIZE
    pub fn set_atlas_size(&mut self, size: u32) {
        self.frame.atlas.resize(size);
    }

    /// What this frame recorded, for the presenter. `None` when effects
    /// were painted.
    pub fn frame(&self) -> Option<&EffectFrame> {
        self.recording.then_some(&self.frame)
    }

    /// Materials for a system appearance: its light or dark theme, its
    /// accent colour, and its motion setting.
    pub fn for_appearance(appearance: SystemAppearance) -> Materials {
        let mut materials = Materials::new(MaterialTheme::for_appearance(&appearance));
        materials.set_appearance(appearance);
        materials
    }

    /// Note a change in what the system asks for. The theme's palette is
    /// left alone, since the application may have set its own; switch it
    /// with [`MaterialTheme::for_appearance`] to follow light and dark.
    pub fn set_appearance(&mut self, appearance: SystemAppearance) {
        self.appearance = appearance;
        self.timing = Timing::for_motion(appearance.reduce_motion);
    }

    /// The frame's time as transitions want it: since the first frame this
    /// saw. `None` when the host has no clock.
    pub fn clock(&mut self, now: Option<Instant>) -> Option<Duration> {
        let now = now?;
        let epoch = *self.epoch.get_or_insert(now);
        Some(now.saturating_duration_since(epoch))
    }

    /// A [`Theme`] in this theme's colours, so that text, rows and the
    /// controls not drawn as materials agree with the ones that are.
    pub fn ui_theme(&self, body: TextStyle, heading: TextStyle) -> Theme {
        let p = &self.theme.palette;
        let mix = |a: Argb, b: Argb, t: f32| {
            let (a, b) = (a.to_f32(), b.to_f32());
            rgb(Argb::from_f32(std::array::from_fn(|c| {
                a[c] + (b[c] - a[c]) * t
            })))
        };
        Theme {
            background: rgb(p.ground),
            panel: rgb(p.surface),
            panel_alt: mix(p.surface, p.ground, 0.5),
            panel_edge: rgb(p.outline),
            text: rgb(p.text),
            text_dim: mix(p.text, p.surface, 0.42),
            alarm: rgb(p.danger),
            alarm_soft: mix(p.surface, p.danger, 0.16),
            good: rgb(p.success),
            good_soft: mix(p.surface, p.success, 0.16),
            accent: rgb(p.accent),
            accent_soft: mix(p.surface, p.accent, 0.16),
            hover: mix(p.surface, p.text, 0.06),
            selection: mix(
                p.surface,
                p.accent,
                if self.theme.dark { 0.34 } else { 0.16 },
            ),
            body,
            heading,
            corner_radius: self.theme.radius.round() as i32,
            ..Theme::default()
        }
    }
}

/// What [`Ui::material`] drew, as far as whatever goes on top needs to know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawn {
    /// The colour for text and icons on the surface, `0xRRGGBB`.
    pub text: u32,
    /// The surface's own colour, `0xRRGGBB`: what text drawn on it is
    /// blended against when the frame's pixels cannot be read, as on a
    /// frame recorded for a GPU.
    pub ground: u32,
    /// How far the surface moved from its rectangle, in device pixels: a
    /// pressed button sinks, and its label goes with it.
    pub offset: (i32, i32),
}

impl Drawn {
    /// `area` moved as the surface was.
    pub fn place(&self, area: Rect) -> Rect {
        area.translate(self.offset.0, self.offset.1)
    }
}

/// How a control that brings its own colours is drawn as a material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Look {
    /// Standing off the page, like a button. `hover` and `press` are 0 to 1.
    Raised { hover: f32, press: f32 },
    /// Recessed into it, like a field or a track.
    Well,
    /// Flat, with a border: a label.
    Flat,
}

/// `0xRRGGBB` of a colour.
fn rgb(color: Argb) -> u32 {
    color.0 & 0x00FF_FFFF
}

impl<'a> Ui<'a> {
    /// Draw this frame's standard controls as materials. See the
    /// [module](self).
    #[must_use]
    pub fn with_materials(mut self, materials: &'a mut Materials) -> Self {
        self.materials = Some(materials);
        self
    }

    /// This frame's materials, if it draws with any.
    pub fn materials(&self) -> Option<&Materials> {
        self.materials.as_deref()
    }

    /// This frame's materials, to change: the theme, the appearance, the
    /// timing.
    pub fn materials_mut(&mut self) -> Option<&mut Materials> {
        self.materials.as_deref_mut()
    }

    /// Whether this frame draws with materials.
    pub fn has_materials(&self) -> bool {
        self.materials.is_some()
    }

    /// The frame's time for transitions, or `None` with no clock or no
    /// [`Materials`].
    pub fn material_clock(&mut self) -> Option<Duration> {
        let now = self.input.now();
        self.materials.as_deref_mut()?.clock(now)
    }

    /// Draw `material` in `rect`: its shadows, then the surface. Works with
    /// or without [`Materials`]; with one, drawing reuses its scratch
    /// memory.
    pub fn paint_material(&mut self, rect: Rect, material: &SurfaceMaterial) {
        let scale = self.scale.0;
        match self.materials.as_deref_mut() {
            Some(materials) if materials.recording => {
                let area = RectF::new(rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32);
                let mut recorded = true;
                for instance in material.instances(area, scale).as_slice() {
                    if !materials.frame.record(&mut self.painter, instance) {
                        materials.painter.paint(&mut self.painter, instance);
                        recorded = false;
                    }
                }
                // The painted frame stays clear where the GPU will draw the
                // surface, so text over it cannot read what it is on: say.
                // A surface mostly see-through says nothing, since its own
                // colour is not what shows.
                let fill = material.fill.color();
                if recorded && fill.alpha() >= 128 {
                    self.text.typesetter().note_ground(rect, rgb(fill));
                }
            }
            Some(materials) => {
                materials
                    .painter
                    .material(&mut self.painter, rect, material, scale);
            }
            None => EffectPainter::new().material(&mut self.painter, rect, material, scale),
        }
    }

    /// Draw the material for `role` in `rect`, as it is being used. Without
    /// [`Materials`] it is drawn in the light theme.
    pub fn material(&mut self, rect: Rect, role: MaterialRole, interaction: &Interaction) -> Drawn {
        let (theme, appearance) = match self.materials.as_deref() {
            Some(materials) => (materials.theme, materials.appearance),
            None => (MaterialTheme::LIGHT, SystemAppearance::default()),
        };
        let material = theme.resolve(role, interaction, &appearance);
        self.paint_material(rect, &material);
        let scale = self.scale.0;
        Drawn {
            text: rgb(theme.text_on(role)),
            ground: rgb(material.fill.color()),
            offset: (
                (material.offset[0] * scale).round() as i32,
                (material.offset[1] * scale).round() as i32,
            ),
        }
    }

    /// A button drawn as `role`, moving smoothly between its looks.
    /// `motion` is the button's own state, kept by the screen. Returns
    /// whether it was pressed this frame.
    pub fn material_button(
        &mut self,
        area: Rect,
        label: &str,
        role: MaterialRole,
        motion: &mut Interact,
    ) -> bool {
        let focused = self.control_focus(area, false);
        #[cfg(feature = "accessibility")]
        self.semantic(
            crate::semantics::Role::Button,
            label,
            area,
            focused,
            None,
            None,
        );
        let state = ControlState {
            hovered: self.input.hovering(area),
            pressed: self.input.pressing(area),
            focused,
            ..ControlState::default()
        };
        let now = self.material_clock();
        let timing = self
            .materials
            .as_deref()
            .map_or(Timing::DEFAULT, |materials| materials.timing);
        let (interaction, moving) = motion.update(now, state, &timing);
        if moving {
            self.input.request_frame();
        }
        let drawn = self.material(area, role, &interaction);
        self.label(drawn.place(area), label, drawn.text, Align::Centre);
        self.input.take_click(area) || (focused && self.activated_by_key())
    }

    /// Whether Enter or Space was pressed, taking the key.
    pub(crate) fn activated_by_key(&mut self) -> bool {
        self.input.consume_keys(|keys| {
            keys.iter()
                .any(|key| matches!(key, KeyInput::Enter | KeyInput::Character(' ')))
        })
    }

    /// A surface in the caller's colours with one of the theme's looks.
    /// `radius` is in device pixels; `None` takes the theme's. Only with
    /// [`Materials`]; returns whether it drew.
    pub(crate) fn styled(
        &mut self,
        rect: Rect,
        radius: Option<i32>,
        fill: u32,
        edge: u32,
        look: Look,
        focused: bool,
    ) -> bool {
        let Some(materials) = self.materials.as_deref() else {
            return false;
        };
        let theme = materials.theme;
        let (fill, edge) = (Argb::rgb(fill), Argb::rgb(edge));
        let mut material = match look {
            Look::Raised { hover, press } => {
                theme.control(fill, edge).hovered(hover).pressed(press)
            }
            Look::Well => theme.well(fill, edge),
            Look::Flat => SurfaceMaterial::new(fill)
                .rounded(theme.radius)
                .border(Border::new(edge, 1.0)),
        };
        if let Some(radius) = radius {
            // Device pixels in; a material's lengths are logical.
            material = material.rounded(radius as f32 / self.scale.0.max(1e-3));
        }
        if focused {
            material = material.focus_ring(theme.palette.accent.with_alpha(190), 1.0);
        }
        if materials.appearance.high_contrast {
            material.border = Some(Border::new(theme.palette.text, 1.0));
        }
        self.paint_material(rect, &material);
        true
    }

    /// The colour of a mark drawn on the accent colour, `0xRRGGBB`: only
    /// with [`Materials`].
    pub(crate) fn on_accent(&self) -> Option<u32> {
        let theme = self.materials.as_deref()?.theme;
        Some(rgb(liminalkit_effects::theme::contrasting(
            theme.palette.accent,
        )))
    }

    /// The face and rim of a knob that rides in a track, `0xRRGGBB`: only
    /// with [`Materials`]. Always light, so it reads on a track of any
    /// colour in either theme.
    pub(crate) fn knob_colours(&self) -> Option<(u32, u32)> {
        self.materials.as_deref()?;
        Some((0xFBFBFC, 0xC9CBD1))
    }

    /// A rounded, bordered surface lifted off the page by `level`, in the
    /// caller's colours: a menu, a popup, a tooltip. Only with
    /// [`Materials`]; returns whether it drew.
    pub(crate) fn lifted(
        &mut self,
        rect: Rect,
        radius: i32,
        fill: u32,
        edge: u32,
        level: f32,
    ) -> bool {
        let Some(materials) = self.materials.as_deref() else {
            return false;
        };
        // `radius` is already device pixels; a material's lengths are logical.
        let logical = radius as f32 / self.scale.0.max(1e-3);
        let strength = (materials.theme.shadow / 0.25).clamp(0.0, 4.0);
        let material = SurfaceMaterial::new(Argb::rgb(fill))
            .rounded(logical)
            .border(Border::new(Argb::rgb(edge), 1.0))
            .elevation(level * strength);
        self.paint_material(rect, &material);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use liminalkit_raster::{Painter, RasterKernel, WindowBuffer};
    use liminalkit_shell::{Input, Scale};
    use liminalkit_test_fonts::{set, LATIN};
    use liminalkit_text::TextCache;

    const W: u32 = 240;
    const H: u32 = 120;
    const BUTTON: Rect = Rect::new(40, 40, 120, 32);

    /// Draw one frame with `draw`, with or without materials, and return
    /// the buffer.
    fn frame(
        materials: Option<&mut Materials>,
        input: &mut Input,
        draw: impl FnOnce(&mut Ui),
    ) -> WindowBuffer {
        let mut buffer = WindowBuffer::new(W, H);
        let mut text = TextCache::new(set());
        let mut kernel = RasterKernel::new();
        let theme = Theme {
            body: TextStyle::new(LATIN, 13.0),
            heading: TextStyle::new(LATIN, 16.0),
            ..Theme::default()
        };
        let mut ui = Ui::new(
            Painter::new(&mut buffer),
            &mut text,
            input,
            theme,
            Scale(1.0),
            &mut kernel,
        );
        if let Some(materials) = materials {
            ui = ui.with_materials(materials);
        }
        ui.painter.clear(0xFFFFFF);
        draw(&mut ui);
        drop(ui);
        buffer
    }

    fn at(buffer: &WindowBuffer, x: i32, y: i32) -> u32 {
        buffer.pixels[(y * W as i32 + x) as usize]
    }

    #[test]
    fn without_materials_a_button_is_drawn_as_it_always_was() {
        let plain = frame(None, &mut Input::new(), |ui| {
            ui.button(BUTTON, "Save");
        });
        let theme = Theme::default();
        assert_eq!(at(&plain, 44, 44), theme.panel & 0xFF_FFFF);
        assert_eq!(at(&plain, 100, 30), 0xFFFFFF, "no shadow, nothing outside");
    }

    #[test]
    fn with_materials_a_button_is_a_raised_surface_with_a_shadow() {
        let mut materials = Materials::new(MaterialTheme::LIGHT);
        let lit = frame(Some(&mut materials), &mut Input::new(), |ui| {
            ui.button(BUTTON, "Save");
        });
        let fill = at(&lit, 46, 56);
        assert!(fill & 0xff > 0xE0, "the light control colour: {fill:#x}");
        let below = at(&lit, 100, 72);
        assert!(below != 0xFFFFFF, "a contact shadow under it: {below:#x}");
        assert_eq!(at(&lit, 40, 40), 0xFFFFFF, "the corner is rounded off");
    }

    #[test]
    fn a_material_button_sinks_when_held_and_asks_for_frames_while_moving() {
        let mut materials = Materials::new(MaterialTheme::LIGHT);
        let mut motion = Interact::new();
        let mut input = Input::new();
        let start = Instant::now();
        input.begin_frame(start);
        frame(Some(&mut materials), &mut input, |ui| {
            ui.material_button(BUTTON, "Add", MaterialRole::PrimaryButton, &mut motion);
        });
        input.end_frame();
        assert!(!input.frame_requested(), "at rest nothing moves");

        input.cursor_moved(100.0, 56.0);
        input.begin_frame(start + Duration::from_millis(500));
        frame(Some(&mut materials), &mut input, |ui| {
            ui.material_button(BUTTON, "Add", MaterialRole::PrimaryButton, &mut motion);
        });
        input.end_frame();
        assert!(input.frame_requested(), "the hover is on its way in");

        input.begin_frame(start + Duration::from_millis(900));
        let hovered = frame(Some(&mut materials), &mut input, |ui| {
            ui.material_button(BUTTON, "Add", MaterialRole::PrimaryButton, &mut motion);
        });
        input.end_frame();
        assert!(!input.frame_requested(), "and then it has arrived");
        let accent = MaterialTheme::LIGHT.palette.accent.0 & 0xFF_FFFF;
        let body = at(&hovered, 46, 56);
        assert!(body != accent && body & 0xff > 0x80, "{body:#x}");
    }

    #[test]
    fn reduced_transparency_draws_a_panel_solid() {
        let mut input = Input::new();
        let mut materials = Materials::new(MaterialTheme::LIGHT);
        let panel = Rect::new(20, 20, 200, 80);
        let draw = |ui: &mut Ui| {
            ui.painter.fill_rect(Rect::new(0, 0, 120, 120), 0x000000);
            ui.material(panel, MaterialRole::Sidebar, &Interaction::REST);
        };
        let see_through = frame(Some(&mut materials), &mut input, draw);
        materials.set_appearance(SystemAppearance {
            reduce_transparency: true,
            reduce_motion: true,
            ..SystemAppearance::default()
        });
        assert_eq!(materials.timing, Timing::INSTANT);
        let solid = frame(Some(&mut materials), &mut input, draw);
        // Over the black half the see-through sidebar is darkened; the
        // solid one is the same colour everywhere.
        assert!(at(&see_through, 60, 60) != at(&see_through, 200, 60));
        assert_eq!(at(&solid, 60, 60), at(&solid, 200, 60));
    }

    #[test]
    fn check_boxes_toggles_badges_and_chrome_buttons_draw_as_materials() {
        use crate::ButtonStyle;
        let style = ButtonStyle {
            text: 0x202020,
            text_active: 0xFFFFFF,
            fill: 0xF4F4F4,
            fill_hover: 0xE8E8E8,
            fill_active: 0x2F6FDE,
            edge: 0xC0C0C0,
            edge_active: 0x1B4F9C,
            radius: 6,
        };
        let draw = |ui: &mut Ui| {
            let body = ui.theme.body;
            let (mut checked, mut on) = (true, true);
            ui.checkbox(Rect::new(10, 10, 100, 20), &mut checked, "Check");
            ui.toggle(Rect::new(10, 40, 100, 20), &mut on, "Toggle");
            ui.badge(
                Rect::new(120, 10, 70, 26),
                "Badge",
                0x105020,
                0xD8F0E0,
                0x80C0A0,
            );
            ui.text_button(
                Rect::new(120, 44, 80, 28),
                "Chrome",
                body,
                style,
                false,
                true,
            );
            ui.pill(
                Rect::new(10, 76, 90, 24),
                "Pill",
                body,
                0x105020,
                0xD8F0E0,
                0x80C0A0,
                false,
            );
        };
        let plain = frame(None, &mut Input::new(), draw);
        let mut materials = Materials::new(MaterialTheme::LIGHT);
        let lit = frame(Some(&mut materials), &mut Input::new(), draw);
        // A pixel near each label's corner: painted when plain, rounded off
        // (still the white page) as a pill-shaped material.
        for (name, x, y) in [("badge", 128, 14), ("pill", 10, 76)] {
            assert_ne!(at(&plain, x, y), 0xFFFFFF, "{name} plain");
            assert_eq!(at(&lit, x, y), 0xFFFFFF, "{name} as a material");
        }
        // The chrome button gains a contact shadow below it.
        assert_eq!(at(&plain, 160, 73), 0xFFFFFF);
        assert_ne!(at(&lit, 160, 73), 0xFFFFFF);
        // The check box and the toggle differ somewhere inside their boxes.
        let differs = |x0: i32, y0: i32| {
            (0..18).any(|d| at(&plain, x0 + d, y0 + d / 2) != at(&lit, x0 + d, y0 + d / 2))
        };
        assert!(differs(10, 12), "check box");
        assert!(differs(10, 42), "toggle");
    }

    #[test]
    fn the_ui_theme_takes_the_palette_s_colours() {
        let materials = Materials::new(MaterialTheme::DARK);
        let body = TextStyle::new(LATIN, 13.0);
        let theme = materials.ui_theme(body, body);
        assert_eq!(theme.panel, 0x26272B);
        assert_eq!(theme.text, 0xF2F2F4);
        assert_eq!(theme.accent, 0x4C8DF6);
        assert_eq!(theme.corner_radius, 7);
    }
}
