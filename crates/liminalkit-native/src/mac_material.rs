//! System materials on macOS: `NSVisualEffectView` behind the window and
//! behind regions of it, and Liquid Glass (`NSGlassEffectView`) on macOS 26
//! and later. EXPERIMENTAL, and untested on hardware: written against the
//! objc2-app-kit 0.3.2 bindings and type-checked for Apple targets, never
//! run. Everything below about what appears on screen is what the code is
//! meant to do, not what has been seen.
//!
//! # Where the views go
//!
//! winit makes its own view the window's content view, layer-backed and
//! flipped, so its origin is the top-left (winit 0.30.13,
//! `platform_impl/macos/window_delegate.rs` lines 652–656, `view.rs` lines
//! 159–163). softbuffer does not draw into that view: it adds a `CALayer`
//! of its own as a sublayer of the view's layer and sets each frame as that
//! layer's contents (softbuffer 0.4.8, `backends/cg.rs` lines 147–173).
//!
//! An effect view has to lie under that layer. There are three places for
//! it, and two are refused:
//!
//! * A subview of winit's view. Its layer would be a sibling of
//!   softbuffer's sublayer in a layer tree AppKit manages, and AppKit does
//!   not say where it orders a subview's layer against a sublayer someone
//!   else added. A subview is also hit-tested before its superview, so it
//!   would take the clicks and the cursor over the region.
//! * A new content view wrapping winit's view and the effect views. winit
//!   reads the content view back and casts it to its own class without a
//!   check (`window_delegate.rs` lines 804–806), so replacing it would be
//!   undefined behaviour.
//! * **Chosen:** a sibling of winit's view, in the window's frame view (the
//!   content view's superview), directly below it. One plain view, the
//!   *underlay*, is added there with
//!   `addSubview:positioned:NSWindowBelow relativeTo:contentView` and kept
//!   at the content view's frame; every effect view lives inside it. The
//!   order of two views in one superview is AppKit's to keep, and winit's
//!   view covers the whole underlay, so it still gets every event.
//!
//! The frame view is AppKit's private `NSThemeFrame`. Applications do add
//! views to it, but it is not documented, and AppKit has been known to log
//! "adding an unknown subview" when they do. The underlay exists only while
//! a backdrop or a region is shown, so a window that asks for none is left
//! as winit made it. Whether the order holds on a device is unverified.
//!
//! Inside the underlay, from the bottom: the backdrop, then the regions
//! drawn with `NSVisualEffectView` in the order they were first placed, then
//! (macOS 26) one `NSGlassEffectContainerView` holding every glass region,
//! which is what lets neighbouring glass merge and be drawn in one pass.
//! Its spacing is left at the default, zero: glass is batched, not pulled
//! together across gaps.
//!
//! # Coordinates
//!
//! The underlay is a plain `NSView`: not flipped, origin at the bottom-left,
//! in points. A region's rectangle (device pixels from the top-left) is
//! divided by the scale factor and its `y` measured down from the top of
//! the underlay's bounds. Each region view is pinned to the top-left by its
//! autoresizing mask (flexible right and bottom margins), so a resize that
//! the application answers without moving its regions leaves them where the
//! drawn content is. The underlay is matched to the content view's frame
//! every frame, so a content view that moves (full screen, a title bar
//! shown or hidden) is followed.
//!
//! # Showing through
//!
//! While anything is shown the window is made non-opaque with a clear
//! background (`isOpaque = false`, `backgroundColor = clearColor`); what it
//! was is put back when nothing is shown and when the backend is dropped.
//! That is not enough on its own: the rendered layer must carry alpha too.
//! softbuffer's image is `kCGImageAlphaNoneSkipFirst` (`cg.rs` lines
//! 327–328), opaque, and its layer covers the whole view, so with the
//! software presenter a material is hidden wherever the frame is drawn. A
//! GPU presenter drawing into a non-opaque `CAMetalLayer` with alpha shows
//! it through where the frame is clear.
//!
//! # Materials
//!
//! | `NativeMaterial` | macOS |
//! |---|---|
//! | `Window` | `NSVisualEffectMaterial::UnderWindowBackground` |
//! | `Sidebar` | `Sidebar` |
//! | `Toolbar` | `Titlebar` |
//! | `Menu` | `Menu` |
//! | `Popover` | `Popover` |
//! | `Hud` | `HUDWindow` |
//! | `Glass` | `NSGlassEffectView` on macOS 26; `Popover` before it |
//!
//! `UnderWindowBackground` and not `WindowBackground` for `Window`, because
//! the second is the material of an opaque window's background and barely
//! shows what is behind. Every `NSVisualEffectView` blends behind the window
//! and follows the window's active state. Glass is chosen when the classes
//! `NSGlassEffectView` and `NSGlassEffectContainerView` exist at run time,
//! so the same binary runs on older systems; objc2 looks classes up by name
//! and panics on a missing one, so they are never named before that check.
//!
//! Rounded corners: an effect view's layer is given `cornerRadius` and
//! `masksToBounds`; a glass view has a `cornerRadius` of its own. The
//! effect view's `maskImage` is the documented alternative and would also
//! shape the window's shadow, but it needs an image drawn for every radius;
//! whether behind-window blending honours the layer mask is unverified.
//!
//! # Frame and appearance
//!
//! [`FrameStyle::dark`] sets the window's `appearance` to Dark Aqua or Aqua,
//! and `None` clears it so the window follows the system. The other fields
//! (corners, border, caption colours) have no AppKit equivalent and are
//! ignored. The appearance the application is told about is read once a
//! frame: dark from the window's effective appearance (so a forced frame
//! appearance is reported as what the window shows), the accent colour
//! from `NSColor.controlAccentColor` in sRGB, and reduce motion, reduce
//! transparency and increase contrast from `NSWorkspace`. Polling a few
//! booleans and a colour per frame costs less than the observer object and
//! notification plumbing that `accessibilityDisplayOptionsDidChangeNotification`
//! would need.
//!
//! # On a Mac: what to check
//!
//! On macOS 26 and on an older release (14 or 15), with a transparent
//! window and a presenter that is see-through:
//!
//! 1. View order: a `Sidebar` region shows the material *under* the drawn
//!    frame, and clicks and the cursor over it still reach the application.
//!    Console.app: whether AppKit logs an "unknown subview" warning.
//! 2. The material under a sidebar region looks like Finder's sidebar, and
//!    goes inactive when the window does.
//! 3. Glass (macOS 26): a `Glass` region is Liquid Glass with the region's
//!    radius, two glass regions side by side are drawn as one group; before
//!    macOS 26 it is the popover material and nothing panics.
//! 4. Coordinates at 1x and 2x (an external display and the built-in one):
//!    a region at the top-left of the drawn frame sits there, not mirrored
//!    to the bottom; it stays put through a live resize and in full screen.
//! 5. Rounded corners on an effect view are clipped (layer mask honoured).
//! 6. Reduce transparency toggled in System Settings > Accessibility >
//!    Display: the materials turn opaque, and the application receives an
//!    appearance with `reduce_transparency` changed within a frame.
//! 7. `set_frame` dark and light, then `None`, while the system is in the
//!    other mode; the accent colour follows System Settings > Appearance.
//! 8. Closing the window: no leftover views, no crash.
//!
//! # Invariants the unsafe code relies on
//!
//! - Everything here runs on the main thread. [`Backend::attach`] refuses
//!   any other, and the backend holds a [`MainThreadMarker`], which is
//!   neither `Send` nor `Sync`, so it cannot leave that thread.
//! - The AppKit handle's `ns_view` is winit's view, alive while the window
//!   is; it is retained the moment it is read, and every later use goes
//!   through that retain.
//! - `-[NSView superview]` does not retain what it returns; it is called
//!   only while the content view is in its window, and the result is
//!   retained before the call returns.

