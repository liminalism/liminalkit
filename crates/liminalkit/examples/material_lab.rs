//! A place to tune materials by eye: every role, every effect, and the
//! four strengths a theme is made of. EXPERIMENTAL, like the effects.
//!
//! ```sh
//! cargo run -p liminalkit --example material_lab
//! cargo run -p liminalkit --example material_lab --features native
//! cargo run -p liminalkit --example material_lab --features gpu -- --gpu
//! ```
//!
//! With `gpu`, `--gpu` presents through `liminalkit::gpu`: the materials
//! are drawn on the GPU, in a transparent window (EXPERIMENTAL).
//!
//! With `native`, the lab follows the system's accent colour, reduced
//! motion, transparency and contrast settings as they change. Without it,
//! the check boxes on the left stand in for those settings.
//!
//! With `gpu`, `--gpu` draws the materials on the GPU in a see-through
//! window; with `native` as well, the sidebar is then the system's own
//! backdrop (Mica on Windows 11) and not a drawn one:
//!
//! ```sh
//! cargo run -p liminalkit --example material_lab --features gpu,native -- --gpu
//! ```
//!
//! `--png PATH` renders one frame without a window (`--2x`, `--dark` and
//! `--panel` vary it).
//!
//! Drag a slider to change depth, edge light, shadow strength or corner
//! radius; `D` switches light and dark; `P` opens a floating panel; Escape
//! quits.

use std::time::Duration;

use liminalkit::effects::catalog::Effect;
use liminalkit::effects::geom::RectF;
use liminalkit::effects::theme::{Interaction, MaterialRole, MaterialTheme, SystemAppearance};
use liminalkit::effects::transition::{phase, Interact, Popup, Slide, Timing};
use liminalkit::prelude::*;
use liminalkit::ui::{Materials, TextFieldState};

const SIDEBAR: i32 = 208;
const PAGES: [&str; 4] = ["Schedule", "Expenses", "Clients", "Reports"];

#[derive(Default)]
struct Lab {
    page: usize,
    page_slide: Slide,
    add: Interact,
    export: Interact,
    delete: Interact,
    panel_button: Interact,
    panel_open: bool,
    panel: Popup,
    note: TextFieldState,
    dark: bool,
    /// Stand-ins for the system's settings, for a host that does not read
    /// them.
    asked: SystemAppearance,
    /// Which slider the pointer is dragging, if any.
    dragging: Option<usize>,
    /// The system's own materials, when the lab runs under `native`.
    #[cfg(feature = "native")]
    system: Option<liminalkit::native::NativeMaterials>,
    /// The sidebar is the system's material this frame, not a drawn one.
    system_sidebar: bool,
}

impl Screen for Lab {
    fn title(&self) -> &str {
        "liminalkit material lab"
    }

    fn on_appearance(&mut self, appearance: &SystemAppearance) {
        self.asked = *appearance;
        self.dark = appearance.dark;
    }

    fn draw(&mut self, ui: &mut Ui<'_>, ctx: &mut Context) {
        if ctx.key_pressed(KeyInput::Escape) {
            ctx.exit = true;
        }
        if ctx.key_pressed(KeyInput::Character('d')) {
            self.dark = !self.dark;
        }
        if ctx.key_pressed(KeyInput::Character('p')) {
            self.panel_open = !self.panel_open;
        }
        self.apply_theme(ui);

        let window = ui.painter.bounds();
        let (side, main) = window.split_left(ui.px(SIDEBAR));
        // Where the window is see-through and the system has a backdrop,
        // the sidebar is left clear for it; the page is always painted.
        self.system_sidebar = self.ask_system(ctx.see_through);
        let ground = if self.system_sidebar { main } else { window };
        ui.painter.fill_rect(ground, ui.theme.panel);
        self.sidebar(ui, side);
        self.page(ui, main);
        self.floating_panel(ui, main);
    }
}

