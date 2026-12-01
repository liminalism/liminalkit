//! A place to judge text by eye: every text role, both ways of breaking a
//! paragraph, the size ladder through both text paths, paints, tabular
//! figures, glyph coverage up close, and what the typesetter is holding.
//! EXPERIMENTAL, like the typesetting module it shows.
//!
//! ```sh
//! cargo run -p liminalkit --example type_lab
//! cargo run -p liminalkit --example type_lab --features gpu -- --gpu
//! ```
//!
//! With `gpu`, `--gpu` presents through `liminalkit::gpu`: text drawn by
//! role is then recorded and drawn by the GPU from a glyph atlas, and the
//! `label` column of the size ladder is still painted by the CPU, so the
//! two can be compared in one window.
//!
//! `--png PATH` renders one frame without a window (`--2x`, `--dark`,
//! `--hinted` vary it). `--recorded` renders that frame the way a GPU
//! presenter gets it, glyphs recorded, and composites it with the CPU
//! reference: the two files should look the same.
//!
//! Keys: `D` light and dark, `H` vertical hinting, `S` stem darkening,
//! `G` coverage correction, `P` the display profile
//! (`TextRendering::for_device`), Escape quits.

use std::time::Instant;

use liminalkit::effects::theme::{Interaction, MaterialRole, MaterialTheme};
use liminalkit::prelude::*;
use liminalkit::text::typeset::{
    BreakMode, GlyphKey, MaskVariant, TextFill, TextOutline, TextPaint, TextShadow,
};
use liminalkit::text::{Hinting, TextRendering};
use liminalkit::ui::{Materials, TextRole};

const SPECIMEN: i32 = 380;

/// What each role is shown saying.
fn sample(role: TextRole) -> &'static str {
    match role {
        TextRole::Display => "฿25,653.00",
        TextRole::WindowTitle => "Financial overview",
        TextRole::PageTitle => "Outstanding payments",
        TextRole::SectionHeading => "รายได้และค่าใช้จ่าย",
        TextRole::Body => "Review the payments for the selected period.",
        TextRole::BodyEmphasis => "ยอดเงินคงเหลือ ฿25,653.00",
        TextRole::Control => "Export report",
        TextRole::Caption => "Last updated at 15:16",
        TextRole::TableHeader => "AMOUNT DUE",
        TextRole::TableCell => "1,204.50",
        TextRole::Numeric => "0123456789",
        TextRole::Code => "TX-2026-001284",
        TextRole::Status => "Overdue",
        TextRole::Tooltip => "Opens the export dialog",
    }
}

const PARAGRAPH: &str = "Text is set in lines by a typesetter and only then drawn, \
so a paragraph breaks the same way whoever draws it. ข้อความภาษาไทยไม่มีช่องว่าง \
ระหว่างคำ จึงต้องตัดบรรทัดอย่างระมัดระวัง";

struct Lab {
    dark: bool,
    rendering: TextRendering,
    profile: bool,
    started: Option<Instant>,
}

impl Default for Lab {
    fn default() -> Lab {
        Lab {
            dark: false,
            rendering: TextRendering::DEFAULT,
            profile: false,
            started: None,
        }
    }
}

impl Screen for Lab {
    fn title(&self) -> &str {
        "liminalkit type lab"
    }

    fn draw(&mut self, ui: &mut Ui<'_>, ctx: &mut Context) {
        if ctx.key_pressed(KeyInput::Escape) {
            ctx.exit = true;
        }
        if ctx.key_pressed(KeyInput::Character('d')) {
            self.dark = !self.dark;
        }
        if ctx.key_pressed(KeyInput::Character('h')) {
            let next = match self.rendering.hinting {
                Hinting::None => Hinting::Vertical,
                Hinting::Vertical => Hinting::None,
            };
            self.rendering = self.rendering.with_hinting(next);
        }
        if ctx.key_pressed(KeyInput::Character('s')) {
            let next = (self.rendering.stem_darkening + 0.5) % 1.5;
            self.rendering = self.rendering.with_stem_darkening(next);
        }
        if ctx.key_pressed(KeyInput::Character('g')) {
            self.rendering = if self.rendering.corrects_coverage() {
                self.rendering.with_gamma(1.0, 0.0)
            } else {
                self.rendering.with_gamma(1.8, 0.5)
            };
        }
        if ctx.key_pressed(KeyInput::Character('p')) {
            self.profile = !self.profile;
        }
        self.paint(ui);
        // The counter moves once a second.
        ui.input.request_frame();
    }
}