use liminalkit_effects::geom::Argb;
use liminalkit_raster::Rect;
use liminalkit_shell::SystemAppearance;
use objc2::rc::Retained;
use objc2::runtime::AnyClass;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAutoresizingMaskOptions, NSColor, NSColorSpace,
    NSGlassEffectContainerView, NSGlassEffectView, NSView, NSVisualEffectBlendingMode,
    NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView, NSWindow,
    NSWindowOrderingMode, NSWorkspace,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSOperatingSystemVersion, NSProcessInfo, NSString};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use crate::material::{FrameStyle, MaterialSupport, NativeMaterial, Region};

/// The values of `NSAppearanceNameAqua` and `NSAppearanceNameDarkAqua`, as
/// AppKit has always printed them (assumed, not read from a header).
/// Spelled out rather than read from AppKit's exported constants: the dark
/// one only exists from macOS 10.14, and a Rust `extern static` is not
/// weakly linked, so naming it would likely stop the whole application from
/// loading on 10.13; reading one is also `unsafe`. `appearanceNamed:` with
/// a name the system does not know returns nil, which clears the window's
/// appearance.
const AQUA: &str = "NSAppearanceNameAqua";
const DARK_AQUA: &str = "NSAppearanceNameDarkAqua";

/// The connection between one window and the system's materials.
pub(crate) struct Backend {
    mtm: MainThreadMarker,
    window: Retained<NSWindow>,
    /// winit's view: the window's content view.
    content: Retained<NSView>,
    /// What the window was when attached, to put back.
    found: Found,
    /// Liquid Glass exists on this system.
    glass_available: bool,
    /// The system has dark mode, the accent colour and
    /// `bestMatchFromAppearancesWithNames:` (macOS 10.14 and later).
    has_dark_mode: bool,
    /// The holder of every effect view, below the content view; there only
    /// while something is shown.
    underlay: Option<Retained<NSView>>,
    backdrop: Option<Retained<NSVisualEffectView>>,
    regions: Vec<Placed>,
    glass_group: Option<GlassGroup>,
    /// The window's appearance has been set by [`Backend::set_frame`].
    appearance_set: bool,
    /// `[Aqua, DarkAqua]`, built once for the per-frame dark-mode test.
    appearance_names: Retained<NSArray<NSString>>,
    dark_name: Retained<NSString>,
    /// The appearance last handed out by [`Backend::take_appearance`].
    last_appearance: Option<SystemAppearance>,
}