impl Lab {
    /// Keep the materials and the plain theme in step with the lab's
    /// switches.
    fn apply_theme(&mut self, ui: &mut Ui<'_>) {
        let (body, heading) = (ui.theme.body, ui.theme.heading);
        let (dark, asked) = (self.dark, self.asked);
        let Some(materials) = ui.materials_mut() else {
            return;
        };
        let wanted = if dark {
            MaterialTheme::DARK.palette
        } else {
            MaterialTheme::LIGHT.palette
        };
        if materials.theme.dark != dark {
            materials.theme.palette = wanted;
            materials.theme.dark = dark;
        }
        if let Some(accent) = asked.accent {
            materials.theme.palette.accent = accent;
        }
        materials.set_appearance(SystemAppearance { dark, ..asked });
        ui.theme = materials.ui_theme(body, heading);
    }

    /// Ask the system for a backdrop and a frame to match the theme, and
    /// say whether the sidebar should be left clear to show it.
    #[cfg(feature = "native")]
    fn ask_system(&mut self, see_through: bool) -> bool {
        use liminalkit::native::{FrameStyle, NativeMaterial};
        let Some(system) = &self.system else {
            return false;
        };
        system.set_frame(FrameStyle {
            dark: Some(self.dark),
            ..FrameStyle::default()
        });
        let wanted = see_through && system.support().backdrop && !self.asked.reduce_transparency;
        system.set_backdrop(if wanted {
            NativeMaterial::Sidebar
        } else {
            NativeMaterial::None
        });
        wanted
    }

    #[cfg(not(feature = "native"))]
    fn ask_system(&mut self, _see_through: bool) -> bool {
        false
    }

    fn sidebar(&mut self, ui: &mut Ui<'_>, side: Rect) {
        if !self.system_sidebar {
            // Something for the drawn sidebar's blur to look through.
            let accent = ui.theme.accent;
            ui.painter
                .fill_rect(Rect::new(side.x, side.y, side.w, ui.px(120)), accent);
            ui.material(side, MaterialRole::Sidebar, &Interaction::REST);
        }

        let pad = ui.px(12);
        let row_h = ui.px(30);
        let inner = side.inset(pad);
        ui.heading(Rect::new(inner.x, inner.y, inner.w, row_h), "Salon");

        // The chosen page: one surface that slides between the rows.
        let (gap, step) = (ui.px(8), row_h + ui.px(2));
        let row = move |index: usize| {
            Rect::new(
                inner.x,
                inner.y + row_h + gap + step * index as i32,
                inner.w,
                row_h,
            )
        };
        let chosen = row(self.page);
        let target = RectF::new(
            chosen.x as f32,
            chosen.y as f32,
            chosen.w as f32,
            chosen.h as f32,
        );
        let now = ui.material_clock();
        let timing = ui.materials().map_or(Timing::DEFAULT, |m| m.timing);
        let (at, moving) = self.page_slide.update(now, target, &timing);
        if moving {
            ui.input.request_frame();
        }
        let at = Rect::new(
            at.x.round() as i32,
            at.y.round() as i32,
            at.w.round() as i32,
            at.h.round() as i32,
        );
        ui.material(at, MaterialRole::Selected, &Interaction::REST);
        for (index, name) in PAGES.iter().enumerate() {
            let area = row(index);
            let colour = ui.theme.text;
            ui.label(area.inset(ui.px(8)), name, colour, Align::Left);
            if ui.input.take_click(area) {
                self.page = index;
            }
        }

        // The theme's four strengths.
        let top = row(PAGES.len()).y + ui.px(20);
        let names = [
            "Surface depth",
            "Illuminated edge",
            "Shadow strength",
            "Corner radius",
        ];
        for (index, name) in names.iter().enumerate() {
            let area = Rect::new(inner.x, top + ui.px(44) * index as i32, inner.w, ui.px(40));
            self.slider(ui, index, name, area);
        }

        // What the system would ask.
        let top = top + ui.px(44) * names.len() as i32 + ui.px(8);
        let (line, tall) = (ui.px(26), ui.px(22));
        let check = move |index: i32| Rect::new(inner.x, top + line * index, inner.w, tall);
        ui.checkbox(check(0), &mut self.dark, "Dark");
        ui.checkbox(check(1), &mut self.asked.reduce_motion, "Reduce motion");
        ui.checkbox(
            check(2),
            &mut self.asked.reduce_transparency,
            "Reduce transparency",
        );
        ui.checkbox(check(3), &mut self.asked.high_contrast, "Increase contrast");
    }

