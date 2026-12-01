//! System materials on Windows 11: the window frame's look and the system
//! backdrop (Mica, tabbed Mica, Acrylic), through the Desktop Window
//! Manager. EXPERIMENTAL.
//!
//! Everything here is a window attribute the DWM keeps for a top-level
//! window, set with `DwmSetWindowAttribute` on the HWND winit created.
//! Nothing is drawn by this crate and nothing is subclassed.
//!
//! # What each call does
//!
//! All of these are documented on the `DWMWINDOWATTRIBUTE` page
//! (<https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute>):
//!
//! - [`Backend::set_frame`]: `DWMWA_USE_IMMERSIVE_DARK_MODE` (20, a BOOL),
//!   `DWMWA_WINDOW_CORNER_PREFERENCE` (33, a `DWM_WINDOW_CORNER_PREFERENCE`,
//!   <https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwm_window_corner_preference>),
//!   `DWMWA_BORDER_COLOR` (34), `DWMWA_CAPTION_COLOR` (35) and
//!   `DWMWA_TEXT_COLOR` (36), each a COLORREF, `0x00BBGGRR`
//!   (<https://learn.microsoft.com/en-us/windows/win32/gdi/colorref>). All
//!   from Windows 11 build 22000, all set-only. A colour of `None` is
//!   `DWMWA_COLOR_DEFAULT` (`0xFFFFFFFF`), which the documentation says
//!   puts the system's own colour back; a border whose alpha is zero is
//!   `DWMWA_COLOR_NONE` (`0xFFFFFFFE`), no border at all. Alpha is otherwise
//!   ignored: the DWM takes opaque colours.
//! - [`Backend::set_backdrop`]: `DWMWA_SYSTEMBACKDROP_TYPE` (38, a
//!   `DWM_SYSTEMBACKDROP_TYPE`,
//!   <https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwm_systembackdrop_type>),
//!   from build 22621. [`NativeMaterial::Window`] is Mica
//!   (`DWMSBT_MAINWINDOW`), `Sidebar` and `Toolbar` are Mica Alt
//!   (`DWMSBT_TABBEDWINDOW`), `Menu`, `Popover`, `Hud` and `Glass` are
//!   Desktop Acrylic (`DWMSBT_TRANSIENTWINDOW`), and `None` is
//!   `DWMSBT_NONE`. Windows has no Liquid Glass; `Glass` is the nearest
//!   blurred material.
//! - Regions: Win32 has no system material for part of a window, only the
//!   one backdrop behind all of it. [`MaterialSupport::regions`] is `false`
//!   and [`Backend::set_regions`] does nothing; the application draws its
//!   own material there.
//! - [`Backend::take_appearance`]: always `None`. The controls backend
//!   (`win.rs`) already reads the appearance on Windows and hands it on.
//!
//! # Showing the backdrop in the client area
//!
//! Documented: the system backdrop types other than `DWMSBT_AUTO` draw the
//! material "behind the entire window bounds", the non-client area
//! included. What covers it in the client area is the window's own
//! content. With `DWMWA_REDIRECTIONBITMAP_ALPHA` (39, build 26100) set,
//! the content in the window's redirection bitmap (what GDI and a
//! softbuffer-style presenter draw into) is read as premultiplied alpha;
//! without it, that content is opaque. A Direct3D presenter does not draw
//! into the redirection bitmap: a swap chain made with
//! `CreateSwapChainForComposition` and shown through DirectComposition can
//! carry premultiplied alpha
//! (<https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_2/nf-dxgi1_2-idxgifactory2-createswapchainforcomposition>,
//! <https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_2/ne-dxgi1_2-dxgi_alpha_mode>),
//! and `WS_EX_NOREDIRECTIONBITMAP` drops the redirection bitmap for such a
//! window.
//!
//! Common practice, not documented as a requirement of the backdrop:
//! extending the frame over the whole client area with
//! `DwmExtendFrameIntoClientArea` and margins of -1, which the documentation
//! calls the "sheet of glass" effect
//! (<https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwmextendframeintoclientarea>).
//! Applications that show Mica under their own content through the DWM
//! attribute do this, and so does this backend while a backdrop is set;
//! with `None` the margins go back to zero.
//!
//! What this backend does *not* do is turn on
//! `DWMWA_REDIRECTIONBITMAP_ALPHA` by itself. That attribute changes how
//! every pixel of the frame is read, and only the presenter knows whether
//! it writes premultiplied alpha: a presenter that leaves the alpha byte at
//! zero, as the software one does, would have its whole frame added onto the
//! backdrop. [`Backend::set_premultiplied`] is the switch, for the host to
//! throw once it knows the presenter is
//! [see-through](liminalkit_shell::Presenter::see_through). winit's
//! `with_transparent(true)` separately calls `DwmEnableBlurBehindWindow`
//! with an empty region, after which "the alpha values in the window are
//! honored"
//! (<https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwmenableblurbehindwindow>).
//!
//! What was seen on one machine (Windows 11 build 26300, a DX12
//! composition swapchain from `liminalkit-gpu`): with the window's
//! redirection bitmap present, clear pixels of the swapchain showed that
//! bitmap, opaque white, and not the backdrop, whatever this attribute was
//! set to; with the window created without one
//! (`WindowConfig::transparent`, through winit's
//! `with_no_redirection_bitmap`), they showed tabbed Mica, matching the
//! title bar. So the backdrop under drawn content needs both a see-through
//! presenter and a window without a redirection bitmap.
//!
//! # Which Windows
//!
//! The build number decides [`MaterialSupport`]: 22000 for the frame,
//! 22621 for the backdrop, 26100 for the redirection-bitmap alpha. It is
//! read with `RtlGetVersion` from ntdll. That function is documented for
//! kernel mode
//! (<https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/wdm/nf-wdm-rtlgetversion>);
//! calling it from user mode is common practice (winit does), and is used
//! because the user-mode `GetVersionEx` and `VerifyVersionInfo` report
//! Windows 8 to an executable without a Windows 10 manifest.
//!
//! # Invariants the unsafe code relies on
//!
//! - Everything here runs on the thread that owns the window, as the rest
//!   of the crate does.
//! - The HWND is the one winit reported at attach. Before an attribute is
//!   written, [`Backend::is_ours`] checks that a window with that handle
//!   still exists and belongs to this thread, so a handle Windows has
//!   reused for some other process's window is never touched.
//! - Every pointer passed to the DWM or ntdll is to a live local of the
//!   size passed with it, for the length of the call.
//!
//! Untested on hardware other than one Windows 11 machine (build 26300);
//! whether the backdrop shows under drawn content depends on the presenter,
//! and no presenter in this workspace is see-through yet.