/// The window as it was found, before it was made see-through.
struct Found {
    opaque: bool,
    background: Retained<NSColor>,
    appearance: Option<Retained<NSAppearance>>,
}

/// One region's view.
struct Placed {
    id: u32,
    surface: Surface,
}

enum Surface {
    Effect(Retained<NSVisualEffectView>),
    Glass(Retained<NSGlassEffectView>),
}

impl Surface {
    fn kind(&self) -> Kind {
        match self {
            Surface::Effect(_) => Kind::Effect,
            Surface::Glass(_) => Kind::Glass,
        }
    }

    fn view(&self) -> &NSView {
        match self {
            Surface::Effect(view) => view,
            Surface::Glass(view) => view,
        }
    }

    /// Move an existing view to `frame` and give it `material` and
    /// `radius`. Its kind already matches `material` (the diff rebuilt it
    /// otherwise), so only an effect view's material can change.
    fn place(&self, material: NativeMaterial, frame: CGRect, radius: f64) {
        match self {
            Surface::Effect(view) => {
                view.setFrame(frame);
                if let Some(effect) = effect_material(material) {
                    view.setMaterial(effect);
                }
                round(view, radius);
            }
            Surface::Glass(view) => {
                view.setFrame(frame);
                view.setCornerRadius(radius);
            }
        }
    }
}

/// The container that groups glass regions, and the view inside it that
/// holds them.
struct GlassGroup {
    container: Retained<NSGlassEffectContainerView>,
    content: Retained<NSView>,
}