    /// One of the four strengths, as a track and a knob.
    fn slider(&mut self, ui: &mut Ui<'_>, index: usize, name: &str, area: Rect) {
        // Each strength's range, and where it lives in the theme.
        let range = [(0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 16.0)][index];
        let Some(theme) = ui.materials().map(|m| m.theme) else {
            return;
        };
        let mut value = [theme.depth, theme.edge, theme.shadow, theme.radius][index];

        let (caption, rest) = area.split_top(ui.px(18));
        let track = Rect::new(rest.x, rest.y + ui.px(7), rest.w, ui.px(6));
        let grab = Rect::new(rest.x, rest.y, rest.w, rest.h);
        if ui.input.is_held() && self.dragging.is_none() && ui.input.pressing(grab) {
            self.dragging = Some(index);
        }
        if !ui.input.is_held() {
            self.dragging = None;
        }
        if let (Some(dragged), Some((x, _))) = (self.dragging, ui.input.cursor()) {
            if dragged == index {
                let t = ((x - track.x) as f32 / track.w.max(1) as f32).clamp(0.0, 1.0);
                value = range.0 + (range.1 - range.0) * t;
            }
        }
        if let Some(materials) = ui.materials_mut() {
            let theme = &mut materials.theme;
            *[
                &mut theme.depth,
                &mut theme.edge,
                &mut theme.shadow,
                &mut theme.radius,
            ][index] = value;
        }

        let shown = if index == 3 {
            format!("{name}  {value:.0} px")
        } else {
            format!("{name}  {:.0}%", value * 100.0)
        };
        let colour = ui.theme.text_dim;
        ui.label(caption, &shown, colour, Align::Left);
        ui.material(track, MaterialRole::Input, &Interaction::REST);
        let t = (value - range.0) / (range.1 - range.0);
        let knob = ui.px(16);
        let x = track.x + ((track.w - knob) as f32 * t).round() as i32;
        let held = Interaction {
            press: if self.dragging == Some(index) {
                1.0
            } else {
                0.0
            },
            ..Interaction::REST
        };
        ui.material(
            Rect::new(x, track.y + (track.h - knob) / 2, knob, knob),
            MaterialRole::SecondaryButton,
            &held,
        );
    }

