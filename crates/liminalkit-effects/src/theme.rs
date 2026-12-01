//! Materials by role: what an application asks for.
//!
//! An application does not pick shadows and gradients for each button. It
//! asks for a [`MaterialRole`] — a primary button, a sidebar, a warning
//! label — and a [`MaterialTheme`] answers with a
//! [`SurfaceMaterial`], taking into account how the control is being used
//! (an [`Interaction`]) and what the person has asked of their system (a
//! [`SystemAppearance`]). The same role can then look different in light
//! and dark, with transparency reduced or contrast increased, and be drawn
//! by the operating system's own material where there is one.

use crate::geom::Argb;
use crate::material::{Border, Corners, NativeMaterial, SurfaceMaterial};

/// What the person has asked of their system, as far as it changes how a
/// surface should look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SystemAppearance {
    /// Dark mode.
    pub dark: bool,
    /// The system's accent colour, if it has one and it is known.
    pub accent: Option<Argb>,
    /// Movement should be reduced: transitions happen at once.
    pub reduce_motion: bool,
    /// Transparency should be reduced: no blur, no see-through materials.
    pub reduce_transparency: bool,
    /// Contrast should be increased: strong borders, no subtle shading.
    pub high_contrast: bool,
}

/// What a surface is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MaterialRole {
    /// The page: where content is read.
    Content,
    /// A sidebar beside the content.
    Sidebar,
    /// A toolbar or title bar above it.
    Toolbar,
    /// The button for the main action.
    PrimaryButton,
    /// Any other button.
    SecondaryButton,
    /// A button that deletes or discards.
    DestructiveButton,
    /// The chosen row, tab or segment.
    Selected,
    /// A field that is typed into.
    Input,
    /// A label for something that went well.
    StatusSuccess,
    /// A label for something that needs attention.
    StatusWarning,
    /// A label for something that went wrong.
    StatusError,
    /// A panel floating over the content.
    FloatingPanel,
    /// A menu.
    Menu,
    /// A tooltip.
    Tooltip,
    /// What dims the window behind a dialog.
    Scrim,
}

impl MaterialRole {
    /// Every role.
    pub const ALL: [MaterialRole; 15] = [
        MaterialRole::Content,
        MaterialRole::Sidebar,
        MaterialRole::Toolbar,
        MaterialRole::PrimaryButton,
        MaterialRole::SecondaryButton,
        MaterialRole::DestructiveButton,
        MaterialRole::Selected,
        MaterialRole::Input,
        MaterialRole::StatusSuccess,
        MaterialRole::StatusWarning,
        MaterialRole::StatusError,
        MaterialRole::FloatingPanel,
        MaterialRole::Menu,
        MaterialRole::Tooltip,
        MaterialRole::Scrim,
    ];
}

/// How a control is being used right now, each from 0 (not at all) to 1
/// (fully). Fractions are for transitions: a button half way through being
/// pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Interaction {
    /// The pointer is over it.
    pub hover: f32,
    /// It is held down.
    pub press: f32,
    /// It has keyboard focus.
    pub focus: f32,
    /// It is the chosen one of a set.
    pub selected: f32,
    /// It cannot be used.
    pub disabled: f32,
}

impl Interaction {
    /// Not being used at all.
    pub const REST: Interaction = Interaction {
        hover: 0.0,
        press: 0.0,
        focus: 0.0,
        selected: 0.0,
        disabled: 0.0,
    };
}

/// The colours a [`MaterialTheme`] builds its materials from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// The window behind everything: sidebars and toolbars are made of it.
    pub ground: Argb,
    /// The page content is read on.
    pub surface: Argb,
    /// A control that stands off the page.
    pub control: Argb,
    /// A field that is recessed into it.
    pub field: Argb,
    /// Body text.
    pub text: Argb,
    /// Lines between and around things.
    pub outline: Argb,
    /// The colour of the main action, of selection and of focus.
    pub accent: Argb,
    /// Went well.
    pub success: Argb,
    /// Needs attention.
    pub warning: Argb,
    /// Went wrong; also destructive actions.
    pub danger: Argb,
}

impl Palette {
    /// For a light window.
    pub const LIGHT: Palette = Palette {
        ground: Argb::rgb(0xECEDEF),
        surface: Argb::rgb(0xFFFFFF),
        control: Argb::rgb(0xFBFBFC),
        field: Argb::rgb(0xFFFFFF),
        text: Argb::rgb(0x1D1D1F),
        outline: Argb::rgb(0xC9CBD1),
        accent: Argb::rgb(0x2F6FDE),
        success: Argb::rgb(0x1E9E57),
        warning: Argb::rgb(0xC98A04),
        danger: Argb::rgb(0xD23B3B),
    };