impl Backend {
    /// Connect to `window`. Nothing is added to it until a backdrop or a
    /// region is asked for.
    pub(crate) fn attach(window: &Window) -> Result<Backend, String> {
        let mtm = MainThreadMarker::new()
            .ok_or("system materials must be attached on the main thread")?;
        let handle = window.window_handle().map_err(|error| error.to_string())?;
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return Err("the window is not an AppKit window".to_owned());
        };
        // SAFETY: `ns_view` is winit's content view, a live `NSView` for as
        // long as the window exists (it is borrowed here); retaining it
        // keeps it alive for as long as the backend holds it.
        let content = unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<NSView>()) }
            .ok_or("the window has no view")?;
        let ns_window = content.window().ok_or("the view is not in a window")?;

        let found = Found {
            opaque: ns_window.isOpaque(),
            background: ns_window.backgroundColor(),
            appearance: ns_window.appearance(),
        };
        let dark_name = NSString::from_str(DARK_AQUA);
        let aqua_name = NSString::from_str(AQUA);
        let appearance_names = NSArray::from_slice(&[&*aqua_name, &*dark_name]);
        let has_dark_mode = NSProcessInfo::processInfo().isOperatingSystemAtLeastVersion(
            NSOperatingSystemVersion {
                majorVersion: 10,
                minorVersion: 14,
                patchVersion: 0,
            },
        );
        Ok(Backend {
            mtm,
            window: ns_window,
            content,
            found,
            glass_available: glass_available(),
            has_dark_mode,
            underlay: None,
            backdrop: None,
            regions: Vec::new(),
            glass_group: None,
            appearance_set: false,
            appearance_names,
            dark_name,
            last_appearance: None,
        })
    }

    /// What this system provides.
    pub(crate) fn support(&self) -> MaterialSupport {
        MaterialSupport {
            backdrop: true,
            regions: true,
            glass: self.glass_available,
            frame: true,
        }
    }

    /// Put `material` behind the whole window.
    pub(crate) fn set_backdrop(&mut self, material: NativeMaterial) {
        let Some(effect) = effect_material(material) else {
            if let Some(old) = self.backdrop.take() {
                old.removeFromSuperview();
            }
            self.settle();
            return;
        };
        if let Some(backdrop) = &self.backdrop {
            backdrop.setMaterial(effect);
            return;
        }
        let Some(underlay) = self.underlay() else {
            return;
        };
        let view = self.effect_view(effect, underlay.bounds(), 0.0);
        view.setAutoresizingMask(FILL);
        // Below every other view of the underlay.
        underlay.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, None);
        self.backdrop = Some(view);
        self.settle();
    }

    /// Set the look of the window's frame: only `dark` has an AppKit
    /// equivalent.
    pub(crate) fn set_frame(&mut self, style: &FrameStyle) {
        let Some(dark) = style.dark else {
            if self.appearance_set {
                self.window.setAppearance(None);
            }
            return;
        };
        let name = NSString::from_str(if dark { DARK_AQUA } else { AQUA });
        let appearance = NSAppearance::appearanceNamed(&name);
        self.window.setAppearance(appearance.as_deref());
        self.appearance_set = true;
    }

    /// The regions wanted now, all of them: `scale` is the window's scale
    /// factor, and rectangles are device pixels from the top-left of the
    /// window's content.
    pub(crate) fn set_regions(&mut self, regions: &[Region], scale: f64) {
        let wanted: Vec<(u32, Kind)> = regions
            .iter()
            .map(|region| (region.id, kind(region.material, self.glass_available)))
            .collect();
        let have: Vec<(u32, Kind)> = self
            .regions
            .iter()
            .map(|placed| (placed.id, placed.surface.kind()))
            .collect();
        let plan = diff(&have, &wanted);
        self.regions.retain(|placed| {
            let keep = !plan.removed.contains(&placed.id);
            if !keep {
                placed.surface.view().removeFromSuperview();
            }
            keep
        });

        if !regions.is_empty() {
            self.place_regions(regions, scale);
        }
        let any_glass = self
            .regions
            .iter()
            .any(|placed| placed.surface.kind() == Kind::Glass);
        if !any_glass {
            if let Some(group) = self.glass_group.take() {
                group.container.removeFromSuperview();
            }
        }
        self.settle();
    }

    /// The presenter does, or does not, write premultiplied alpha. Nothing
    /// here depends on it: the system composites the material under
    /// whatever the frame leaves clear.
    pub(crate) fn set_premultiplied(&mut self, _premultiplied: bool) {}

    /// The system's appearance, if it changed since it was last handed out
    /// (or has never been). This is also the one call the host makes every
    /// frame, so the underlay follows the content view here.
    pub(crate) fn take_appearance(&mut self) -> Option<SystemAppearance> {
        self.follow_content_view();
        let current = self.read_appearance();
        if self.last_appearance == Some(current) {
            return None;
        }
        self.last_appearance = Some(current);
        Some(current)
    }

    /// Move every region in `regions` into place, making the views that do
    /// not exist yet.
    fn place_regions(&mut self, regions: &[Region], scale: f64) {
        let Some(underlay) = self.underlay() else {
            return;
        };
        // Measured against the content view as it is now, not as it was
        // at the last frame.
        self.follow_content_view();
        let height = underlay.bounds().size.height;
        for region in regions {
            let frame = ns_rect(points(region.rect, scale, height, false));
            let radius = f64::from(region.radius) / positive(scale);
            let existing = self.regions.iter().find(|placed| placed.id == region.id);
            if let Some(placed) = existing {
                placed.surface.place(region.material, frame, radius);
                continue;
            }
            let surface = self.make_surface(&underlay, region.material, frame, radius);
            self.regions.push(Placed {
                id: region.id,
                surface,
            });
        }
    }

    /// A new view for a region, added to the underlay or the glass group.
    fn make_surface(
        &mut self,
        underlay: &NSView,
        material: NativeMaterial,
        frame: CGRect,
        radius: f64,
    ) -> Surface {
        if kind(material, self.glass_available) == Kind::Glass {
            let view = NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(self.mtm), frame);
            view.setCornerRadius(radius);
            view.setAutoresizingMask(PINNED);
            self.glass_group(underlay).addSubview(&view);
            return Surface::Glass(view);
        }
        // `Glass` without glass is the popover material; nothing else here
        // is `None`, which `NativeMaterials::region` never passes on.
        let effect = effect_material(material).unwrap_or(NSVisualEffectMaterial::Popover);
        let view = self.effect_view(effect, frame, radius);
        view.setAutoresizingMask(PINNED);
        // Above the backdrop and the regions before it, below glass.
        match &self.glass_group {
            Some(group) => underlay.addSubview_positioned_relativeTo(
                &view,
                NSWindowOrderingMode::Below,
                Some(&group.container),
            ),
            None => underlay.addSubview(&view),
        }
        Surface::Effect(view)
    }

    /// An effect view of `material`, blending with what is behind the
    /// window and following its active state.
    fn effect_view(
        &self,
        material: NSVisualEffectMaterial,
        frame: CGRect,
        radius: f64,
    ) -> Retained<NSVisualEffectView> {
        let view = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(self.mtm), frame);
        view.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        view.setState(NSVisualEffectState::FollowsWindowActiveState);
        view.setMaterial(material);
        round(&view, radius);
        view
    }

    /// The view glass regions go in, made on first use: a container on top
    /// of the underlay, filling it.
    fn glass_group(&mut self, underlay: &NSView) -> Retained<NSView> {
        if let Some(group) = &self.glass_group {
            return group.content.clone();
        }
        let bounds = underlay.bounds();
        let container = NSGlassEffectContainerView::initWithFrame(
            NSGlassEffectContainerView::alloc(self.mtm),
            bounds,
        );
        container.setAutoresizingMask(FILL);
        let content = NSView::initWithFrame(NSView::alloc(self.mtm), bounds);
        content.setAutoresizingMask(FILL);
        container.setContentView(Some(&content));
        underlay.addSubview(&container);
        self.glass_group = Some(GlassGroup {
            container,
            content: content.clone(),
        });
        content
    }

    /// The underlay, put below the content view if it is not there yet.
    /// `None` if the content view has no superview to put it in.
    fn underlay(&mut self) -> Option<Retained<NSView>> {
        if let Some(underlay) = &self.underlay {
            return Some(underlay.clone());
        }
        // SAFETY: the content view is in its window (it was when attached,
        // and winit never takes it out), so its superview is alive during
        // the call; the result is retained before it is returned.
        let frame_view = unsafe { self.content.superview() }?;
        let underlay = NSView::initWithFrame(NSView::alloc(self.mtm), self.content.frame());
        underlay.setAutoresizingMask(FILL);
        frame_view.addSubview_positioned_relativeTo(
            &underlay,
            NSWindowOrderingMode::Below,
            Some(&self.content),
        );
        self.underlay = Some(underlay.clone());
        Some(underlay)
    }

    /// Keep the underlay on the content view's frame: autoresizing follows
    /// a resize, but not a content view that moves within the window.
    fn follow_content_view(&self) {
        let Some(underlay) = &self.underlay else {
            return;
        };
        let frame = self.content.frame();
        if underlay.frame() != frame {
            underlay.setFrame(frame);
        }
    }

    /// After a change: with something shown, make the window see-through;
    /// with nothing, take the underlay out and put the window back.
    fn settle(&mut self) {
        let shown = self.backdrop.is_some() || !self.regions.is_empty();
        if shown {
            self.window.setOpaque(false);
            self.window.setBackgroundColor(Some(&NSColor::clearColor()));
            return;
        }
        if let Some(underlay) = self.underlay.take() {
            underlay.removeFromSuperview();
            self.glass_group = None;
            self.restore_window();
        }
    }

    fn restore_window(&self) {
        self.window.setOpaque(self.found.opaque);
        self.window.setBackgroundColor(Some(&self.found.background));
    }

    fn read_appearance(&self) -> SystemAppearance {
        let workspace = NSWorkspace::sharedWorkspace();
        SystemAppearance {
            dark: self.has_dark_mode && self.is_dark(),
            accent: if self.has_dark_mode { accent() } else { None },
            reduce_motion: workspace.accessibilityDisplayShouldReduceMotion(),
            reduce_transparency: workspace.accessibilityDisplayShouldReduceTransparency(),
            high_contrast: workspace.accessibilityDisplayShouldIncreaseContrast(),
        }
    }

    /// The window shows the dark appearance. macOS 10.14 and later only.
    fn is_dark(&self) -> bool {
        self.window
            .effectiveAppearance()
            .bestMatchFromAppearancesWithNames(&self.appearance_names)
            .is_some_and(|name| name.isEqualToString(&self.dark_name))
    }
}

