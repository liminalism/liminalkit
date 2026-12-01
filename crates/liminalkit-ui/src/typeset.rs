//! Typography by purpose, and text set glyph by glyph.
//!
//! A screen that writes `label_styled(area, text, some_style, colour, …)`
//! picks a size and a weight again at every call, and two screens pick
//! differently. A [`TextRole`] names what the text is *for*; a
//! [`Typography`] turns the role into a style in one place, as
//! `MaterialRole` and `MaterialTheme` do for surfaces. Improve the
//! typography and every screen that names roles follows.
//!
//! ```ignore
//! ui.text(area, TextRole::SectionHeading, "Outstanding payments");
//! ui.text(row, TextRole::Numeric, "25,653.00");
//! ```
//!
//! Text drawn through here goes through the text crate's typesetter
//! (`liminalkit_text::typeset`) and not the string cache: it is placed to a
//! quarter of a pixel, sits on a baseline centred by the capital height, and
//! takes a [`TextPaint`] (gradient, opacity, shadow, outline). The `label`
//! family is unchanged and remains the cheapest way to draw a static label.
//!
//! When the frame's effects are being recorded for a GPU presenter, this
//! text is recorded too: its glyph masks go into the frame's atlas and the
//! GPU draws them, where a `label` is painted into the buffer the GPU gets
//! as a texture. Both give the same pixels to within the rounding of a blend.
//!
//! EXPERIMENTAL: the roles and their default sizes are a first proposal.

use liminalkit_effects::geom::Argb;
use liminalkit_effects::glyph::{GlyphQuad, TextRun};
use liminalkit_effects::instance::GradientMode;
use liminalkit_effects::material::Fill;
use liminalkit_raster::Rect;
use liminalkit_text::typeset::{
    BreakMode, FillMode, FontFeatures, LayoutOptions, PaintPass, TextFill, TextLayout, TextPaint,
    TrackingCurve, Typesetter,
};
use liminalkit_text::{Align, Feature, TextRendering, TextStyle};

use crate::material::Drawn;
use crate::widget::Ui;

/// What a piece of text is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextRole {
    /// The one large figure or word a screen is about.
    Display,
    /// A window's or dialog's title.
    WindowTitle,
    /// The title of a page within a window.
    PageTitle,
    /// The heading of a section of a page.
    SectionHeading,
    /// Running text.
    Body,
    /// Running text that must stand out from its neighbours.
    BodyEmphasis,
    /// The label on or beside a control.
    Control,
    /// Small supporting text: a timestamp, a hint.
    Caption,
    /// A column heading.
    TableHeader,
    /// A table cell. Its figures are tabular, so columns of numbers align.
    TableCell,
    /// A number that changes or is compared: tabular, lining figures.
    Numeric,
    /// Identifiers and code: tabular figures and a slashed zero.
    Code,
    /// A short status word in a badge or a pill.
    Status,
    /// The text of a tooltip.
    Tooltip,
}

impl TextRole {
    /// Every role, in order.
    pub const ALL: [TextRole; 14] = [
        TextRole::Display,
        TextRole::WindowTitle,
        TextRole::PageTitle,
        TextRole::SectionHeading,
        TextRole::Body,
        TextRole::BodyEmphasis,
        TextRole::Control,
        TextRole::Caption,
        TextRole::TableHeader,
        TextRole::TableCell,
        TextRole::Numeric,
        TextRole::Code,
        TextRole::Status,
        TextRole::Tooltip,
    ];

    /// The role's name, for a specimen or a debug overlay.
    pub fn name(self) -> &'static str {
        match self {
            TextRole::Display => "Display",
            TextRole::WindowTitle => "Window title",
            TextRole::PageTitle => "Page title",
            TextRole::SectionHeading => "Section heading",
            TextRole::Body => "Body",
            TextRole::BodyEmphasis => "Body emphasis",
            TextRole::Control => "Control",
            TextRole::Caption => "Caption",
            TextRole::TableHeader => "Table header",
            TextRole::TableCell => "Table cell",
            TextRole::Numeric => "Numeric",
            TextRole::Code => "Code",
            TextRole::Status => "Status",
            TextRole::Tooltip => "Tooltip",
        }
    }

    fn index(self) -> usize {
        TextRole::ALL
            .iter()
            .position(|role| *role == self)
            .unwrap_or(0)
    }
}

/// How one role is set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeStyle {
    /// Face, size, tracking and font features.
    pub style: TextStyle,
    /// Distance between baselines as a multiple of the size, for paragraphs.
    pub leading: f32,
    /// How this role's glyphs are fitted to the pixel grid and blended.
    /// `None` uses the text cache's own rendering, as every other piece of
    /// text does. Small text and headings want different treatment (see
    /// [`TextRendering::for_device`]), which is what this is for.
    pub rendering: Option<TextRendering>,
}

