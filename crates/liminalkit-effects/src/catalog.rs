//! The effects, by name: one entry for each thing this crate can do to a
//! surface.
//!
//! Nothing draws through this module. It is the list a gallery walks to
//! show every effect, a test walks to check every effect paints, and a
//! reader skims to see what there is. Each [`Effect`] names the
//! [`SurfaceMaterial`] method that applies it and can build a
//! [sample](Effect::sample) of itself.

use crate::geom::{Argb, RectF};
use crate::material::{Border, Fill, Ripple, Shadow, SurfaceMaterial};
use crate::theme::{MaterialRole, MaterialTheme};

/// The four kinds of effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    /// What the surface itself is made of.
    Surface,
    /// What it casts.
    Shadow,
    /// How it shows what is happening to it.
    State,
    /// What shows through it.
    Backdrop,
}

/// One effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Effect {
    /// Antialiased corners, each with its own radius.
    RoundedSurface,
    /// Up to four colours along a direction.
    LinearGradient,
    /// Up to four colours from the centre outwards.
    RadialGradient,
    /// A line inside, outside or astride the edge, optionally lit.
    Border,
    /// A soft gradient, a lit upper edge and a shaded lower one.
    Raised,
    /// Lit from below, with the upper edge in shadow.
    Sunken,
    /// A faint shadow under the upper edge of a field.
    Inset,
    /// A tint over the fill with a border of the same tint.
    Tinted,
    /// A highlight where the edge faces the light.
    SpecularEdge,
    /// The lit half, whitened.
    Gloss,
    /// Per-pixel noise that hides gradient banding.
    Grain,
    /// A Gaussian shadow of the surface's own rounded shape.
    DropShadow,
    /// A tight, dark shadow where the surface meets the page.
    ContactShadow,
    /// A shadow cast inwards from the edge.
    InnerShadow,
    /// A halo of colour.
    Glow,
    /// An ambient and a key shadow together, by level.
    Elevation,
    /// A ring standing off the edge, for keyboard focus.
    FocusRing,
    /// A surface that slides between places.
    SelectionSlide,
    /// A slight brightening under the pointer.
    Hover,
    /// Depth flattening and the surface sinking a pixel.
    Press,
    /// A disc spreading from where the surface was pressed.
    Ripple,
    /// Greyed and faded.
    Disabled,
    /// A band of light crossing content that is loading.
    Shimmer,
    /// Moving stripes, for progress of unknown length.
    Stripes,
    /// One halo that swells and fades, to draw the eye once.
    Pulse,
    /// What is behind, blurred.
    BackdropBlur,
    /// Blurred, more vivid, and under a tint.
    Frosted,
    /// A dim layer over the window, behind a dialog.
    Scrim,
    /// The edge bending what is behind it, as thick glass does.
    Refraction,
    /// Scrolling content fading out under an edge.
    EdgeFade,
}

/// A sample of one effect: what to draw, and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// The material, with the effect applied.
    pub material: SurfaceMaterial,
    /// Where to draw it, inside the cell it was asked for.
    pub rect: RectF,
}

impl Effect {
    /// Every effect, grouped.
    pub const ALL: [Effect; 30] = [
        Effect::RoundedSurface,
        Effect::LinearGradient,
        Effect::RadialGradient,
        Effect::Border,
        Effect::Raised,
        Effect::Sunken,
        Effect::Inset,
        Effect::Tinted,
        Effect::SpecularEdge,
        Effect::Gloss,
        Effect::Grain,
        Effect::DropShadow,
        Effect::ContactShadow,
        Effect::InnerShadow,
        Effect::Glow,
        Effect::Elevation,
        Effect::FocusRing,
        Effect::SelectionSlide,
        Effect::Hover,
        Effect::Press,
        Effect::Ripple,
        Effect::Disabled,
        Effect::Shimmer,
        Effect::Stripes,
        Effect::Pulse,
        Effect::BackdropBlur,
        Effect::Frosted,
        Effect::Scrim,
        Effect::Refraction,
        Effect::EdgeFade,
    ];