impl Drop for Backend {
    /// Take out every view this backend added and put the window back as
    /// it was found.
    fn drop(&mut self) {
        if let Some(underlay) = self.underlay.take() {
            underlay.removeFromSuperview();
            self.restore_window();
        }
        if self.appearance_set {
            self.window.setAppearance(self.found.appearance.as_deref());
        }
    }
}

/// Fills its superview as it resizes.
const FILL: NSAutoresizingMaskOptions =
    NSAutoresizingMaskOptions::ViewWidthSizable.union(NSAutoresizingMaskOptions::ViewHeightSizable);

/// Keeps its size and its distance from the top-left of an unflipped
/// superview: the right and bottom margins stretch.
const PINNED: NSAutoresizingMaskOptions =
    NSAutoresizingMaskOptions::ViewMaxXMargin.union(NSAutoresizingMaskOptions::ViewMinYMargin);

/// Whether this system has Liquid Glass: both classes are registered. They
/// must not be named through objc2 before this, which panics on a class it
/// cannot find.
fn glass_available() -> bool {
    AnyClass::get(c"NSGlassEffectView").is_some()
        && AnyClass::get(c"NSGlassEffectContainerView").is_some()
}

/// Round an effect view's corners through its layer.
fn round(view: &NSVisualEffectView, radius: f64) {
    view.setWantsLayer(true);
    let Some(layer) = view.layer() else {
        return;
    };
    layer.setCornerRadius(radius);
    layer.setMasksToBounds(radius > 0.0);
}