impl TypeStyle {
    pub const fn new(style: TextStyle, leading: f32) -> TypeStyle {
        TypeStyle {
            style,
            leading,
            rendering: None,
        }
    }

    /// The same style, rendered with `rendering`.
    #[must_use]
    pub const fn with_rendering(self, rendering: TextRendering) -> TypeStyle {
        TypeStyle {
            rendering: Some(rendering),
            ..self
        }
    }
}

/// A style for every [`TextRole`].
///
/// Sizes are in the same unit as the styles it was made from: logical when
/// an application builds one, device pixels in [`Ui::typography`], which the
/// frame converts once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Typography {
    styles: [TypeStyle; 14],
    /// Extra tracking, in ems, for a line set all in capitals.
    capital_spacing: f32,
}

impl Typography {
    /// A typography derived from a body style and a heading style: every
    /// role is one of the two, resized. A screen that sets nothing gets
    /// this from its [`Theme`](crate::Theme), so naming a role never changes
    /// which faces an application uses.
    pub fn from_styles(body: TextStyle, heading: TextStyle) -> Typography {
        let tabular = FontFeatures::TABULAR;
        let sized = |style: TextStyle, factor: f32| style.with_size(style.size * factor);
        let style = |role: TextRole| -> TypeStyle {
            match role {
                TextRole::Display => TypeStyle::new(sized(heading, 1.45), 1.15),
                TextRole::WindowTitle => TypeStyle::new(sized(heading, 1.1), 1.2),
                TextRole::PageTitle => TypeStyle::new(heading, 1.2),
                TextRole::SectionHeading => TypeStyle::new(sized(body, 1.25), 1.3),
                TextRole::Body | TextRole::BodyEmphasis => TypeStyle::new(body, 1.45),
                TextRole::Control => TypeStyle::new(sized(body, 0.94), 1.3),
                TextRole::Caption | TextRole::Tooltip => TypeStyle::new(sized(body, 0.86), 1.35),
                TextRole::TableHeader => TypeStyle::new(
                    TextStyle {
                        tracking: body.tracking + 0.03,
                        ..sized(body, 0.86)
                    },
                    1.3,
                ),
                TextRole::TableCell => TypeStyle::new(body.with_features(tabular), 1.3),
                TextRole::Numeric => TypeStyle::new(
                    body.with_features(tabular.with(Feature::LiningFigures)),
                    1.3,
                ),
                TextRole::Code => TypeStyle::new(
                    sized(body, 0.94).with_features(tabular.with(Feature::SlashedZero)),
                    1.4,
                ),
                TextRole::Status => TypeStyle::new(
                    TextStyle {
                        tracking: body.tracking + 0.02,
                        ..sized(body, 0.86)
                    },
                    1.3,
                ),
            }
        };
        Typography {
            styles: TextRole::ALL.map(style),
            capital_spacing: 0.0,
        }
    }

    /// How `role` is set.
    pub fn get(&self, role: TextRole) -> TypeStyle {
        self.styles[role.index()]
    }

    /// The style `role` sets `text` in: the role's own, with the
    /// [capital spacing](Self::with_capital_spacing) added when the text is
    /// all capitals. What [`Ui::text`] and its kin use for a line.
    pub fn style_for(&self, role: TextRole, text: &str) -> TextStyle {
        let style = self.get(role).style;
        if self.capital_spacing == 0.0 || !liminalkit_text::typeset::is_capitals(text) {
            return style;
        }
        TextStyle {
            tracking: style.tracking + self.capital_spacing,
            ..style
        }
    }

    /// Set `role` differently.
    pub fn set(&mut self, role: TextRole, style: TypeStyle) {
        self.styles[role.index()] = style;
    }

    /// [`set`](Self::set) as a builder.
    #[must_use]
    pub fn with(mut self, role: TextRole, style: TypeStyle) -> Typography {
        self.set(role, style);
        self
    }

    /// Give every role the rendering [`TextRendering::for_device`] suggests
    /// for its size on a display of `scale` device pixels per logical one:
    /// small roles are fitted to the grid and darkened on a 1x display,
    /// headings and everything on a dense display keep their outlines.
    /// Sizes here are taken as logical. A role set afterwards with
    /// [`set`](Self::set) keeps whatever it is given.
    #[must_use]
    pub fn with_device_rendering(mut self, scale: f32) -> Typography {
        for entry in &mut self.styles {
            let rendering = TextRendering::for_device(entry.style.size * scale, scale);
            entry.rendering = Some(rendering);
        }
        self
    }