use std::ffi::c_void;

use liminalkit_effects::geom::Argb;
use liminalkit_shell::SystemAppearance;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;
use winsafe::{self as w, co, HWND};

use crate::material::{FrameCorners, FrameStyle, MaterialSupport, NativeMaterial, Region};

/// The first build with the frame attributes.
pub(crate) const FRAME_BUILD: u32 = 22000;
/// The first build with `DWMWA_SYSTEMBACKDROP_TYPE`.
pub(crate) const BACKDROP_BUILD: u32 = 22621;
/// The first build with `DWMWA_REDIRECTIONBITMAP_ALPHA`.
pub(crate) const REDIRECTION_ALPHA_BUILD: u32 = 26100;

/// `DWMWA_REDIRECTIONBITMAP_ALPHA`, which winsafe 0.0.27 does not have.
const DWMWA_REDIRECTIONBITMAP_ALPHA: u32 = 39;
/// A colour attribute's "the system's colour".
pub(crate) const DWMWA_COLOR_DEFAULT: u32 = 0xFFFF_FFFF;
/// `DWMWA_BORDER_COLOR`'s "no border".
pub(crate) const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;

/// `RTL_OSVERSIONINFOW`.
#[repr(C)]
struct OsVersionInfo {
    size: u32,
    major: u32,
    minor: u32,
    build: u32,
    platform: u32,
    service_pack: [u16; 128],
}

#[link(name = "ntdll")]
extern "system" {
    fn RtlGetVersion(info: *mut OsVersionInfo) -> i32;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: *mut c_void,
        attribute: u32,
        value: *const c_void,
        size: u32,
    ) -> i32;
}

/// The running system's build number, if it is Windows 10 or later and
/// says so.
pub(crate) fn os_build() -> Option<u32> {
    let mut info = OsVersionInfo {
        size: std::mem::size_of::<OsVersionInfo>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform: 0,
        service_pack: [0; 128],
    };
    // SAFETY: RtlGetVersion fills an RTL_OSVERSIONINFOW whose size is in
    // its first field; `info` is one, alive for the call.
    let status = unsafe { RtlGetVersion(&mut info) };
    (status >= 0 && info.major >= 10).then_some(info.build)
}