    /// The effect's kind.
    pub fn group(self) -> Group {
        match Effect::ALL.iter().position(|e| *e == self).unwrap_or(0) {
            0..=10 => Group::Surface,
            11..=15 => Group::Shadow,
            16..=24 => Group::State,
            _ => Group::Backdrop,
        }
    }

    /// A short name, for a caption.
    pub fn name(self) -> &'static str {
        match self {
            Effect::RoundedSurface => "Rounded surface",
            Effect::LinearGradient => "Linear gradient",
            Effect::RadialGradient => "Radial gradient",
            Effect::Border => "Border",
            Effect::Raised => "Raised",
            Effect::Sunken => "Sunken",
            Effect::Inset => "Inset field",
            Effect::Tinted => "Tinted",
            Effect::SpecularEdge => "Specular edge",
            Effect::Gloss => "Gloss",
            Effect::Grain => "Grain",
            Effect::DropShadow => "Drop shadow",
            Effect::ContactShadow => "Contact shadow",
            Effect::InnerShadow => "Inner shadow",
            Effect::Glow => "Glow",
            Effect::Elevation => "Elevation",
            Effect::FocusRing => "Focus ring",
            Effect::SelectionSlide => "Selection slide",
            Effect::Hover => "Hover",
            Effect::Press => "Press",
            Effect::Ripple => "Ripple",
            Effect::Disabled => "Disabled",
            Effect::Shimmer => "Shimmer",
            Effect::Stripes => "Stripes",
            Effect::Pulse => "Pulse",
            Effect::BackdropBlur => "Backdrop blur",
            Effect::Frosted => "Frosted",
            Effect::Scrim => "Scrim",
            Effect::Refraction => "Refraction",
            Effect::EdgeFade => "Edge fade",
        }
    }

    /// The [`SurfaceMaterial`] method, or the type, that applies it.
    pub fn applied_by(self) -> &'static str {
        match self {
            Effect::RoundedSurface => "rounded / corners",
            Effect::LinearGradient => "fill(Fill::linear)",
            Effect::RadialGradient => "fill(Fill::radial)",
            Effect::Border => "border",
            Effect::Raised => "raised",
            Effect::Sunken => "sunken",
            Effect::Inset => "inset",
            Effect::Tinted => "tinted",
            Effect::SpecularEdge => "specular",
            Effect::Gloss => "gloss",
            Effect::Grain => "grain",
            Effect::DropShadow => "shadow",
            Effect::ContactShadow => "contact_shadow",
            Effect::InnerShadow => "inner_shadow",
            Effect::Glow => "glow",
            Effect::Elevation => "elevation",
            Effect::FocusRing => "focus_ring",
            Effect::SelectionSlide => "transition::Slide",
            Effect::Hover => "hovered",
            Effect::Press => "pressed",
            Effect::Ripple => "ripple",
            Effect::Disabled => "disabled",
            Effect::Shimmer => "shimmer",
            Effect::Stripes => "stripes",
            Effect::Pulse => "pulse",
            Effect::BackdropBlur => "backdrop_blur",
            Effect::Frosted => "frosted",
            Effect::Scrim => "SurfaceMaterial::scrim",
            Effect::Refraction => "refraction",
            Effect::EdgeFade => "SurfaceMaterial::edge_fade",
        }
    }

    /// Whether the effect changes with time: a sample of it is worth
    /// redrawing as `phase` advances.
    pub fn is_animated(self) -> bool {
        matches!(
            self,
            Effect::SelectionSlide
                | Effect::Hover
                | Effect::Press
                | Effect::Ripple
                | Effect::Shimmer
                | Effect::Stripes
                | Effect::Pulse
        )
    }

    /// Whether the effect shows what is behind it, so a sample of it wants
    /// something drawn there first.
    pub fn shows_behind(self) -> bool {
        self.group() == Group::Backdrop
    }

    /// A sample of the effect in `cell`, in `theme`'s colours. `phase`, 0
    /// to 1, is how far through its cycle an animated effect is; the others
    /// ignore it.
    pub fn sample(self, theme: &MaterialTheme, cell: RectF, phase: f32) -> Sample {
        let p = &theme.palette;
        let radius = theme.radius;
        let base = SurfaceMaterial::new(p.control).rounded(radius);
        let accent = SurfaceMaterial::new(p.accent).rounded(radius);
        // There and back again, for effects that have no natural loop.
        let swing = 1.0 - (2.0 * phase.clamp(0.0, 1.0) - 1.0).abs();
        let line = Border::new(p.outline, 1.0);
        let mut rect = cell;
        let material = match self {
            Effect::RoundedSurface => {
                SurfaceMaterial::new(p.accent).corners(crate::material::Corners([
                    radius * 3.0,
                    radius,
                    radius * 3.0,
                    radius,
                ]))
            }
            Effect::LinearGradient => {
                base.fill(Fill::linear([1.0, 1.0], &[p.accent, p.success, p.warning]))
            }
            Effect::RadialGradient => base.fill(Fill::radial(&[p.control, p.accent])),
            Effect::Border => base.border(Border {
                color: p.accent,
                width: 2.0,
                align: crate::material::Align::Inside,
                gradient: 0.35,
            }),
            Effect::Raised => accent.raised(1.0),
            Effect::Sunken => SurfaceMaterial::new(p.ground).rounded(radius).sunken(1.0),
            Effect::Inset => SurfaceMaterial::new(p.field)
                .rounded(radius)
                .border(line)
                .inset(1.0),
            Effect::Tinted => SurfaceMaterial::new(p.surface)
                .tinted(p.success, 0.16)
                .corners(crate::material::Corners::PILL),
            Effect::SpecularEdge => accent.specular(0.9),
            Effect::Gloss => accent.gloss(0.35),
            Effect::Grain => base
                .fill(Fill::linear([0.0, 1.0], &[p.control, p.ground]))
                .grain(0.06),
            Effect::DropShadow => base.shadow(Shadow::drop(4.0, 12.0, 90)),
            Effect::ContactShadow => base.border(line).contact_shadow(1.0),
            Effect::InnerShadow => base.inner_shadow(Shadow {
                color: Argb::BLACK.with_alpha(110),
                offset: [0.0, 2.0],
                blur: 6.0,
                spread: 0.0,
            }),
            Effect::Glow => accent.glow(p.accent.with_alpha(170), 10.0),
            Effect::Elevation => base.elevation(4.0),
            Effect::FocusRing => base.border(line).focus_ring(p.accent, 1.0),
            Effect::SelectionSlide => {
                rect = RectF::new(cell.x + cell.w * 0.5 * swing, cell.y, cell.w * 0.5, cell.h);
                theme.material(MaterialRole::Selected)
            }
            Effect::Hover => base.border(line).raised(0.6).hovered(swing),
            Effect::Press => accent.raised(1.0).pressed(swing),
            Effect::Ripple => accent.ripple(Ripple {
                color: Argb::WHITE.with_alpha((90.0 * (1.0 - phase)).round() as u8),
                centre: [cell.w * 0.3, cell.h * 0.5],
                progress: phase.max(0.35),
            }),
            Effect::Disabled => accent.raised(1.0).disabled(1.0),
            Effect::Shimmer => SurfaceMaterial::new(p.outline)
                .rounded(radius)
                .shimmer(if phase > 0.0 { phase } else { 0.5 }),
            Effect::Stripes => accent.stripes(Argb::WHITE.with_alpha(70), phase),
            Effect::Pulse => accent.pulse(p.accent.with_alpha(200), phase.max(0.3)),
            Effect::BackdropBlur => SurfaceMaterial::new(p.surface.with_alpha(40))
                .rounded(radius)
                .backdrop_blur(12.0),
            Effect::Frosted => SurfaceMaterial::new(p.surface)
                .frosted(p.surface.with_alpha(150), 1.5)
                .rounded(radius)
                .border(Border::new(p.surface.with_alpha(160), 1.0)),
            Effect::Scrim => SurfaceMaterial::scrim(0.45),
            Effect::Refraction => SurfaceMaterial::new(p.surface.with_alpha(30))
                .rounded(radius * 2.0)
                .backdrop_blur(2.0)
                .refraction(8.0)
                .specular(0.6)
                .border(Border::new(Argb::WHITE.with_alpha(110), 1.0)),
            Effect::EdgeFade => {
                rect = RectF::new(cell.x, cell.y, cell.w, cell.h * 0.6);
                SurfaceMaterial::edge_fade(p.surface, [0.0, -1.0])
            }
        };
        Sample { material, rect }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn there_are_thirty_distinct_effects_in_four_groups() {
        let names: HashSet<_> = Effect::ALL.iter().map(|e| e.name()).collect();
        let methods: HashSet<_> = Effect::ALL.iter().map(|e| e.applied_by()).collect();
        assert_eq!((names.len(), methods.len()), (30, 30));
        let count = |group| Effect::ALL.iter().filter(|e| e.group() == group).count();
        assert_eq!(
            [
                count(Group::Surface),
                count(Group::Shadow),
                count(Group::State),
                count(Group::Backdrop)
            ],
            [11, 5, 9, 5]
        );
        assert_eq!(Effect::Elevation.group(), Group::Shadow);
        assert_eq!(Effect::FocusRing.group(), Group::State);
    }

    #[test]
    fn every_sample_differs_from_a_plain_surface_and_can_be_placed() {
        let cell = RectF::new(10.0, 10.0, 120.0, 40.0);
        for theme in [MaterialTheme::LIGHT, MaterialTheme::DARK] {
            let plain = SurfaceMaterial::new(theme.palette.control).rounded(theme.radius);
            for effect in Effect::ALL {
                let sample = effect.sample(&theme, cell, 0.5);
                assert!(
                    sample.material != plain || sample.rect != cell,
                    "{effect:?}"
                );
                let made = sample.material.instances(sample.rect, 1.0);
                assert!(made.surface().is_some(), "{effect:?} draws nothing");
            }
        }
    }

    #[test]
    fn animated_samples_change_with_the_phase_and_still_ones_do_not() {
        let cell = RectF::new(0.0, 0.0, 120.0, 40.0);
        let theme = MaterialTheme::LIGHT;
        for effect in Effect::ALL {
            let early = effect.sample(&theme, cell, 0.25);
            let late = effect.sample(&theme, cell, 0.7);
            assert_eq!(early != late, effect.is_animated(), "{effect:?}");
        }
    }
}