/// The system accent colour in sRGB, resolved against the current drawing
/// appearance. macOS 10.14 and later only.
fn accent() -> Option<Argb> {
    let srgb = NSColorSpace::sRGBColorSpace();
    let color = NSColor::controlAccentColor().colorUsingColorSpace(&srgb)?;
    Some(argb(
        color.redComponent(),
        color.greenComponent(),
        color.blueComponent(),
        color.alphaComponent(),
    ))
}

fn ns_rect(rect: Points) -> CGRect {
    CGRect::new(CGPoint::new(rect.x, rect.y), CGSize::new(rect.w, rect.h))
}

// ---- Pure parts: no AppKit object is touched below this line ----------

/// Which view a region needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Effect,
    Glass,
}

/// `Glass` is a glass view where the system has one; everything else, and
/// glass where there is none, is an effect view.
fn kind(material: NativeMaterial, glass_available: bool) -> Kind {
    if material == NativeMaterial::Glass && glass_available {
        Kind::Glass
    } else {
        Kind::Effect
    }
}

/// The `NSVisualEffectView` material for `material`; `None` asks for none.
/// `Glass` maps to the popover material, used where there is no glass.
fn effect_material(material: NativeMaterial) -> Option<NSVisualEffectMaterial> {
    Some(match material {
        NativeMaterial::None => return None,
        NativeMaterial::Window => NSVisualEffectMaterial::UnderWindowBackground,
        NativeMaterial::Sidebar => NSVisualEffectMaterial::Sidebar,
        NativeMaterial::Toolbar => NSVisualEffectMaterial::Titlebar,
        NativeMaterial::Menu => NSVisualEffectMaterial::Menu,
        NativeMaterial::Popover | NativeMaterial::Glass => NSVisualEffectMaterial::Popover,
        NativeMaterial::Hud => NSVisualEffectMaterial::HUDWindow,
    })
}