/// What a system of `build` provides. `None` is an older or unknown one.
pub(crate) fn support_for(build: Option<u32>) -> MaterialSupport {
    let build = build.unwrap_or(0);
    MaterialSupport {
        backdrop: build >= BACKDROP_BUILD,
        regions: false,
        glass: false,
        frame: build >= FRAME_BUILD,
    }
}

/// The system backdrop for `material`.
pub(crate) fn backdrop_type(material: NativeMaterial) -> co::DWMSBT {
    match material {
        NativeMaterial::None => co::DWMSBT::NONE,
        NativeMaterial::Window => co::DWMSBT::MAINWINDOW,
        NativeMaterial::Sidebar | NativeMaterial::Toolbar => co::DWMSBT::TABBEDWINDOW,
        NativeMaterial::Menu
        | NativeMaterial::Popover
        | NativeMaterial::Hud
        | NativeMaterial::Glass => co::DWMSBT::TRANSIENTWINDOW,
    }
}

/// The corner preference for `corners`.
pub(crate) fn corner_preference(corners: FrameCorners) -> co::DWMWCP {
    match corners {
        FrameCorners::Default => co::DWMWCP::DEFAULT,
        FrameCorners::Square => co::DWMWCP::DONOTROUND,
        FrameCorners::Round => co::DWMWCP::ROUND,
        FrameCorners::RoundSmall => co::DWMWCP::ROUNDSMALL,
    }
}

/// `colour` as a COLORREF, `0x00BBGGRR`; its alpha is dropped.
pub(crate) fn colorref(colour: Argb) -> u32 {
    let [_, red, green, blue] = colour.channels();
    w::COLORREF::from_rgb(red, green, blue).raw()
}

/// A caption or text colour attribute's value: the colour, or the
/// system's.
pub(crate) fn colour_value(colour: Option<Argb>) -> u32 {
    colour.map_or(DWMWA_COLOR_DEFAULT, colorref)
}

/// The border colour attribute's value: the system's for `None`, no border
/// for a clear colour, else the colour.
pub(crate) fn border_value(colour: Option<Argb>) -> u32 {
    match colour {
        None => DWMWA_COLOR_DEFAULT,
        Some(colour) if colour.alpha() == 0 => DWMWA_COLOR_NONE,
        Some(colour) => colorref(colour),
    }
}

fn colour_attr(value: u32) -> w::COLORREF {
    // SAFETY: a COLORREF is a plain u32. The two special values are the
    // documented DWMWA_COLOR_DEFAULT and DWMWA_COLOR_NONE; every other
    // value comes from `colorref`, whose high byte is zero.
    unsafe { w::COLORREF::from_raw(value) }
}

/// What has been changed on the window, so that dropping the backend
/// changes back exactly that.
#[derive(Default)]
struct Touched {
    dark: bool,
    corners: bool,
    colours: bool,
    backdrop: bool,
    margins: bool,
    redirection_alpha: bool,
}

/// The connection between one window and the system's materials.
pub(crate) struct Backend {
    hwnd: HWND,
    build: Option<u32>,
    /// The presenter writes premultiplied alpha.
    premultiplied: bool,
    /// The backdrop last asked for, to apply again when `premultiplied`
    /// changes.
    backdrop: NativeMaterial,
    touched: Touched,
}

