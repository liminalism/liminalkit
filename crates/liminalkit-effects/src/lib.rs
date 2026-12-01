//! liminalkit-effects: surface materials and effects. **EXPERIMENTAL** — the
//! API is new and the looks are tuned by eye on one desktop.
//!
//! The rest of liminalkit draws a control as a fill and a border. This crate
//! is for an application that wants more of its controls: a button with a
//! lit upper edge and a shadow where it meets the page, a status label on a
//! quiet tint, a field that looks recessed, a panel floating over blurred
//! content. It holds to the toolkit's rules: every value is a plain struct
//! the application owns, time is told and never read, and nothing is drawn
//! while nothing changes.
//!
//! # The idea
//!
//! An application asks for a surface by what it is for. A
//! [`theme::MaterialTheme`] turns a [`theme::MaterialRole`] — primary
//! button, sidebar, warning label — into a [`material::SurfaceMaterial`],
//! given how the control is being used ([`theme::Interaction`]) and what
//! the person has asked of their system ([`theme::SystemAppearance`]:
//! reduced motion, reduced transparency, increased contrast). A material is
//! built from effects, one method each; [`catalog::Effect`] lists all
//! thirty.
//!
//! A material placed on a rectangle becomes a few
//! [`instance::Instance`]s: fixed blocks of numbers. What one pixel of an
//! instance is, is defined once, by [`shade::pixel`]. The CPU kernels in
//! `paint` draw exactly that through a `Painter`; a GPU draws it from the
//! same blocks.
//!
//! ```
//! use liminalkit_effects::geom::{Argb, RectF};
//! use liminalkit_effects::material::SurfaceMaterial;
//! use liminalkit_effects::theme::{MaterialRole, MaterialTheme};
//!
//! // By role…
//! let button = MaterialTheme::LIGHT.material(MaterialRole::PrimaryButton);
//! // …or built from effects.
//! let card = SurfaceMaterial::new(Argb::WHITE).rounded(10.0).elevation(2.0);
//!
//! // Placed: device pixels, at the display's scale factor.
//! let placed = card.instances(RectF::new(20.0, 20.0, 240.0, 120.0), 2.0);
//! assert_eq!(placed.as_slice().len(), 3); // two shadows and the surface
//! # let _ = button;
//! ```
//!
//! # On a GPU
//!
//! [`frame::EffectFrame`] records a frame's instances in drawing order for
//! a renderer other than the CPU kernels, and [`gpu`] holds the reference
//! shader and the layout it reads instances in. `liminalkit-gpu` is the
//! presenter built on them; a host with its own renderer can use them
//! directly. This crate links no GPU code.
//!
//! # Moving
//!
//! [`transition`] holds the motion between looks: [`transition::Interact`]
//! for a control's hover, press and focus, [`transition::Slide`] for a
//! selection that travels, [`transition::Popup`] for a panel arriving. Each
//! is one small struct per animated thing, and each reports whether it is
//! still moving, so a screen asks for another frame only while something
//! is. They are built on [`anim`]: tweens, springs, curves and envelopes.
//!
//! # Units and colour
//!
//! A material's lengths are logical pixels; an instance's are device
//! pixels. Colours are sRGB-encoded and blended as encoded values, like the
//! rest of the toolkit, so a surface drawn here meets one drawn by
//! `Painter` without a seam.
//!
//! # Without the rest of liminalkit
//!
//! `paint` is behind the `raster` feature, which is on by default. With
//! `default-features = false` the crate needs only `std` and keeps
//! everything else: the parts a host with its own renderer uses.

pub mod anim;
pub mod blur;
pub mod catalog;
pub mod frame;
pub mod geom;
pub mod glyph;
pub mod gpu;
pub mod instance;
pub mod material;
#[cfg(feature = "raster")]
pub mod paint;
pub mod sdf;
pub mod shade;
pub mod theme;
pub mod transition;