    /// Space small roles out as small type wants
    /// ([`optical_tracking`](liminalkit_text::typeset::optical_tracking)):
    /// nothing at 10 point and above, a little under it, added to whatever
    /// tracking a role already has. Sizes here are taken as logical.
    #[must_use]
    pub fn with_optical_tracking(mut self) -> Typography {
        for entry in &mut self.styles {
            entry.style.tracking += liminalkit_text::typeset::optical_tracking(entry.style.size);
        }
        self
    }

    /// Track every role by its size along `curve`
    /// ([`TrackingCurve::SCREEN`] opens small roles up and draws headings
    /// together), added to whatever tracking a role already has. Sizes here
    /// are taken as logical, so call it before [`scaled`](Self::scaled).
    ///
    /// [`TrackingCurve::SCREEN`]: liminalkit_text::typeset::TrackingCurve::SCREEN
    #[must_use]
    pub fn with_tracking_curve(mut self, curve: TrackingCurve) -> Typography {
        for entry in &mut self.styles {
            entry.style.tracking += curve.at(entry.style.size);
        }
        self
    }

    /// Space out any line that is all capitals by `ems` more
    /// ([`CAPITAL_TRACKING`] is the books' value), whatever its role: capitals are fitted to stand beside lowercase, and a word of
    /// them alone is too tight. Lowercase and mixed case are never touched.
    /// One-line text only ([`Ui::text`] and its kin), not paragraphs.
    ///
    /// [`CAPITAL_TRACKING`]: liminalkit_text::typeset::CAPITAL_TRACKING
    #[must_use]
    pub fn with_capital_spacing(mut self, ems: f32) -> Typography {
        self.capital_spacing = ems;
        self
    }

    /// Every size multiplied by `factor`: logical to device pixels.
    #[must_use]
    pub fn scaled(mut self, factor: f32) -> Typography {
        for entry in &mut self.styles {
            entry.style.size *= factor;
        }
        self
    }
}

/// A text fill as the effects crate's surface fill: the same four stops,
/// mode and direction.
fn surface_fill(fill: &TextFill) -> Fill {
    Fill {
        stops: fill.stops.map(Argb),
        count: fill.count,
        mode: match fill.mode {
            FillMode::Solid => GradientMode::Solid,
            FillMode::Linear => GradientMode::Linear,
            FillMode::Radial => GradientMode::Radial,
        },
        direction: fill.direction,
    }
}

impl<'a> Ui<'a> {
    /// Set this frame's text roles with `typography`, whose sizes are
    /// logical; the frame converts them to device pixels once, here.
    #[must_use]
    pub fn with_typography(mut self, typography: Typography) -> Self {
        self.typography = typography.scaled(self.scale.0);
        self
    }

    /// The device-pixel style of `role` this frame.
    pub fn role_style(&self, role: TextRole) -> TextStyle {
        self.typography.get(role).style
    }

    /// One line of `role` text in the theme's text colour, left-aligned and
    /// vertically centred in `area`, shortened with an ellipsis if it does
    /// not fit.
    pub fn text(&mut self, area: Rect, role: TextRole, value: &str) {
        let paint = TextPaint::solid(self.theme.text);
        self.text_painted(area, role, value, &paint, Align::Left, None);
    }

    /// One line of `role` text on a surface [`Ui::material`] drew: in the
    /// colour the surface asks of its text, moved as the surface moved, and
    /// with the surface's colour as the ground its edges are blended for.
    pub fn text_on(
        &mut self,
        area: Rect,
        role: TextRole,
        value: &str,
        drawn: &Drawn,
        align: Align,
    ) {
        let paint = TextPaint::solid(drawn.text);
        let area = drawn.place(area);
        self.text_painted(area, role, value, &paint, align, Some(drawn.ground));
    }