impl Lab {
    /// Everything the lab draws. Apart from `draw` so that a frame can be
    /// rendered without a window or a `Context`.
    fn paint(&mut self, ui: &mut Ui<'_>) {
        self.apply_theme(ui);
        let rendering = if self.profile {
            TextRendering::for_device(ui.theme.body.size, ui.scale.0)
        } else {
            self.rendering
        };
        ui.text.set_rendering(rendering);

        let window = ui.painter.bounds();
        ui.painter.fill_rect(window, ui.theme.panel);
        let content = window.inset(ui.px(18));
        let (specimen, rest) = content.split_left(ui.px(SPECIMEN));
        self.specimen(ui, specimen);
        let rest = rest.split_left(ui.px(18)).1;
        let (paragraphs, rest) = rest.split_top(ui.px(150));
        self.paragraphs(ui, paragraphs);
        let (ladder, rest) = rest.split_top(ui.px(190));
        self.ladder(ui, ladder);
        let (paints, rest) = rest.split_top(ui.px(120));
        self.paints(ui, paints);
        let (figures, coverage) = rest.split_top(ui.px(84));
        self.figures(ui, figures);
        self.coverage(ui, coverage);
        self.status(ui, window);
    }

    fn apply_theme(&mut self, ui: &mut Ui<'_>) {
        let (body, heading) = (ui.theme.body, ui.theme.heading);
        let dark = self.dark;
        let Some(materials) = ui.materials_mut() else {
            return;
        };
        if materials.theme.dark != dark {
            materials.theme = if dark {
                MaterialTheme::DARK
            } else {
                MaterialTheme::LIGHT
            };
        }
        ui.theme = materials.ui_theme(body, heading);
    }

    /// A small heading over a section.
    fn caption(&self, ui: &mut Ui<'_>, area: Rect, value: &str) {
        let paint = TextPaint::solid(ui.theme.text_dim);
        ui.text_painted(area, TextRole::Caption, value, &paint, Align::Left, None);
    }

    /// Every role: its name and size, then its sample.
    fn specimen(&mut self, ui: &mut Ui<'_>, area: Rect) {
        let mut y = area.y;
        for role in TextRole::ALL {
            let style = ui.role_style(role);
            let row = (style.size * 1.5).ceil() as i32;
            let name = format!(
                "{} · {:.0} px",
                role.name(),
                style.size / ui.scale.0.max(1e-3)
            );
            self.caption(ui, Rect::new(area.x, y, area.w, ui.px(16)), &name);
            y += ui.px(15);
            ui.text(Rect::new(area.x, y, area.w, row), role, sample(role));
            y += row + ui.px(5);
        }
    }

    /// One paragraph, broken greedily and balanced.
    fn paragraphs(&mut self, ui: &mut Ui<'_>, area: Rect) {
        let gap = ui.px(18);
        let (left, right) = area.split_left((area.w - gap) / 2);
        let right = right.split_left(gap).1;
        let paint = TextPaint::solid(ui.theme.text);
        for (column, mode, name) in [
            (left, BreakMode::Greedy, "Greedy line breaking"),
            (right, BreakMode::Balanced, "Balanced line breaking"),
        ] {
            let (title, body) = column.split_top(ui.px(18));
            self.caption(ui, title, name);
            ui.painter.push_clip(body);
            ui.paragraph(body, TextRole::Body, PARAGRAPH, &paint, mode);
            ui.painter.pop_clip();
        }
    }

    /// Sizes 9 to 24 logical pixels: the string cache on the left, the
    /// typesetter on the right, each line a third of a pixel further along
    /// than the one above so the subpixel phases all appear.
    fn ladder(&mut self, ui: &mut Ui<'_>, area: Rect) {
        let (title, body) = area.split_top(ui.px(18));
        self.caption(
            ui,
            title,
            "String cache (whole pixels)  |  Typesetter (quarter pixels)",
        );
        let (left, right) = body.split_left(body.w / 2);
        let text = "Hamburgefonstiv ภาษาไทย 0123";
        let colour = ui.theme.text;
        let paint = TextPaint::solid(colour);
        let face = ui.theme.body.face;
        let mut y = body.y;
        for (step, size) in [9.0f32, 10.0, 11.0, 12.0, 13.0, 14.0, 17.0, 20.0, 24.0]
            .into_iter()
            .enumerate()
        {
            let style = ui.text_style(TextStyle::new(face, size));
            let row = ui.text.line_height(style);
            if y + row > body.bottom() {
                break;
            }
            ui.label_styled(
                Rect::new(left.x, y, left.w, row),
                text,
                style,
                colour,
                Align::Left,
            );
            let layout = ui.text.typesetter().line(text, style);
            let x = right.x as f32 + step as f32 / 3.0;
            let top = y as f32 + (row as f32 - layout.height) / 2.0;
            ui.painter.push_clip(right);
            ui.draw_layout(&layout, [x, top], &paint, None);
            ui.painter.pop_clip();
            y += row;
        }
    }