/// A rectangle in points, in a superview's own coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Points {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// A scale factor that can be divided by.
fn positive(scale: f64) -> f64 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

/// `rect` (device pixels from the top-left) as a frame in a superview
/// `parent_height` points tall: divided by `scale`, and measured up from
/// the bottom unless the superview is `flipped`.
fn points(rect: Rect, scale: f64, parent_height: f64, flipped: bool) -> Points {
    let scale = positive(scale);
    let x = f64::from(rect.x) / scale;
    let top = f64::from(rect.y) / scale;
    let w = f64::from(rect.w.max(0)) / scale;
    let h = f64::from(rect.h.max(0)) / scale;
    let y = if flipped {
        top
    } else {
        parent_height - top - h
    };
    Points { x, y, w, h }
}

/// What a new list of regions does to the views there are.
#[derive(Debug, Default, PartialEq, Eq)]
struct Diff {
    /// New ids, and ids whose kind of view changed: a view to make.
    added: Vec<u32>,
    /// Ids kept with the same kind: the view is moved, not rebuilt.
    moved: Vec<u32>,
    /// Ids gone, and ids whose kind of view changed: a view to remove.
    removed: Vec<u32>,
}

/// Compare the views there are, `have`, with the regions wanted, `want`.
fn diff(have: &[(u32, Kind)], want: &[(u32, Kind)]) -> Diff {
    let mut plan = Diff::default();
    for &(id, kind) in want {
        match have.iter().find(|(old, _)| *old == id) {
            Some(&(_, old_kind)) if old_kind == kind => plan.moved.push(id),
            Some(_) => {
                plan.removed.push(id);
                plan.added.push(id);
            }
            None => plan.added.push(id),
        }
    }
    for &(id, _) in have {
        if !want.iter().any(|(new, _)| *new == id) {
            plan.removed.push(id);
        }
    }
    plan
}

/// sRGB components, 0 to 1, as an [`Argb`].
fn argb(red: f64, green: f64, blue: f64, alpha: f64) -> Argb {
    let byte = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u32;
    Argb(byte(alpha) << 24 | byte(red) << 16 | byte(green) << 8 | byte(blue))
}