impl Backend {
    /// Connect to `window`.
    pub(crate) fn attach(window: &Window) -> Result<Backend, String> {
        let handle = window.window_handle().map_err(|error| error.to_string())?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return Err("the window is not a Win32 window".to_owned());
        };
        let build = os_build();
        if !support_for(build).frame {
            return Err("system materials need Windows 11 (build 22000)".to_owned());
        }
        // SAFETY: winit reports the HWND of a window it owns and that is
        // alive for this call; the handle is only used on this, its own,
        // thread, and checked before each later use (module invariants).
        let hwnd = unsafe { HWND::from_ptr(handle.hwnd.get() as *mut c_void) };
        Ok(Backend {
            hwnd,
            build,
            premultiplied: false,
            backdrop: NativeMaterial::None,
            touched: Touched::default(),
        })
    }

    /// What this system provides.
    pub(crate) fn support(&self) -> MaterialSupport {
        support_for(self.build)
    }

    /// Whether the handle is still a window of this thread.
    fn is_ours(&self) -> bool {
        self.hwnd.IsWindow() && self.hwnd.GetWindowThreadProcessId().0 == w::GetCurrentThreadId()
    }

    fn set(&self, attribute: w::DwmAttr) {
        // A failure leaves the system's own look, which is what the
        // application would draw over anyway.
        let _ = self.hwnd.DwmSetWindowAttribute(attribute);
    }

    /// Put `material` behind the whole window.
    pub(crate) fn set_backdrop(&mut self, material: NativeMaterial) {
        self.backdrop = material;
        if !self.support().backdrop || !self.is_ours() {
            return;
        }
        self.set(w::DwmAttr::SystemBackdropType(backdrop_type(material)));
        self.touched.backdrop = true;
        let extend = material != NativeMaterial::None;
        let margin = if extend { -1 } else { 0 };
        let _ = self.hwnd.DwmExtendFrameIntoClientArea(&w::MARGINS {
            cxLeftWidth: margin,
            cxRightWidth: margin,
            cyTopHeight: margin,
            cyBottomHeight: margin,
        });
        self.touched.margins = extend;
        self.apply_redirection_alpha(extend && self.premultiplied);
    }

    /// The presenter does, or does not, write premultiplied alpha into the
    /// window's frames. The host says so once the presenter exists.
    pub(crate) fn set_premultiplied(&mut self, premultiplied: bool) {
        if self.premultiplied == premultiplied {
            return;
        }
        self.premultiplied = premultiplied;
        let backdrop = self.backdrop;
        self.set_backdrop(backdrop);
    }

    fn apply_redirection_alpha(&mut self, on: bool) {
        let supported = self.build.unwrap_or(0) >= REDIRECTION_ALPHA_BUILD;
        if !supported || (!on && !self.touched.redirection_alpha) {
            return;
        }
        let value: i32 = on.into();
        // SAFETY: a BOOL attribute, given a pointer to a live BOOL and its
        // size; the window is this thread's (checked by the caller).
        let _ = unsafe {
            DwmSetWindowAttribute(
                self.hwnd.ptr(),
                DWMWA_REDIRECTIONBITMAP_ALPHA,
                std::ptr::from_ref(&value).cast(),
                std::mem::size_of::<i32>() as u32,
            )
        };
        self.touched.redirection_alpha = on;
    }

    /// Set the look of the window's frame.
    pub(crate) fn set_frame(&mut self, style: &FrameStyle) {
        if !self.support().frame || !self.is_ours() {
            return;
        }
        match style.dark {
            Some(dark) => {
                self.set(w::DwmAttr::UseImmersiveDarkMode(dark));
                self.touched.dark = true;
            }
            None if self.touched.dark => {
                // Back to following the person's choice, as winit set it.
                let dark = crate::win::read_appearance().dark;
                self.set(w::DwmAttr::UseImmersiveDarkMode(dark));
                self.touched.dark = false;
            }
            None => {}
        }
        self.set(w::DwmAttr::WindowCornerPreference(corner_preference(
            style.corners,
        )));
        self.touched.corners = style.corners != FrameCorners::Default;
        let colours = [
            w::DwmAttr::BorderColor(colour_attr(border_value(style.border))),
            w::DwmAttr::CaptionColor(colour_attr(colour_value(style.caption))),
            w::DwmAttr::TextColor(colour_attr(colour_value(style.caption_text))),
        ];
        for colour in colours {
            self.set(colour);
        }
        self.touched.colours =
            style.border.is_some() || style.caption.is_some() || style.caption_text.is_some();
    }

    /// The regions wanted now. Win32 has no system material for part of a
    /// window, so this does nothing (see the module documentation).
    pub(crate) fn set_regions(&mut self, _regions: &[Region], _scale: f64) {}

    /// The system's appearance: delivered by the controls backend on
    /// Windows, so never here.
    pub(crate) fn take_appearance(&mut self) -> Option<SystemAppearance> {
        None
    }
}