    /// For a dark window.
    pub const DARK: Palette = Palette {
        ground: Argb::rgb(0x1E1F22),
        surface: Argb::rgb(0x26272B),
        control: Argb::rgb(0x3A3C42),
        field: Argb::rgb(0x1A1B1E),
        text: Argb::rgb(0xF2F2F4),
        outline: Argb::rgb(0x4A4C54),
        accent: Argb::rgb(0x4C8DF6),
        success: Argb::rgb(0x34C273),
        warning: Argb::rgb(0xE5A823),
        danger: Argb::rgb(0xF0605D),
    };
}

/// Materials for every role, from a palette and four strengths.
///
/// A plain value: make one, change its fields, keep it wherever the
/// application keeps its theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaterialTheme {
    /// The colours.
    pub palette: Palette,
    /// Whether the palette is a dark one: shadows are stronger and
    /// highlights fainter on dark ground.
    pub dark: bool,
    /// The corner radius of a control; panels use a multiple of it.
    pub radius: f32,
    /// How raised controls look, 0 (flat) to 1.
    pub depth: f32,
    /// How much light the edges of raised controls catch, 0 to 1.
    pub edge: f32,
    /// How strong shadows are, 0 (none) to 1.
    pub shadow: f32,
}

impl MaterialTheme {
    /// The light theme.
    pub const LIGHT: MaterialTheme = MaterialTheme {
        palette: Palette::LIGHT,
        dark: false,
        radius: 7.0,
        depth: 0.45,
        edge: 0.3,
        shadow: 0.25,
    };

    /// The dark theme.
    pub const DARK: MaterialTheme = MaterialTheme {
        palette: Palette::DARK,
        dark: true,
        radius: 7.0,
        depth: 0.45,
        edge: 0.3,
        shadow: 0.25,
    };

    /// The theme for a system appearance: light or dark, with the system's
    /// accent colour if it has one.
    pub fn for_appearance(appearance: &SystemAppearance) -> MaterialTheme {
        let mut theme = if appearance.dark {
            MaterialTheme::DARK
        } else {
            MaterialTheme::LIGHT
        };
        if let Some(accent) = appearance.accent {
            theme.palette.accent = accent.with_alpha(255);
        }
        theme
    }

    /// The material for `role`, at rest and with nothing asked of the
    /// system.
    pub fn material(&self, role: MaterialRole) -> SurfaceMaterial {
        self.resolve(role, &Interaction::REST, &SystemAppearance::default())
    }

    /// The material for `role` as it is being used, on this system.
    pub fn resolve(
        &self,
        role: MaterialRole,
        interaction: &Interaction,
        appearance: &SystemAppearance,
    ) -> SurfaceMaterial {
        let mut material = self.at_rest(role);
        if interaction.selected > 0.0 && takes_selection(role) {
            let chosen = self.at_rest(MaterialRole::Selected);
            material.fill = material
                .fill
                .map(|base| lerp(base, chosen.fill.color(), interaction.selected));
        }
        if is_control(role) {
            material = material
                .hovered(interaction.hover)
                .pressed(interaction.press)
                .focus_ring(self.palette.accent.with_alpha(190), interaction.focus);
        }
        material = material.disabled(interaction.disabled);
        if appearance.reduce_transparency {
            material = opaque(material, self.palette.ground);
        }
        if appearance.high_contrast {
            material = self.contrasted(material, role);
        }
        material
    }

    /// A raised control in the caller's colours, with this theme's radius,
    /// depth, edge light and shadow: for a control whose colours are chosen
    /// by the application and not by a role.
    pub fn control(&self, fill: Argb, edge: Argb) -> SurfaceMaterial {
        SurfaceMaterial::new(fill)
            .rounded(self.radius)
            .raised(self.depth)
            .border(Border::new(edge, 1.0))
            .with_edge(self.edge_light(), self.shadow)
    }

    /// A recessed well in the caller's colours: a field, a track, an empty
    /// check box.
    pub fn well(&self, fill: Argb, edge: Argb) -> SurfaceMaterial {
        SurfaceMaterial::new(fill)
            .rounded(self.radius)
            .border(Border::new(edge, 1.0))
            .inset(self.depth)
    }