#[cfg(all(test, feature = "raster"))]
mod paint_tests {
    use super::*;
    use crate::paint::EffectPainter;
    use liminalkit_raster::{Painter, Rect, WindowBuffer};

    /// A frame with something to see through a backdrop: dark and light
    /// bars.
    fn striped() -> WindowBuffer {
        let mut buffer = WindowBuffer::new(200, 100);
        let mut painter = Painter::new(&mut buffer);
        painter.clear(0xF2F2F2);
        for bar in 0..10 {
            painter.fill_rect(Rect::new(bar * 20, 0, 10, 100), 0x203040);
        }
        buffer
    }

    #[test]
    fn every_effect_changes_the_frame_in_both_kinds_of_buffer() {
        let cell = RectF::new(40.0, 30.0, 120.0, 40.0);
        let mut effects = EffectPainter::new();
        for effect in Effect::ALL {
            let sample = effect.sample(&MaterialTheme::LIGHT, cell, 0.5);
            let rect = Rect::new(
                sample.rect.x as i32,
                sample.rect.y as i32,
                sample.rect.w as i32,
                sample.rect.h as i32,
            );
            let before = striped();
            let mut opaque = before.clone();
            effects.material(&mut Painter::new(&mut opaque), rect, &sample.material, 1.0);
            assert_ne!(opaque.pixels, before.pixels, "{effect:?} on XRGB");
            assert!(
                opaque.pixels.iter().all(|p| p >> 24 == 0),
                "{effect:?} wrote alpha into an XRGB buffer"
            );

            let mut clear = WindowBuffer::new(200, 100);
            effects.material(
                &mut Painter::new_premultiplied(&mut clear),
                rect,
                &sample.material,
                1.0,
            );
            assert!(clear.pixels.iter().any(|p| *p != 0), "{effect:?} on ARGB");
            for pixel in &clear.pixels {
                let alpha = pixel >> 24;
                let over = [16, 8, 0].iter().any(|s| (pixel >> s) & 0xff > alpha);
                assert!(!over, "{effect:?}: {pixel:#010x} is not premultiplied");
            }
        }
    }
}