    fn page(&mut self, ui: &mut Ui<'_>, main: Rect) {
        let pad = ui.px(20);
        let inner = main.inset(pad);
        let (toolbar, rest) = inner.split_top(ui.px(34));

        // Buttons that move between their looks.
        let buttons = hstack(
            toolbar,
            ui.px(10),
            &[
                Length::Px(ui.px(128)),
                Length::Px(ui.px(92)),
                Length::Px(ui.px(92)),
                Length::Px(ui.px(128)),
            ],
        );
        ui.material_button(
            buttons[0],
            "Add expense",
            MaterialRole::PrimaryButton,
            &mut self.add,
        );
        ui.material_button(
            buttons[1],
            "Export",
            MaterialRole::SecondaryButton,
            &mut self.export,
        );
        ui.material_button(
            buttons[2],
            "Delete",
            MaterialRole::DestructiveButton,
            &mut self.delete,
        );
        if ui.material_button(
            buttons[3],
            "Floating panel",
            MaterialRole::SecondaryButton,
            &mut self.panel_button,
        ) {
            self.panel_open = !self.panel_open;
        }

        // Status labels and a field.
        let (labels, rest) = rest.inset_top(ui.px(16)).split_top(ui.px(26));
        let cells = hstack(
            labels,
            ui.px(8),
            &[
                Length::Px(ui.px(84)),
                Length::Px(ui.px(104)),
                Length::Px(ui.px(84)),
                Length::Px(ui.px(240)),
            ],
        );
        for (cell, (role, text)) in cells.iter().zip([
            (MaterialRole::StatusSuccess, "Paid"),
            (MaterialRole::StatusWarning, "Pending"),
            (MaterialRole::StatusError, "Overdue"),
        ]) {
            let drawn = ui.material(*cell, role, &Interaction::REST);
            ui.label(*cell, text, drawn.text, Align::Centre);
        }
        ui.text_field(&mut self.note, cells[3], "Note", false, false);

        // Every effect, moving where it moves.
        let (caption, grid) = rest.inset_top(ui.px(18)).split_top(ui.px(22));
        ui.heading(caption, "Effects");
        let now = ui.material_clock();
        let cycle = phase(now, Duration::from_millis(2600));
        let theme = ui.materials().map_or(MaterialTheme::LIGHT, |m| m.theme);
        let columns = 5;
        let (cell_w, cell_h) = (grid.w / columns, ui.px(74));
        let mut animated = false;
        for (index, effect) in Effect::ALL.into_iter().enumerate() {
            let (column, line) = (index as i32 % columns, index as i32 / columns);
            let (x, y) = (grid.x + column * cell_w, grid.y + ui.px(8) + line * cell_h);
            if effect.shows_behind() {
                let (accent, warm) = (ui.theme.accent, ui.theme.alarm);
                ui.painter
                    .fill_rect(Rect::new(x, y, ui.px(48), ui.px(22)), accent);
                ui.painter.fill_rect(
                    Rect::new(x + ui.px(64), y + ui.px(18), ui.px(44), ui.px(22)),
                    warm,
                );
                let ink = ui.theme.text;
                ui.label(
                    Rect::new(x + ui.px(20), y, cell_w, ui.px(40)),
                    "14:30",
                    ink,
                    Align::Left,
                );
            }
            let cell = RectF::new(
                (x + ui.px(6)) as f32,
                (y + ui.px(6)) as f32,
                (cell_w - ui.px(40)) as f32,
                ui.px(30) as f32,
            );
            let sample = effect.sample(&theme, cell, cycle);
            let rect = Rect::new(
                sample.rect.x.round() as i32,
                sample.rect.y.round() as i32,
                sample.rect.w.round() as i32,
                sample.rect.h.round() as i32,
            );
            ui.paint_material(rect, &sample.material);
            let colour = ui.theme.text_dim;
            ui.label(
                Rect::new(x + ui.px(6), y + ui.px(42), cell_w, ui.px(18)),
                effect.name(),
                colour,
                Align::Left,
            );
            animated |= effect.is_animated();
        }
        let still = ui.materials().is_some_and(|m| m.appearance.reduce_motion);
        if animated && !still {
            ui.input.request_frame();
        }
    }

    fn floating_panel(&mut self, ui: &mut Ui<'_>, main: Rect) {
        let now = ui.material_clock();
        let timing = ui.materials().map_or(Timing::DEFAULT, |m| m.timing);
        let frame = self.panel.update(now, self.panel_open, &timing);
        if frame.animating {
            ui.input.request_frame();
        }
        if !frame.visible {
            return;
        }
        let theme = ui.materials().map_or(MaterialTheme::LIGHT, |m| m.theme);
        let appearance = ui
            .materials()
            .map_or(SystemAppearance::default(), |m| m.appearance);
        let scrim = theme
            .resolve(MaterialRole::Scrim, &Interaction::REST, &appearance)
            .opacity(frame.opacity);
        ui.paint_material(main, &scrim);

        let size = (ui.px(320), ui.px(170));
        let rest = RectF::new(
            (main.x + (main.w - size.0) / 2) as f32,
            (main.y + (main.h - size.1) / 2) as f32,
            size.0 as f32,
            size.1 as f32,
        );
        let placed = frame.place(rest);
        let rect = Rect::new(
            placed.x.round() as i32,
            placed.y.round() as i32,
            placed.w.round() as i32,
            placed.h.round() as i32,
        );
        let panel = theme
            .resolve(MaterialRole::FloatingPanel, &Interaction::REST, &appearance)
            .opacity(frame.opacity);
        ui.paint_material(rect, &panel);
        if frame.opacity >= 1.0 {
            let inner = rect.inset(ui.px(18));
            let (title, body) = inner.split_top(ui.px(26));
            ui.heading(title, "Floating panel");
            let colour = ui.theme.text_dim;
            ui.label(
                body.split_top(ui.px(22)).0,
                "Blurred behind, lifted, bordered. Press P to close.",
                colour,
                Align::Left,
            );
        }
        if ui.input.take_click(main) && !rect.contains_point(ui.input.cursor()) {
            self.panel_open = false;
        }
    }
}