    /// One line of `role` text with `paint`, aligned in `area`.
    ///
    /// The line is centred by its capital height, not by its line box, so a
    /// label sits optically centred in a button and lines of different sizes
    /// centred in the same row share a visual middle. `ground` is the colour
    /// under the text where the frame cannot be read (see
    /// [`draw_layout`](Self::draw_layout)).
    pub fn text_painted(
        &mut self,
        area: Rect,
        role: TextRole,
        value: &str,
        paint: &TextPaint,
        align: Align,
        ground: Option<u32>,
    ) {
        if value.is_empty() || area.w <= 0 {
            return;
        }
        let entry = self.typography.get(role);
        let style = self.typography.style_for(role, value);
        let fitted = self.text.truncate(value, area.w, style);
        let layout = self.text.typesetter().line(&fitted, style);
        let x = match align {
            Align::Left => area.x as f32,
            Align::Centre => area.x as f32 + (area.w as f32 - layout.width) / 2.0,
            Align::Right => area.right() as f32 - layout.width,
        };
        // A face with no Latin capitals is centred by most of its ascent.
        let capital = layout.cap_height.unwrap_or(layout.ascent * 0.72);
        let baseline = (area.y as f32 + (area.h as f32 + capital) / 2.0).round();
        let origin = [x, baseline - layout.baseline()];
        self.draw_rendered(entry.rendering, &layout, origin, paint, ground);
    }

    /// [`draw_layout`](Self::draw_layout) with a role's own rendering, if it
    /// has one, put back afterwards. Only the typesetter's rendering is
    /// switched, which drops nothing; the string cache's is left alone.
    fn draw_rendered(
        &mut self,
        rendering: Option<TextRendering>,
        layout: &TextLayout,
        origin: [f32; 2],
        paint: &TextPaint,
        ground: Option<u32>,
    ) {
        let Some(rendering) = rendering else {
            self.draw_layout(layout, origin, paint, ground);
            return;
        };
        let usual = self.text.typesetter().rendering();
        self.text.typesetter().set_rendering(rendering);
        self.draw_layout(layout, origin, paint, ground);
        self.text.typesetter().set_rendering(usual);
    }

    /// One line of `role` text set so that its decimal point stands at
    /// `point_x`, vertically centred in `area`: for a column of numbers
    /// aligned on the point. A value with no digit is set to end there.
    /// Give the role tabular figures ([`TextRole::Numeric`] and
    /// [`TextRole::TableCell`] have them) and the digits line up as well.
    pub fn text_decimal(
        &mut self,
        area: Rect,
        role: TextRole,
        value: &str,
        paint: &TextPaint,
        point_x: i32,
    ) {
        let entry = self.typography.get(role);
        let typesetter = self.text.typesetter();
        let layout = typesetter.line(value, entry.style);
        let before = typesetter
            .decimal_anchor(value, entry.style)
            .unwrap_or(layout.width);
        let capital = layout.cap_height.unwrap_or(layout.ascent * 0.72);
        let baseline = (area.y as f32 + (area.h as f32 + capital) / 2.0).round();
        let origin = [point_x as f32 - before, baseline - layout.baseline()];
        self.draw_rendered(entry.rendering, &layout, origin, paint, None);
    }

    /// A paragraph of `role` text wrapped into `area`'s width, from its top.
    /// Returns the height it takes, in device pixels; nothing is clipped, so
    /// a caller that needs a limit pushes a clip first.
    pub fn paragraph(
        &mut self,
        area: Rect,
        role: TextRole,
        value: &str,
        paint: &TextPaint,
        mode: BreakMode,
    ) -> i32 {
        let entry = self.typography.get(role);
        let options = LayoutOptions::wrapped(area.w.max(1) as f32)
            .with_mode(mode)
            .with_line_height((entry.style.size * entry.leading).round());
        let layout = self.text.typesetter().layout(value, entry.style, &options);
        let origin = [area.x as f32, area.y as f32];
        self.draw_rendered(entry.rendering, &layout, origin, paint, None);
        layout.height.ceil() as i32
    }

    /// The leading a paragraph of `role` text wants at `width` device
    /// pixels: [`leading_for`] its size, its face's x-height and that
    /// measure, in whole pixels. Pass it to
    /// [`LayoutOptions::with_line_height`] for
    /// [`paragraph_with`](Self::paragraph_with).
    ///
    /// [`leading_for`]: liminalkit_text::typeset::leading_for
    pub fn leading_for(&mut self, role: TextRole, width: i32) -> f32 {
        let style = self.typography.get(role).style;
        let face = self.text.fonts().face(style.face);
        let x_height = face.x_height().unwrap_or(face.units_per_em() * 0.48);
        let x_height = x_height * style.size / face.units_per_em();
        liminalkit_text::typeset::leading_for(style.size, x_height, width as f32).round()
    }