impl Drop for Backend {
    /// Put back what was changed, if the window is still there: a backend
    /// can be dropped while its window lives on.
    fn drop(&mut self) {
        if !self.is_ours() {
            return;
        }
        if self.touched.backdrop {
            // `DWMSBT_AUTO` is the attribute's documented default.
            self.set(w::DwmAttr::SystemBackdropType(co::DWMSBT::AUTO));
        }
        if self.touched.margins {
            let _ = self
                .hwnd
                .DwmExtendFrameIntoClientArea(&w::MARGINS::default());
        }
        self.apply_redirection_alpha(false);
        if self.touched.dark {
            let dark = crate::win::read_appearance().dark;
            self.set(w::DwmAttr::UseImmersiveDarkMode(dark));
        }
        if self.touched.corners {
            self.set(w::DwmAttr::WindowCornerPreference(co::DWMWCP::DEFAULT));
        }
        if self.touched.colours {
            let default = colour_attr(DWMWA_COLOR_DEFAULT);
            self.set(w::DwmAttr::BorderColor(default));
            self.set(w::DwmAttr::CaptionColor(default));
            self.set(w::DwmAttr::TextColor(default));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_attribute_numbers_are_the_documented_ones() {
        assert_eq!(co::DWMWA::USE_IMMERSIVE_DARK_MODE.raw(), 20);
        assert_eq!(co::DWMWA::WINDOW_CORNER_PREFERENCE.raw(), 33);
        assert_eq!(co::DWMWA::BORDER_COLOR.raw(), 34);
        assert_eq!(co::DWMWA::CAPTION_COLOR.raw(), 35);
        assert_eq!(co::DWMWA::TEXT_COLOR.raw(), 36);
        assert_eq!(co::DWMWA::SYSTEMBACKDROP_TYPE.raw(), 38);
        assert_eq!(DWMWA_REDIRECTIONBITMAP_ALPHA, 39);
        assert_eq!(DWMWA_COLOR_DEFAULT, 0xFFFF_FFFF);
        assert_eq!(DWMWA_COLOR_NONE, 0xFFFF_FFFE);
        assert_eq!(
            [
                co::DWMSBT::AUTO,
                co::DWMSBT::NONE,
                co::DWMSBT::MAINWINDOW,
                co::DWMSBT::TRANSIENTWINDOW,
                co::DWMSBT::TABBEDWINDOW,
            ]
            .map(|value| value.raw()),
            [0, 1, 2, 3, 4]
        );
        assert_eq!(
            [
                co::DWMWCP::DEFAULT,
                co::DWMWCP::DONOTROUND,
                co::DWMWCP::ROUND,
                co::DWMWCP::ROUNDSMALL,
            ]
            .map(|value| value.raw()),
            [0, 1, 2, 3]
        );
        assert_eq!(std::mem::size_of::<OsVersionInfo>(), 276);
    }

    #[test]
    fn a_colour_is_stored_red_first_without_alpha() {
        assert_eq!(colorref(Argb(0xFF12_3456)), 0x0056_3412);
        assert_eq!(colorref(Argb(0x8012_3456)), 0x0056_3412);
        assert_eq!(colour_value(None), DWMWA_COLOR_DEFAULT);
        assert_eq!(colour_value(Some(Argb::rgb(0xFF0000))), 0x0000_00FF);
        assert_eq!(border_value(None), DWMWA_COLOR_DEFAULT);
        assert_eq!(border_value(Some(Argb::TRANSPARENT)), DWMWA_COLOR_NONE);
        assert_eq!(border_value(Some(Argb::rgb(0x0000FF))), 0x00FF_0000);
    }

    #[test]
    fn each_material_has_its_backdrop() {
        let expect = [
            (NativeMaterial::None, co::DWMSBT::NONE),
            (NativeMaterial::Window, co::DWMSBT::MAINWINDOW),
            (NativeMaterial::Sidebar, co::DWMSBT::TABBEDWINDOW),
            (NativeMaterial::Toolbar, co::DWMSBT::TABBEDWINDOW),
            (NativeMaterial::Menu, co::DWMSBT::TRANSIENTWINDOW),
            (NativeMaterial::Popover, co::DWMSBT::TRANSIENTWINDOW),
            (NativeMaterial::Hud, co::DWMSBT::TRANSIENTWINDOW),
            (NativeMaterial::Glass, co::DWMSBT::TRANSIENTWINDOW),
        ];
        for (material, backdrop) in expect {
            assert_eq!(backdrop_type(material), backdrop, "{material:?}");
        }
        assert_eq!(
            corner_preference(FrameCorners::Square),
            co::DWMWCP::DONOTROUND
        );
    }

    #[test]
    fn what_is_supported_follows_the_build() {
        let at = |build| support_for(Some(build));
        assert_eq!(support_for(None), MaterialSupport::default());
        assert_eq!(at(19045), MaterialSupport::default());
        assert!(at(22000).frame && !at(22000).backdrop);
        assert!(at(22621).frame && at(22621).backdrop);
        for build in [22000, 22621, 26100, 26300] {
            assert!(!at(build).regions && !at(build).glass);
        }
    }

    #[test]
    fn the_system_says_which_build_it_is() {
        // Windows 10 and 11 are all build 10240 or later.
        if let Some(build) = os_build() {
            assert!(build >= 10240, "build {build}");
        }
    }
}