    /// The colour of text and icons drawn on `role`.
    pub fn text_on(&self, role: MaterialRole) -> Argb {
        let p = &self.palette;
        match role {
            MaterialRole::PrimaryButton => contrasting(p.accent),
            MaterialRole::DestructiveButton => contrasting(p.danger),
            MaterialRole::StatusSuccess => self.label_text(p.success),
            MaterialRole::StatusWarning => self.label_text(p.warning),
            MaterialRole::StatusError => self.label_text(p.danger),
            MaterialRole::Tooltip => contrasting(self.tooltip_fill()),
            MaterialRole::Scrim => Argb::WHITE,
            _ => p.text,
        }
    }

    /// Text on a tinted label: the tint itself, pushed toward the body text
    /// until it reads against the label's pale ground.
    fn label_text(&self, tint: Argb) -> Argb {
        lerp(tint, self.palette.text, if self.dark { 0.15 } else { 0.35 })
    }

    fn tooltip_fill(&self) -> Argb {
        if self.dark {
            Argb::rgb(0x4A4C54)
        } else {
            Argb::rgb(0x2B2C30)
        }
    }

    fn at_rest(&self, role: MaterialRole) -> SurfaceMaterial {
        let p = &self.palette;
        let hairline = Border::new(p.outline, 1.0);
        match role {
            MaterialRole::Content => SurfaceMaterial::new(p.surface),
            MaterialRole::Sidebar => SurfaceMaterial::new(p.ground.with_alpha(184))
                .frosted(p.ground.with_alpha(184), 1.3)
                .backdrop_blur(30.0)
                .native(NativeMaterial::Sidebar),
            MaterialRole::Toolbar => SurfaceMaterial::new(p.ground.with_alpha(204))
                .frosted(p.ground.with_alpha(204), 1.2)
                .backdrop_blur(20.0)
                .native(NativeMaterial::Toolbar),
            MaterialRole::PrimaryButton => self.button(p.accent),
            MaterialRole::DestructiveButton => self.button(p.danger),
            MaterialRole::SecondaryButton => SurfaceMaterial::new(p.control)
                .rounded(self.radius)
                .raised(self.depth)
                .border(hairline)
                .with_edge(self.edge_light(), self.shadow),
            MaterialRole::Selected => SurfaceMaterial::new(lerp(
                p.surface,
                p.accent,
                if self.dark { 0.34 } else { 0.16 },
            ))
            .rounded(self.radius),
            MaterialRole::Input => SurfaceMaterial::new(p.field)
                .rounded(self.radius)
                .border(hairline)
                .inset(self.depth),
            MaterialRole::StatusSuccess => self.label(p.success),
            MaterialRole::StatusWarning => self.label(p.warning),
            MaterialRole::StatusError => self.label(p.danger),
            MaterialRole::FloatingPanel => self
                .floating(4.0, self.radius * 1.6)
                .native(NativeMaterial::Popover),
            MaterialRole::Menu => self
                .floating(3.0, self.radius * 1.2)
                .native(NativeMaterial::Menu),
            MaterialRole::Tooltip => SurfaceMaterial::new(self.tooltip_fill())
                .rounded(self.radius * 0.7)
                .elevation(2.0 * self.shadow_scale()),
            MaterialRole::Scrim => SurfaceMaterial::scrim(if self.dark { 0.5 } else { 0.32 }),
        }
    }

    /// A coloured, raised button.
    fn button(&self, color: Argb) -> SurfaceMaterial {
        let darker = lerp(color, Argb::BLACK, 0.28);
        SurfaceMaterial::new(color)
            .rounded(self.radius)
            .raised(self.depth)
            .border(Border::new(darker.with_alpha(150), 1.0))
            .with_edge(self.edge_light(), self.shadow)
    }

    /// A tinted label.
    fn label(&self, tint: Argb) -> SurfaceMaterial {
        SurfaceMaterial::new(self.palette.surface)
            .tinted(tint, if self.dark { 0.26 } else { 0.14 })
            .corners(Corners::PILL)
    }

    /// A panel over the content: translucent, blurred behind, lifted.
    fn floating(&self, level: f32, radius: f32) -> SurfaceMaterial {
        let p = &self.palette;
        let tint = p.surface.with_alpha(if self.dark { 200 } else { 214 });
        SurfaceMaterial::new(tint)
            .frosted(tint, 1.4)
            .rounded(radius)
            .border(Border::new(p.outline.with_alpha(150), 1.0))
            .elevation(level * self.shadow_scale())
    }

    /// The highlight a raised edge catches: fainter on dark ground, where a
    /// white line is harsher.
    fn edge_light(&self) -> f32 {
        self.edge * if self.dark { 0.6 } else { 1.5 }
    }

