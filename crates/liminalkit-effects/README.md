# liminalkit-effects

**EXPERIMENTAL.** Surface materials and effects for liminalkit: lit rounded surfaces, gradients, Gaussian shadows, tinted labels, focus rings, press and hover transitions, backdrop blur. An application asks for a surface by what it is for, and the same description is drawn by CPU kernels or handed to a GPU.

```rust
use liminalkit_effects::geom::{Argb, RectF};
use liminalkit_effects::material::SurfaceMaterial;
use liminalkit_effects::theme::{MaterialRole, MaterialTheme};

let button = MaterialTheme::LIGHT.material(MaterialRole::PrimaryButton);
let card = SurfaceMaterial::new(Argb::WHITE).rounded(10.0).elevation(2.0);
```

![The standard controls drawn as materials](../../docs/screenshots/materials.png)

Inside a liminalkit screen, keep a `liminalkit_ui::Materials` beside the screen's other state and pass it to the frame with `Ui::with_materials`. The standard controls then draw as materials, and `Ui::material(rect, role, &interaction)` draws any role.

## Modules

| Module | What it holds |
|---|---|
| `theme` | `MaterialRole`, `MaterialTheme`, `Interaction`, `SystemAppearance`: materials by role, following reduced transparency and increased contrast. |
| `material` | `SurfaceMaterial` and its parts. One method per effect. |
| `catalog` | `Effect`: the thirty effects by name, each with a sample. |
| `instance` | `Instance`: one placed surface, shadow or backdrop as a fixed block of floats. |
| `shade` | `pixel`: the scalar specification of what an instance draws. |
| `paint` | `EffectPainter`: the CPU kernels, through `liminalkit-raster`'s `Painter`. Feature `raster`. |
| `frame` | `EffectFrame`: a frame's effects recorded in order for a GPU presenter, with the pixels they lifted. |
| `gpu` | The reference WGSL and its instance layout, for `liminalkit-gpu` or a host's own renderer. |
| `sdf` | Rounded-rectangle distances and the Gaussian shadow. |
| `blur` | `BlurBuffer`: a shrunken, blurred copy of the frame for backdrops. |
| `transition` | `Interact`, `Slide`, `Popup`, `Rippling`: the motion between looks. |
| `anim`, `geom` | Tweens, springs, curves and envelopes; float rectangles and colours. |

## The effects

| Group | Effects |
|---|---|
| Surface | rounded surface, linear gradient, radial gradient, border, raised, sunken, inset field, tinted, specular edge, gloss, grain |
| Shadow | drop shadow, contact shadow, inner shadow, glow, elevation |
| State | focus ring, selection slide, hover, press, ripple, disabled, shimmer, stripes, pulse |
| Backdrop | backdrop blur, frosted, scrim, refraction, edge fade |

```sh
cargo run -p liminalkit-effects --example effects_sheet -- 2
```

renders every effect and every role, light and dark, to `target/effects-*.png`. `cargo run -p liminalkit-ui --example gallery` renders the standard controls as materials to `target/gallery-materials*.png`; the picture above is its 2x render.

## Without the rest of liminalkit

`paint` is behind the `raster` feature, on by default. With `default-features = false` the crate needs only `std`.

## Status

The CPU path is tested: every kernel shortcut is checked against the scalar specification pixel for pixel. The reference shader is validated as WGSL in this workspace's tests and, through `liminalkit-gpu`, compared with the CPU kernels on real adapters on one Windows machine. The looks are tuned by eye on one Windows desktop.