// These run on macOS only: lib.rs compiles this module for macOS alone.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_material_maps_and_none_maps_to_nothing() {
        assert_eq!(effect_material(NativeMaterial::None), None);
        let pairs = [
            (
                NativeMaterial::Window,
                NSVisualEffectMaterial::UnderWindowBackground,
            ),
            (NativeMaterial::Sidebar, NSVisualEffectMaterial::Sidebar),
            (NativeMaterial::Toolbar, NSVisualEffectMaterial::Titlebar),
            (NativeMaterial::Menu, NSVisualEffectMaterial::Menu),
            (NativeMaterial::Popover, NSVisualEffectMaterial::Popover),
            (NativeMaterial::Hud, NSVisualEffectMaterial::HUDWindow),
            (NativeMaterial::Glass, NSVisualEffectMaterial::Popover),
        ];
        for (material, expected) in pairs {
            assert_eq!(effect_material(material), Some(expected), "{material:?}");
        }
    }

    #[test]
    fn glass_is_a_glass_view_only_where_the_system_has_one() {
        assert_eq!(kind(NativeMaterial::Glass, true), Kind::Glass);
        assert_eq!(kind(NativeMaterial::Glass, false), Kind::Effect);
        assert_eq!(kind(NativeMaterial::Sidebar, true), Kind::Effect);
    }

    #[test]
    fn a_rectangle_is_measured_from_the_bottom_of_an_unflipped_parent() {
        let rect = Rect::new(10, 20, 100, 50);
        assert_eq!(
            points(rect, 1.0, 600.0, false),
            Points {
                x: 10.0,
                y: 530.0,
                w: 100.0,
                h: 50.0
            }
        );
        assert_eq!(
            points(rect, 2.0, 300.0, false),
            Points {
                x: 5.0,
                y: 265.0,
                w: 50.0,
                h: 25.0
            }
        );
    }

    #[test]
    fn a_flipped_parent_keeps_the_top_left_origin() {
        let rect = Rect::new(10, 20, 100, 50);
        assert_eq!(
            points(rect, 2.0, 300.0, true),
            Points {
                x: 5.0,
                y: 10.0,
                w: 50.0,
                h: 25.0
            }
        );
    }

    #[test]
    fn a_region_at_the_top_touches_the_top_and_a_bad_scale_is_one() {
        let top = points(Rect::new(0, 0, 40, 30), 2.0, 400.0, false);
        assert_eq!(top.y + top.h, 400.0);
        assert_eq!(
            points(Rect::new(4, 4, 8, 8), 0.0, 100.0, true),
            points(Rect::new(4, 4, 8, 8), 1.0, 100.0, true)
        );
        assert_eq!(points(Rect::new(4, 4, 8, 8), f64::NAN, 100.0, true).x, 4.0);
    }

    #[test]
    fn kept_regions_move_new_ones_are_made_and_missing_ones_go() {
        let have = [(1, Kind::Effect), (2, Kind::Effect), (3, Kind::Glass)];
        let want = [(2, Kind::Effect), (3, Kind::Glass), (4, Kind::Effect)];
        assert_eq!(
            diff(&have, &want),
            Diff {
                added: vec![4],
                moved: vec![2, 3],
                removed: vec![1],
            }
        );
    }

    #[test]
    fn a_region_that_changes_kind_is_rebuilt() {
        let plan = diff(&[(7, Kind::Effect)], &[(7, Kind::Glass)]);
        assert_eq!(
            plan,
            Diff {
                added: vec![7],
                moved: vec![],
                removed: vec![7],
            }
        );
    }

    #[test]
    fn nothing_wanted_removes_everything() {
        let plan = diff(&[(1, Kind::Effect), (2, Kind::Glass)], &[]);
        assert_eq!(plan.removed, vec![1, 2]);
        assert!(plan.added.is_empty() && plan.moved.is_empty());
    }

    #[test]
    fn components_round_to_bytes_and_are_clamped() {
        assert_eq!(argb(0.0, 0.478, 1.0, 1.0), Argb(0xFF00_7AFF));
        assert_eq!(argb(1.5, -0.2, 0.5, 0.5), Argb(0x80FF_0080));
    }
}