    /// A paragraph of `role` text laid out as `options` say, from `area`'s
    /// top-left: for optical margins, letterspacing, a line gap, a
    /// baseline grid, an indent or an alignment the other paragraph calls
    /// do not offer. `options` without a line height gets the role's
    /// leading. Returns the height it takes.
    pub fn paragraph_with(
        &mut self,
        area: Rect,
        role: TextRole,
        value: &str,
        paint: &TextPaint,
        options: LayoutOptions,
    ) -> i32 {
        let entry = self.typography.get(role);
        let leading = (entry.style.size * entry.leading).round();
        let options = options.with_line_height(options.line_height.unwrap_or(leading));
        let layout = self.text.typesetter().layout(value, entry.style, &options);
        let origin = [area.x as f32, area.y as f32];
        self.draw_rendered(entry.rendering, &layout, origin, paint, None);
        layout.height.ceil() as i32
    }

    /// A paragraph of `role` text set as running text: broken for the
    /// paragraph as a whole ([`BreakMode::Optimal`]) and justified to
    /// `area`'s width, the last line left as it falls. Returns the height
    /// it takes. Give long words soft hyphens (U+00AD) where they may
    /// break: a narrow measure with none has loose lines.
    pub fn paragraph_justified(
        &mut self,
        area: Rect,
        role: TextRole,
        value: &str,
        paint: &TextPaint,
    ) -> i32 {
        let entry = self.typography.get(role);
        let options = LayoutOptions::wrapped(area.w.max(1) as f32)
            .with_mode(BreakMode::Optimal)
            .with_justify(true)
            .with_line_height((entry.style.size * entry.leading).round());
        let layout = self.text.typesetter().layout(value, entry.style, &options);
        let origin = [area.x as f32, area.y as f32];
        self.draw_rendered(entry.rendering, &layout, origin, paint, None);
        layout.height.ceil() as i32
    }

    /// Draw a layout with `paint`, its top-left at `origin` (device pixels;
    /// x may be fractional).
    ///
    /// On a frame recorded for a GPU presenter the glyphs are recorded, and
    /// the GPU draws them from the frame's atlas. Otherwise, or when the
    /// atlas is full, the CPU paints them. `ground` is the colour under the
    /// text where the painter cannot read it: over a recorded material the
    /// frame is still clear, so pass the material's colour
    /// ([`Drawn::ground`]) for the coverage curve to be chosen against.
    pub fn draw_layout(
        &mut self,
        layout: &TextLayout,
        origin: [f32; 2],
        paint: &TextPaint,
        ground: Option<u32>,
    ) {
        // What is under the text, read once: recording a layer lifts the
        // painted pixels the next layer would have read.
        let area = Typesetter::paint_area(Typesetter::paint_box(layout, origin));
        let background = self
            .text
            .typesetter()
            .background_over(&self.painter, area, ground);
        for pass in paint.passes() {
            if self.record_pass(layout, origin, &pass, background) {
                continue;
            }
            self.text
                .typesetter()
                .draw_pass(&mut self.painter, layout, origin, &pass, background);
        }
    }

    /// Record one layer of a paint into the frame's effects. Returns `false`
    /// when nothing is being recorded or a mask does not fit the atlas, and
    /// the caller paints the layer.
    fn record_pass(
        &mut self,
        layout: &TextLayout,
        origin: [f32; 2],
        pass: &PaintPass,
        background: Option<u8>,
    ) -> bool {
        let Some(materials) = self.materials.as_deref_mut() else {
            return false;
        };
        if !materials.recording || !self.painter.is_premultiplied() {
            return false;
        }
        let origin = [origin[0] + pass.offset[0], origin[1] + pass.offset[1]];
        let typesetter = self.text.typesetter();
        let atlas = &mut materials.frame.atlas;
        let mut quads: Vec<GlyphQuad> = Vec::with_capacity(layout.glyphs.len());
        let mut fits = true;
        typesetter.place(layout, origin, pass.variant, |placed| {
            let bitmap = &placed.mask.bitmap;
            let slot = atlas.get_or_insert(
                placed.key.pack(),
                bitmap.width as u32,
                bitmap.height as u32,
                &bitmap.pixels,
            );
            match slot {
                Some(slot) => quads.push(GlyphQuad::new(placed.x, placed.y, slot)),
                None => fits = false,
            }
        });
        if !fits {
            return false;
        }
        let span = Typesetter::paint_box(layout, origin);
        let curve = typesetter.curve_against(pass.fill.mean_rgb(), background);
        let run = TextRun::new(&surface_fill(&pass.fill), span, pass.opacity);
        materials
            .frame
            .record_text(&mut self.painter, &run, curve.as_ref(), &quads)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Materials, Theme};
    use liminalkit_effects::material::SurfaceMaterial;
    use liminalkit_effects::paint::EffectPainter;
    use liminalkit_effects::theme::{Interaction, MaterialRole, MaterialTheme};
    use liminalkit_raster::{Painter, RasterKernel, WindowBuffer};
    use liminalkit_shell::{Input, Scale};
    use liminalkit_test_fonts::{set, LATIN};
    use liminalkit_text::typeset::{TextOutline, TextShadow};
    use liminalkit_text::TextCache;