    /// How far an elevation is scaled by the theme's shadow strength, with
    /// 0.25 as the neutral setting.
    fn shadow_scale(&self) -> f32 {
        (self.shadow / 0.25).clamp(0.0, 4.0) * if self.dark { 1.5 } else { 1.0 }
    }

    /// The material as increased contrast wants it: no subtle shading, and
    /// a border that cannot be missed.
    fn contrasted(&self, mut material: SurfaceMaterial, role: MaterialRole) -> SurfaceMaterial {
        material.gradient = 0.0;
        material.gloss = 0.0;
        material.edge_highlight = 0.0;
        material.edge_shade = 0.0;
        material.specular = 0.0;
        if role != MaterialRole::Content && role != MaterialRole::Scrim {
            material.border = Some(Border::new(self.palette.text, 1.0));
        }
        if let Some(ring) = &mut material.ring {
            ring.width = 3.0;
            ring.color = ring.color.with_alpha(255);
        }
        material
    }
}

impl SurfaceMaterial {
    /// Set the edge highlight and scale the shadows, the two strengths a
    /// theme adjusts on a raised control. A control with no depth stays
    /// flat: it has no edge to catch the light.
    fn with_edge(mut self, highlight: f32, shadow: f32) -> Self {
        self.edge_highlight = if self.gradient > 0.0 { highlight } else { 0.0 };
        let by = (shadow / 0.25).clamp(0.0, 4.0);
        self.shadows = self.shadows.map(|s| {
            s.map(|mut s| {
                let alpha = (f32::from(s.color.alpha()) * by).min(255.0);
                s.color = s.color.with_alpha(alpha.round() as u8);
                s
            })
        });
        self
    }
}

/// Whether a role responds to the pointer and to focus.
fn is_control(role: MaterialRole) -> bool {
    matches!(
        role,
        MaterialRole::PrimaryButton
            | MaterialRole::SecondaryButton
            | MaterialRole::DestructiveButton
            | MaterialRole::Selected
            | MaterialRole::Input
    )
}

/// Whether a role shows being the chosen one of a set.
fn takes_selection(role: MaterialRole) -> bool {
    matches!(role, MaterialRole::SecondaryButton | MaterialRole::Content)
}

/// The material with nothing showing through it: its fill made solid over
/// `ground`, and no backdrop.
fn opaque(mut material: SurfaceMaterial, ground: Argb) -> SurfaceMaterial {
    if material.backdrop.take().is_some() {
        material.fill = material.fill.map(|color| {
            let over = lerp(
                ground,
                color.with_alpha(255),
                f32::from(color.alpha()) / 255.0,
            );
            over.with_alpha(255)
        });
    }
    material
}

/// Black or white, whichever reads better on `ground`.
pub fn contrasting(ground: Argb) -> Argb {
    let [r, g, b, _] = ground.to_f32();
    if 0.299 * r + 0.587 * g + 0.114 * b > 0.6 {
        Argb::rgb(0x1D1D1F)
    } else {
        Argb::WHITE
    }
}