    /// What a paint can do with the same glyphs.
    fn paints(&mut self, ui: &mut Ui<'_>, area: Rect) {
        let (title, body) = area.split_top(ui.px(18));
        self.caption(
            ui,
            title,
            "Paints: gradient, shadow, outline, luminous, on a material",
        );
        let cell = body.w / 5;
        let at = |index: i32| Rect::new(body.x + index * cell, body.y, cell - 8, body.h);
        let ink = ui.theme.text;
        let ground = ui.theme.panel;
        let gradient = TextPaint::filled(TextFill::linear([0.0, 1.0], &[0xffe8_4a2f, 0xff7a_2bd0]));
        let shadow = TextPaint::solid(ink).with_shadow(TextShadow {
            color: 0x9000_0000,
            offset: [0.0, 2.0],
            blur: 3.0,
        });
        let outline = TextPaint::solid(ground).with_outline(TextOutline {
            color: 0xff00_0000 | ink,
            width: 1.25,
        });
        let luminous = TextPaint::solid(0x7df9ff).with_shadow(TextShadow {
            color: 0xc020_d0ff,
            offset: [0.0, 0.0],
            blur: 6.0,
        });
        for (index, (word, paint)) in [("Sales", gradient), ("Lifted", shadow), ("Map", outline)]
            .into_iter()
            .enumerate()
        {
            ui.text_painted(
                at(index as i32),
                TextRole::Display,
                word,
                &paint,
                Align::Left,
                None,
            );
        }
        let screen = at(3).inset(ui.px(6));
        ui.painter.fill_rect(screen, 0x0b1020);
        ui.text_painted(
            screen,
            TextRole::WindowTitle,
            "HUD",
            &luminous,
            Align::Centre,
            None,
        );
        let button = at(4).inset(ui.px(14));
        let drawn = ui.material(button, MaterialRole::PrimaryButton, &Interaction::REST);
        ui.text_on(button, TextRole::Control, "Export", &drawn, Align::Centre);
    }

    /// A counter in proportional and in tabular figures.
    fn figures(&mut self, ui: &mut Ui<'_>, area: Rect) {
        let (title, body) = area.split_top(ui.px(18));
        let has = ui
            .text
            .fonts()
            .face(ui.theme.body.face)
            .has_feature(b"tnum");
        let name = if has {
            "A counter: proportional (Body), tabular (Numeric)"
        } else {
            "A counter: this face has no tnum feature, so both are proportional"
        };
        self.caption(ui, title, name);
        let now = ui.input.now();
        let started = *self
            .started
            .get_or_insert_with(|| now.unwrap_or_else(Instant::now));
        let seconds = now.map_or(0, |now| now.saturating_duration_since(started).as_secs());
        let (left, right) = body.split_left(body.w / 2);
        for (row, value) in [100_001 + seconds * 111, 811_118 + seconds * 111]
            .into_iter()
            .enumerate()
        {
            let value = format!("{value}.00");
            let height = ui.px(26);
            let y = body.y + row as i32 * height;
            let width = ui.px(120);
            for (column, role) in [(left, TextRole::Body), (right, TextRole::Numeric)] {
                let cell = Rect::new(column.x, y, width, height);
                ui.painter.fill_rect(cell, ui.theme.panel_alt);
                let paint = TextPaint::solid(ui.theme.text);
                ui.text_painted(cell, role, &value, &paint, Align::Right, None);
            }
        }
    }

    /// One glyph's coverage at each of the four subpixel phases, enlarged.
    fn coverage(&mut self, ui: &mut Ui<'_>, area: Rect) {
        let (title, body) = area.split_top(ui.px(18));
        self.caption(
            ui,
            title,
            "Coverage of \"a\" at phases 0, 1/4, 1/2, 3/4 (enlarged)",
        );
        let style = ui.theme.body;
        let fonts = ui.text.fonts();
        let Some(glyph) = fonts.face(style.face).glyph_for('a') else {
            return;
        };
        let rendering = ui.text.rendering();
        let zoom = ui.px(5).max(1);
        let ink = ui.theme.text;
        let mut x = body.x;
        for phase in 0..4u8 {
            let key = GlyphKey::new(
                style.face,
                glyph,
                style.size,
                phase,
                0.0,
                &rendering,
                MaskVariant::Plain,
            );
            // Copied out: the painter and the typesetter are both borrowed
            // from the same `Ui`.
            let mask = ui.text.typesetter().mask(key, style.size).clone();
            let width = mask.bitmap.width.max(1) as i32;
            let cells = mask
                .bitmap
                .pixels
                .iter()
                .enumerate()
                .map(|(index, &coverage)| (index as i32 % width, index as i32 / width, coverage));
            for (column, row, coverage) in cells {
                let cell = Rect::new(x + column * zoom, body.y + row * zoom, zoom, zoom);
                if cell.bottom() > body.bottom() || coverage == 0 {
                    continue;
                }
                ui.painter.fill_rect(cell, ui.theme.panel_alt);
                for (dx, dy) in (0..zoom).flat_map(|dy| (0..zoom).map(move |dx| (dx, dy))) {
                    ui.painter.blend(cell.x + dx, cell.y + dy, ink, coverage);
                }
            }
            x += (width + 2) * zoom;
        }
    }