    const W: u32 = 320;
    const H: u32 = 200;

    fn theme() -> Theme {
        Theme {
            body: TextStyle::new(LATIN, 14.0),
            heading: TextStyle::new(LATIN, 22.0),
            ..Theme::default()
        }
    }

    /// A screen that uses every way text can meet a material: on painted
    /// ground, on a surface, as a gradient with a shadow and an outline, and
    /// in a paragraph, with a translucent panel over part of it.
    fn screen(ui: &mut Ui) {
        ui.painter
            .fill_rect(Rect::new(0, 0, 150, H as i32), 0xE6E8EC);
        ui.text(
            Rect::new(8, 6, 140, 24),
            TextRole::SectionHeading,
            "Reports",
        );
        let card = Rect::new(8, 36, 200, 60);
        let drawn = ui.material(card, MaterialRole::PrimaryButton, &Interaction::REST);
        ui.text_on(
            card,
            TextRole::Control,
            "Export ฿25,653.00",
            &drawn,
            Align::Centre,
        );
        let fancy = TextPaint::filled(TextFill::linear([0.0, 1.0], &[0xffd0_102a, 0xff10_30c0]))
            .with_opacity(0.9)
            .with_shadow(TextShadow::CONTACT)
            .with_outline(TextOutline {
                color: 0xffff_ffff,
                width: 1.0,
            });
        ui.text_painted(
            Rect::new(8, 100, 300, 40),
            TextRole::Display,
            "น้ำ Title",
            &fancy,
            Align::Left,
            None,
        );
        // A translucent panel over part of the title: text under a surface.
        // It does not blur what is behind it, because a recorded backdrop
        // reads a margin around itself that the recording has not lifted,
        // and differs from painting in order at its edges whatever is drawn.
        let panel = SurfaceMaterial::new(Argb::rgb(0x2F6FDE).with_alpha(150)).rounded(8.0);
        ui.paint_material(Rect::new(90, 104, 140, 40), &panel);
        ui.paragraph(
            Rect::new(8, 150, 180, 50),
            TextRole::Caption,
            "Review the payments for the selected period.",
            &TextPaint::solid(0x202830),
            BreakMode::Balanced,
        );
    }

    fn run(painter: Painter<'_>, materials: &mut Materials, text: &mut TextCache) {
        let mut kernel = RasterKernel::new();
        let mut input = Input::new();
        let mut ui = Ui::new(painter, text, &mut input, theme(), Scale(1.0), &mut kernel)
            .with_materials(materials);
        screen(&mut ui);
    }

    #[test]
    fn roles_resolve_from_the_theme_and_scale_with_the_frame() {
        let mut buffer = WindowBuffer::new(8, 8);
        let mut text = TextCache::new(set());
        let mut kernel = RasterKernel::new();
        let mut input = Input::new();
        let ui = Ui::new(
            Painter::new(&mut buffer),
            &mut text,
            &mut input,
            theme(),
            Scale(2.0),
            &mut kernel,
        );
        assert_eq!(ui.role_style(TextRole::Body).size, 28.0);
        assert_eq!(ui.role_style(TextRole::PageTitle).size, 44.0);
        assert!(ui.role_style(TextRole::Caption).size < 28.0);
        assert!(ui
            .role_style(TextRole::Numeric)
            .features
            .has(Feature::TabularFigures));
        let custom = Typography::from_styles(theme().body, theme().heading).with(
            TextRole::Body,
            TypeStyle::new(TextStyle::new(LATIN, 10.0), 1.5),
        );
        let ui = ui.with_typography(custom);
        assert_eq!(ui.role_style(TextRole::Body).size, 20.0);
    }