/// `t` of the way from `a` to `b`, per channel on the encoded bytes.
fn lerp(a: Argb, b: Argb, t: f32) -> Argb {
    let (a, b) = (a.to_f32(), b.to_f32());
    Argb::from_f32(std::array::from_fn(|c| a[c] + (b[c] - a[c]) * t))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::RectF;

    const RECT: RectF = RectF::new(10.0, 10.0, 120.0, 32.0);

    #[test]
    fn every_role_draws_something_in_both_themes() {
        for theme in [MaterialTheme::LIGHT, MaterialTheme::DARK] {
            for role in MaterialRole::ALL {
                let made = theme.material(role).instances(RECT, 1.0);
                assert!(made.surface().is_some(), "{role:?}");
                // Text on it is not the colour of the surface itself.
                let fill = theme.material(role).fill.color().0 & 0xFF_FFFF;
                assert_ne!(theme.text_on(role).0 & 0xFF_FFFF, fill, "{role:?}");
            }
        }
    }

    #[test]
    fn a_button_answers_the_pointer_and_focus_and_a_panel_does_not() {
        let theme = MaterialTheme::LIGHT;
        let none = SystemAppearance::default();
        let held = Interaction {
            hover: 1.0,
            press: 1.0,
            focus: 1.0,
            ..Interaction::REST
        };
        let rest = theme.material(MaterialRole::PrimaryButton);
        let down = theme.resolve(MaterialRole::PrimaryButton, &held, &none);
        assert!(down.ring.is_some() && rest.ring.is_none());
        assert_eq!(down.offset, [0.0, 1.0]);
        assert!(down.edge_highlight < rest.edge_highlight);
        let panel = theme.resolve(MaterialRole::FloatingPanel, &held, &none);
        assert_eq!(panel, theme.material(MaterialRole::FloatingPanel));
    }

    #[test]
    fn the_theme_s_strengths_reach_the_material() {
        let flat = MaterialTheme {
            depth: 0.0,
            edge: 0.0,
            shadow: 0.0,
            radius: 3.0,
            ..MaterialTheme::LIGHT
        };
        let button = flat.material(MaterialRole::SecondaryButton);
        assert_eq!((button.gradient, button.edge_highlight), (0.0, 0.0));
        assert_eq!(button.corners, Corners::all(3.0));
        assert!(
            button.instances(RECT, 1.0).as_slice().len() == 1,
            "no shadow"
        );
        let deep = MaterialTheme {
            depth: 1.0,
            ..MaterialTheme::LIGHT
        };
        assert!(deep.material(MaterialRole::SecondaryButton).gradient > 0.06);
    }

    #[test]
    fn reduced_transparency_makes_see_through_roles_solid() {
        let theme = MaterialTheme::LIGHT;
        let reduced = SystemAppearance {
            reduce_transparency: true,
            ..SystemAppearance::default()
        };
        for role in [
            MaterialRole::Sidebar,
            MaterialRole::Toolbar,
            MaterialRole::FloatingPanel,
            MaterialRole::Menu,
        ] {
            let usual = theme.material(role);
            assert!(usual.backdrop.is_some() && usual.fill.color().alpha() < 255);
            let solid = theme.resolve(role, &Interaction::REST, &reduced);
            assert!(solid.backdrop.is_none(), "{role:?}");
            assert_eq!(solid.fill.color().alpha(), 255, "{role:?}");
        }
    }

    #[test]
    fn high_contrast_drops_shading_and_draws_a_strong_border() {
        let theme = MaterialTheme::LIGHT;
        let contrast = SystemAppearance {
            high_contrast: true,
            ..SystemAppearance::default()
        };
        let focused = Interaction {
            focus: 1.0,
            ..Interaction::REST
        };
        let button = theme.resolve(MaterialRole::SecondaryButton, &focused, &contrast);
        assert_eq!((button.gradient, button.edge_highlight), (0.0, 0.0));
        assert_eq!(button.border.unwrap().color, theme.palette.text);
        assert_eq!(button.ring.unwrap().width, 3.0);
    }

    #[test]
    fn the_system_accent_colours_the_main_action_and_dark_picks_the_dark_theme() {
        let teal = Argb::rgb(0x008080);
        let theme = MaterialTheme::for_appearance(&SystemAppearance {
            dark: true,
            accent: Some(teal),
            ..SystemAppearance::default()
        });
        assert!(theme.dark);
        assert_eq!(
            theme.material(MaterialRole::PrimaryButton).fill.color(),
            teal
        );
        assert_eq!(theme.text_on(MaterialRole::PrimaryButton), Argb::WHITE);
    }

    #[test]
    fn selection_tints_a_secondary_button() {
        let theme = MaterialTheme::LIGHT;
        let chosen = Interaction {
            selected: 1.0,
            ..Interaction::REST
        };
        let none = SystemAppearance::default();
        let button = theme.resolve(MaterialRole::SecondaryButton, &chosen, &none);
        assert_eq!(
            button.fill.color(),
            theme.material(MaterialRole::Selected).fill.color()
        );
    }

    #[test]
    fn a_control_in_the_caller_s_colours_takes_the_theme_s_shape_and_depth() {
        let theme = MaterialTheme::LIGHT;
        let (teal, edge) = (Argb::rgb(0x008080), Argb::rgb(0x004040));
        let control = theme.control(teal, edge);
        let by_role = theme.material(MaterialRole::SecondaryButton);
        assert_eq!(control.fill.color(), teal);
        assert_eq!(control.border.unwrap().color, edge);
        assert_eq!(control.corners, by_role.corners);
        assert_eq!(control.gradient, by_role.gradient);
        assert_eq!(control.edge_highlight, by_role.edge_highlight);
        let well = theme.well(teal, edge);
        assert!(well.inner_shadow.is_some() && well.shadows == [None; 3]);
    }

    #[test]
    fn text_contrasts_with_light_and_dark_grounds() {
        assert_eq!(contrasting(Argb::WHITE), Argb::rgb(0x1D1D1F));
        assert_eq!(contrasting(Argb::rgb(0x2F6FDE)), Argb::WHITE);
    }
}