    /// How text is being rendered, and what the caches hold.
    fn status(&mut self, ui: &mut Ui<'_>, window: Rect) {
        let rendering = ui.text.rendering();
        let stats = ui.text.typesetter().stats();
        let line = format!(
            "gamma {:.1} contrast {:.1} · hinting {:?} · darkening {:.1}{} · shaped {} · layouts {} · glyph masks {} ({} KiB) · evictions {}",
            rendering.gamma,
            rendering.contrast,
            rendering.hinting,
            rendering.stem_darkening,
            if self.profile { " (device profile)" } else { "" },
            stats.shaped,
            stats.layouts,
            stats.glyphs,
            stats.glyph_bytes / 1024,
            stats.evictions,
        );
        let bar = Rect::new(
            window.x + ui.px(18),
            window.bottom() - ui.px(24),
            window.w - ui.px(36),
            ui.px(20),
        );
        self.caption(ui, bar, &line);
    }
}

fn theme() -> Theme {
    Theme {
        body: TextStyle::new(liminalkit_test_fonts::LATIN, 14.0),
        heading: TextStyle::new(liminalkit_test_fonts::LATIN, 22.0),
        ..Theme::default()
    }
}

/// Render one frame with no window and write it to `path`. With `recorded`
/// the frame is drawn as a GPU presenter gets it (effects and glyphs
/// recorded, the rest painted into a clear, premultiplied buffer) and put
/// together by the CPU reference a GPU is held to.
fn headless(path: &str, scale: f32, lab: &mut Lab, recorded: bool) {
    use liminalkit::effects::paint::EffectPainter;

    let size = ((1100.0 * scale) as u32, (760.0 * scale) as u32);
    let mut text = TextCache::new(liminalkit_test_fonts::set());
    let mut materials = Materials::new(MaterialTheme::LIGHT);
    let mut kernel = RasterKernel::new();
    let mut input = Input::new();
    let mut content = WindowBuffer::new(size.0, size.1);
    // Twice: the first frame switches the theme, the second is drawn in it.
    for _ in 0..2 {
        content.pixels.fill(0);
        materials.begin_frame(recorded);
        let painter = Painter::new_premultiplied(&mut content);
        let mut ui = Ui::new(
            painter,
            &mut text,
            &mut input,
            theme(),
            Scale(scale),
            &mut kernel,
        )
        .with_smooth_edges(true)
        .with_materials(&mut materials);
        lab.paint(&mut ui);
    }
    let mut out = WindowBuffer::new(size.0, size.1);
    match materials.frame() {
        Some(frame) => {
            println!(
                "recorded {} glyphs in {} runs; atlas holds {} masks on {} rows",
                frame.quads.len(),
                frame.runs.len(),
                frame.atlas.len(),
                frame.atlas.used_rows(),
            );
            frame.composite(
                &content,
                &mut Painter::new_premultiplied(&mut out),
                &mut EffectPainter::new(),
            );
        }
        None => out.pixels.copy_from_slice(&content.pixels),
    }
    liminalkit::raster::png::write(path, &out).expect("write png");
    let stats = text.typesetter().stats();
    println!(
        "wrote {path} ({}x{}); {} shapings, {} layouts, {} glyph masks",
        out.width, out.height, stats.shapings, stats.layout_builds, stats.glyphs
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|arg| arg == flag);
    let mut lab = Lab {
        dark: has("--dark"),
        ..Lab::default()
    };
    if has("--hinted") {
        lab.rendering = lab
            .rendering
            .with_hinting(Hinting::Vertical)
            .with_stem_darkening(0.5);
    }
    if let Some(at) = args.iter().position(|arg| arg == "--png") {
        let path = args
            .get(at + 1)
            .map_or("target/type_lab.png", String::as_str);
        let scale = if has("--2x") { 2.0 } else { 1.0 };
        headless(path, scale, &mut lab, has("--recorded"));
        return;
    }
    let config = WindowConfig::new("liminalkit type lab", 1100.0, 760.0).min_size(900.0, 640.0);
    let app = App::new(lab, liminalkit_test_fonts::set())
        .theme(theme())
        .materials(Materials::new(MaterialTheme::LIGHT))
        .window_title(&config.title);

    #[cfg(feature = "gpu")]
    if has("--gpu") {
        let presenter = liminalkit::gpu::surface_presenter_or_software();
        liminalkit::windowing::run_app_with_surface_presenter(app, config, presenter).expect("run");
        return;
    }
    run_app(app, config).expect("run");
}