    #[test]
    fn a_role_with_its_own_rendering_is_drawn_with_it_and_leaves_no_trace() {
        use liminalkit_text::Hinting;
        let hinted = TextRendering::DEFAULT
            .with_hinting(Hinting::Vertical)
            .with_stem_darkening(1.0);
        let draw = |typography: Typography| {
            let mut buffer = WindowBuffer::new(200, 40);
            let mut text = TextCache::new(set());
            let mut kernel = RasterKernel::new();
            let mut input = Input::new();
            let mut ui = Ui::new(
                Painter::new(&mut buffer),
                &mut text,
                &mut input,
                theme(),
                Scale(1.0),
                &mut kernel,
            )
            .with_typography(typography);
            ui.text(Rect::new(4, 0, 190, 20), TextRole::Caption, "minimum");
            ui.text(Rect::new(4, 20, 190, 20), TextRole::Body, "minimum");
            drop(ui);
            assert_eq!(text.typesetter().rendering(), TextRendering::DEFAULT);
            assert_eq!(text.rendering(), TextRendering::DEFAULT);
            buffer
        };
        let base = Typography::from_styles(theme().body, theme().heading);
        let caption = base.get(TextRole::Caption).with_rendering(hinted);
        let plain = draw(base);
        let mixed = draw(base.with(TextRole::Caption, caption));
        let (top, bottom) = (0..200 * 20, 200 * 20..200 * 40);
        assert_ne!(plain.pixels[top.clone()], mixed.pixels[top], "the caption");
        assert_eq!(
            plain.pixels[bottom.clone()],
            mixed.pixels[bottom],
            "the body"
        );

        let device = base.with_device_rendering(1.0);
        assert_eq!(
            device.get(TextRole::Caption).rendering.map(|r| r.hinting),
            Some(Hinting::Vertical)
        );
        assert_eq!(
            device.get(TextRole::Display).rendering,
            Some(TextRendering::DEFAULT)
        );
    }

    #[test]
    fn numbers_set_on_the_decimal_point_share_the_column_of_the_point() {
        let mut buffer = WindowBuffer::new(200, 80);
        let mut text = TextCache::new(set());
        let mut kernel = RasterKernel::new();
        let mut input = Input::new();
        let mut ui = Ui::new(
            Painter::new(&mut buffer),
            &mut text,
            &mut input,
            theme(),
            Scale(1.0),
            &mut kernel,
        );
        let ink = TextPaint::solid(0xffffff);
        for (row, value) in ["1,290.5", "25.25", "7"].into_iter().enumerate() {
            let area = Rect::new(0, row as i32 * 24, 200, 24);
            ui.text_decimal(area, TextRole::Numeric, value, &ink, 120);
        }
        drop(ui);
        // Left of the point each row has ink ending just before x = 120;
        // the whole number "7" ends there too.
        let last_ink = |row: usize, from: usize, to: usize| {
            (from..to)
                .rev()
                .find(|&x| (0..24).any(|y| buffer.pixels[(row * 24 + y) * 200 + x] != 0))
        };
        let ends: Vec<usize> = (0..3).map(|row| last_ink(row, 0, 120).unwrap()).collect();
        assert!(
            ends.iter().all(|&end| (114..120).contains(&end)),
            "{ends:?}"
        );
        assert!(
            last_ink(2, 120, 200).is_none(),
            "nothing right of the point for 7"
        );
        assert!(
            last_ink(0, 121, 200).is_some(),
            "the fraction is right of it"
        );

        let plain = Typography::from_styles(TextStyle::new(LATIN, 14.0), theme().heading);
        let small = Typography::from_styles(TextStyle::new(LATIN, 12.0), theme().heading);
        let curved = small.with_tracking_curve(TrackingCurve::SCREEN);
        assert_eq!(curved.get(TextRole::Body).style.tracking, 0.0);
        assert!(curved.get(TextRole::Caption).style.tracking > 0.0);
        assert!(curved.get(TextRole::Display).style.tracking < 0.0);
        let capitals = plain.with_capital_spacing(0.06);
        let body = plain.get(TextRole::Body).style;
        assert_eq!(capitals.style_for(TextRole::Body, "Total"), body);
        assert_eq!(
            capitals.style_for(TextRole::Body, "TOTAL").tracking,
            body.tracking + 0.06
        );
        assert_eq!(plain.style_for(TextRole::Body, "TOTAL"), body);

        let spaced = Typography::from_styles(TextStyle::new(LATIN, 14.0), theme().heading)
            .with_optical_tracking();
        assert_eq!(spaced.get(TextRole::Body).style.tracking, 0.0);
        assert!(spaced.get(TextRole::Caption).style.tracking > 0.0);
    }

