//! Every effect and every role once, rendered headlessly to
//! `target/effects-{light,dark}@{scale}x.png`.
//!
//! ```sh
//! cargo run -p liminalkit-effects --example effects_sheet        # 1x
//! cargo run -p liminalkit-effects --example effects_sheet -- 2   # 2x
//! ```

use liminalkit_effects::catalog::{Effect, Group};
use liminalkit_effects::geom::RectF;
use liminalkit_effects::paint::EffectPainter;
use liminalkit_effects::theme::{Interaction, MaterialRole, MaterialTheme, SystemAppearance};
use liminalkit_raster::{png, Painter, Rect, WindowBuffer};
use liminalkit_test_fonts::{set, LATIN};
use liminalkit_text::{TextCache, TextStyle};

const COLUMNS: i32 = 5;
const CELL: (i32, i32) = (168, 92);
const MARGIN: i32 = 24;

fn main() {
    let scale = std::env::args()
        .nth(1)
        .and_then(|s| s.parse::<f32>().ok())
        .unwrap_or(1.0);
    std::fs::create_dir_all("target").ok();
    for (name, theme) in [
        ("light", MaterialTheme::LIGHT),
        ("dark", MaterialTheme::DARK),
    ] {
        let buffer = sheet(&theme, scale);
        let path = format!("target/effects-{name}@{scale}x.png");
        png::write(&path, &buffer).expect("write png");
        println!("wrote {path} ({}×{})", buffer.width, buffer.height);
    }
}

fn sheet(theme: &MaterialTheme, scale: f32) -> WindowBuffer {
    let px = |logical: i32| (logical as f32 * scale).round() as i32;
    let effect_rows = Effect::ALL.len().div_ceil(COLUMNS as usize) as i32;
    let role_rows = MaterialRole::ALL.len().div_ceil(COLUMNS as usize) as i32;
    let width = MARGIN * 2 + COLUMNS * CELL.0;
    let height = MARGIN * 3 + (effect_rows + role_rows * 2) * CELL.1 + 40;
    let mut buffer = WindowBuffer::new(px(width) as u32, px(height) as u32);
    let mut text = TextCache::new(set());
    let mut effects = EffectPainter::new();
    let mut painter = Painter::new(&mut buffer);

    let p = &theme.palette;
    let rgb = |c: liminalkit_effects::geom::Argb| c.0 & 0x00FF_FFFF;
    painter.clear(rgb(p.surface));
    let caption = TextStyle::new(LATIN, 11.0 * scale);
    let heading = TextStyle::new(LATIN, 14.0 * scale);
    let muted = rgb(lerp_text(theme));

    let cell_at = |index: i32, top: i32| {
        let (column, row) = (index % COLUMNS, index / COLUMNS);
        (MARGIN + column * CELL.0, top + row * CELL.1)
    };

    // The effects.
    for (index, effect) in Effect::ALL.into_iter().enumerate() {
        let (x, y) = cell_at(index as i32, MARGIN);
        if effect.shows_behind() {
            behind(&mut painter, &mut text, px(x), px(y), scale, theme);
        }
        let cell = RectF::new(
            px(x + 16) as f32,
            px(y + 12) as f32,
            px(CELL.0 - 48) as f32,
            px(40) as f32,
        );
        let sample = effect.sample(theme, cell, 0.5);
        let rect = Rect::new(
            sample.rect.x.round() as i32,
            sample.rect.y.round() as i32,
            sample.rect.w.round() as i32,
            sample.rect.h.round() as i32,
        );
        effects.material(&mut painter, rect, &sample.material, scale);
        let group = match effect.group() {
            Group::Surface => "surface",
            Group::Shadow => "shadow",
            Group::State => "state",
            Group::Backdrop => "backdrop",
        };
        text.draw(
            &mut painter,
            effect.name(),
            px(x + 16),
            px(y + 60),
            caption,
            rgb(p.text),
        );
        text.draw(&mut painter, group, px(x + 16), px(y + 74), caption, muted);
    }

    // The roles, at rest and then in use.
    let roles_top = MARGIN * 2 + effect_rows * CELL.1;
    text.draw(
        &mut painter,
        "Roles",
        px(MARGIN + 16),
        px(roles_top),
        heading,
        rgb(p.text),
    );
    let none = SystemAppearance::default();
    let used = Interaction {
        hover: 1.0,
        press: 1.0,
        focus: 1.0,
        ..Interaction::REST
    };
    for (pass, interaction) in [Interaction::REST, used].iter().enumerate() {
        let top = roles_top + 28 + pass as i32 * role_rows * CELL.1;
        for (index, role) in MaterialRole::ALL.into_iter().enumerate() {
            let (x, y) = cell_at(index as i32, top);
            behind(&mut painter, &mut text, px(x), px(y), scale, theme);
            let rect = Rect::new(px(x + 16), px(y + 12), px(CELL.0 - 48), px(40));
            let material = theme.resolve(role, interaction, &none);
            effects.material(&mut painter, rect, &material, scale);
            let label = format!("{role:?}");
            let ink = rgb(theme.text_on(role));
            let w = text.measure(&label, caption);
            text.draw(
                &mut painter,
                &label,
                rect.x + (rect.w - w) / 2,
                rect.y + (rect.h - px(13)) / 2 + material.offset[1].round() as i32,
                caption,
                ink,
            );
        }
    }
    drop(painter);
    buffer
}

/// Something to be seen through a backdrop: text and two blocks of colour.
fn behind(
    painter: &mut Painter,
    text: &mut TextCache,
    x: i32,
    y: i32,
    scale: f32,
    theme: &MaterialTheme,
) {
    let px = |logical: i32| (logical as f32 * scale).round() as i32;
    let p = &theme.palette;
    let rgb = |c: liminalkit_effects::geom::Argb| c.0 & 0x00FF_FFFF;
    painter.fill_rect(
        Rect::new(x + px(8), y + px(6), px(60), px(26)),
        rgb(p.accent),
    );
    painter.fill_rect(
        Rect::new(x + px(84), y + px(30), px(52), px(26)),
        rgb(p.warning),
    );
    let style = TextStyle::new(LATIN, 12.0 * scale);
    text.draw(
        painter,
        "Bookings 14:30",
        x + px(40),
        y + px(22),
        style,
        rgb(p.text),
    );
}

/// A quieter text colour: the body text, half way to the surface.
fn lerp_text(theme: &MaterialTheme) -> liminalkit_effects::geom::Argb {
    let (a, b) = (theme.palette.text.to_f32(), theme.palette.surface.to_f32());
    liminalkit_effects::geom::Argb::from_f32(std::array::from_fn(|c| a[c] + (b[c] - a[c]) * 0.45))
}