/// Small conveniences the lab wants on a type it does not own.
trait RectExt {
    fn inset_top(self, by: i32) -> Rect;
    fn contains_point(self, point: Option<(i32, i32)>) -> bool;
}

impl RectExt for Rect {
    fn inset_top(self, by: i32) -> Rect {
        self.split_top(by).1
    }

    fn contains_point(self, point: Option<(i32, i32)>) -> bool {
        point.is_some_and(|(x, y)| self.contains(x, y))
    }
}

/// Render one frame with no window and write it to `path`: the look of the
/// lab at rest, for a check that needs no display.
fn headless(path: &str, scale: f32, dark: bool, panel: bool) {
    use liminalkit::windowing::PixelApp;
    let lab = Lab {
        dark,
        panel_open: panel,
        ..Lab::default()
    };
    let mut app =
        App::new(lab, liminalkit_test_fonts::set()).materials(Materials::new(MaterialTheme::LIGHT));
    let size = ((1040.0 * scale) as u32, (720.0 * scale) as u32);
    let mut buffer = WindowBuffer::new(size.0, size.1);
    // Twice: the first frame switches the theme, the second is drawn in it.
    app.render(&mut buffer, Scale(scale));
    app.render(&mut buffer, Scale(scale));
    liminalkit::raster::png::write(path, &buffer).expect("write png");
    println!("wrote {path} ({}x{})", buffer.width, buffer.height);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(at) = args.iter().position(|arg| arg == "--png") {
        let path = args
            .get(at + 1)
            .map_or("target/material_lab.png", String::as_str);
        let scale = if args.iter().any(|arg| arg == "--2x") {
            2.0
        } else {
            1.0
        };
        let has = |flag: &str| args.iter().any(|arg| arg == flag);
        headless(path, scale, has("--dark"), has("--panel"));
        return;
    }
    let config = WindowConfig::new("liminalkit material lab", 1040.0, 720.0).min_size(860.0, 600.0);
    #[allow(unused_mut)]
    let mut lab = Lab::default();

    // With native controls' host, the system's own settings arrive through
    // `Screen::on_appearance`, and its materials can be asked for.
    #[cfg(feature = "native")]
    let controls = liminalkit::native::NativeControls::new();
    #[cfg(feature = "native")]
    {
        lab.system = Some(controls.materials());
    }
    let app = App::new(lab, liminalkit_test_fonts::set())
        .materials(Materials::new(MaterialTheme::LIGHT))
        .window_title(&config.title);
    #[cfg(feature = "native")]
    let app = controls.host(app);

    // The materials drawn on the GPU, in a window that shows the desktop, or
    // the system's backdrop, through what is left clear.
    #[cfg(feature = "gpu")]
    if args.iter().any(|arg| arg == "--gpu") {
        let presenter = liminalkit::gpu::surface_presenter_or_software();
        liminalkit::windowing::run_app_with_surface_presenter(
            app,
            config.transparent(true),
            presenter,
        )
        .expect("run");
        return;
    }
    run_app(app, config).expect("run");
}