    #[test]
    fn a_label_is_centred_by_its_capital_height() {
        let mut buffer = WindowBuffer::new(200, 60);
        let mut text = TextCache::new(set());
        let mut kernel = RasterKernel::new();
        let mut input = Input::new();
        let mut ui = Ui::new(
            Painter::new(&mut buffer),
            &mut text,
            &mut input,
            theme(),
            Scale(1.0),
            &mut kernel,
        );
        ui.text_painted(
            Rect::new(0, 0, 200, 60),
            TextRole::PageTitle,
            "HHH",
            &TextPaint::solid(0xffffff),
            Align::Centre,
            None,
        );
        drop(ui);
        let rows: Vec<usize> = (0..60)
            .filter(|row| {
                buffer.pixels[row * 200..(row + 1) * 200]
                    .iter()
                    .any(|p| *p != 0)
            })
            .collect();
        let (top, bottom) = (rows[0] as i32, *rows.last().unwrap() as i32 + 1);
        assert!(((top + bottom) - 60).abs() <= 2, "ink rows {top}..{bottom}");
        let columns: Vec<usize> = (0..200)
            .filter(|column| (0..60).any(|row| buffer.pixels[row * 200 + column] != 0))
            .collect();
        let (left, right) = (columns[0] as i32, *columns.last().unwrap() as i32 + 1);
        assert!(
            ((left + right) - 200).abs() <= 3,
            "ink columns {left}..{right}"
        );
    }

    #[test]
    fn recorded_text_composites_to_what_the_cpu_paints() {
        // Painted: materials and text straight into a premultiplied frame.
        let mut direct = WindowBuffer::new(W, H);
        let mut text = TextCache::new(set());
        let mut materials = Materials::new(MaterialTheme::LIGHT);
        run(
            Painter::new_premultiplied(&mut direct),
            &mut materials,
            &mut text,
        );

        // Recorded, then composited by the CPU reference.
        let mut content = WindowBuffer::new(W, H);
        let mut materials = Materials::new(MaterialTheme::LIGHT);
        materials.begin_frame(true);
        run(
            Painter::new_premultiplied(&mut content),
            &mut materials,
            &mut text,
        );
        let frame = materials.frame().expect("recording");
        assert!(
            frame.quads.len() > 40,
            "{} glyphs recorded",
            frame.quads.len()
        );
        assert!(frame.atlas.len() > 20);
        let mut composed = WindowBuffer::new(W, H);
        frame.composite(
            &content,
            &mut Painter::new_premultiplied(&mut composed),
            &mut EffectPainter::new(),
        );

        // The text itself is in the recorded frame, not the painted buffer.
        let title = (10 * W + 12) as usize..(26 * W) as usize;
        assert!(content.pixels[title.clone()]
            .iter()
            .all(|pixel| *pixel == 0 || *pixel == 0xFFE6_E8EC || *pixel >> 24 == 0));

        let mut worst = (0, 0usize);
        for (index, (got, want)) in composed.pixels.iter().zip(&direct.pixels).enumerate() {
            for shift in [24, 16, 8, 0] {
                let difference = ((got >> shift) & 0xff).abs_diff((want >> shift) & 0xff);
                if difference > worst.0 {
                    worst = (difference, index);
                }
            }
        }
        let (difference, index) = worst;
        let at = (index as u32 % W, index as u32 / W);
        assert!(
            difference <= 1,
            "recorded and painted text differ by {difference} at {at:?}: {:#010x} against {:#010x}",
            composed.pixels[index],
            direct.pixels[index]
        );
    }

    #[test]
    fn text_recorded_twice_adds_no_masks_and_a_full_atlas_falls_back() {
        let mut content = WindowBuffer::new(W, H);
        let mut text = TextCache::new(set());
        let mut materials = Materials::new(MaterialTheme::LIGHT);
        materials.begin_frame(true);
        run(
            Painter::new_premultiplied(&mut content),
            &mut materials,
            &mut text,
        );
        let (masks, version) = {
            let frame = materials.frame().unwrap();
            (frame.atlas.len(), frame.atlas.version())
        };
        content.pixels.fill(0);
        materials.begin_frame(true);
        run(
            Painter::new_premultiplied(&mut content),
            &mut materials,
            &mut text,
        );
        let frame = materials.frame().unwrap();
        assert_eq!((frame.atlas.len(), frame.atlas.version()), (masks, version));

        // An atlas too small for a heading: the text is painted instead.
        let mut small = Materials::new(MaterialTheme::LIGHT);
        small.set_atlas_size(64);
        small.begin_frame(true);
        let mut content = WindowBuffer::new(W, H);
        {
            let mut kernel = RasterKernel::new();
            let mut input = Input::new();
            let mut ui = Ui::new(
                Painter::new_premultiplied(&mut content),
                &mut text,
                &mut input,
                theme(),
                Scale(4.0),
                &mut kernel,
            )
            .with_materials(&mut small);
            ui.text(Rect::new(0, 0, 320, 200), TextRole::Display, "Wide");
        }
        let frame = small.frame().unwrap();
        assert!(frame.quads.is_empty(), "nothing half-recorded");
        assert!(frame.atlas.overflows() > 0);
        assert!(content.pixels.iter().any(|pixel| *pixel != 0), "painted");
    }
}
