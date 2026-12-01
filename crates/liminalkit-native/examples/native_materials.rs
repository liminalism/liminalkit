//! The system's own materials behind a liminalkit window. EXPERIMENTAL.
//!
//! ```sh
//! cargo run -p liminalkit-native --example native_materials
//! cargo run -p liminalkit-native --example native_materials -- --selftest
//! ```
//!
//! Opens a window, asks for a dark frame and a Mica backdrop, and places a
//! sidebar region every frame. It prints what the running
//! system says it provides ([`NativeMaterials::support`]) and every
//! [`SystemAppearance`] it is handed. Where the system does not draw the
//! sidebar's material, the example draws its own. Escape quits.
//!
//! The backdrop shows under the drawn content only in a transparent window
//! with a see-through presenter. This example uses the default software
//! presenter in an opaque window, so on Windows the backdrop is seen in the
//! title bar and the content stays solid; `material_lab --gpu` in the
//! `liminalkit` crate (features `gpu,native`) shows it under a sidebar.
//!
//! `--selftest` applies each frame attribute and each backdrop in turn and
//! reads back, with `DwmGetWindowAttribute`, what Windows lets be read back.
//! It prints PASS, FAIL or SKIP per check and exits 1 if anything failed.
//! The documentation marks most frame attributes as set-only; reading one
//! of those back is tried, and a refusal is a SKIP, not a failure.
//! Elsewhere it checks that what is reported is consistent.

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use liminalkit::effects::geom::Argb;
use liminalkit::native::{
    FrameCorners, FrameStyle, NativeControls, NativeMaterial, NativeMaterials,
};
use liminalkit::prelude::*;
use liminalkit::shell::SystemAppearance;

const TITLE: &str = "liminalkit native materials";
const SELFTEST_TITLE: &str = "liminalkit native materials self-test";
/// The sidebar's region id.
const SIDEBAR: u32 = 1;

/// One thing the self-test asks for, then checks on the next frame.
#[derive(Clone, Copy, Debug)]
enum Step {
    Frame(FrameStyle),
    Backdrop(NativeMaterial),
}

fn steps() -> Vec<Step> {
    let mut steps = vec![
        Step::Frame(FrameStyle {
            dark: Some(true),
            ..FrameStyle::default()
        }),
        Step::Frame(FrameStyle {
            dark: Some(false),
            corners: FrameCorners::Square,
            ..FrameStyle::default()
        }),
        Step::Frame(FrameStyle {
            dark: Some(true),
            corners: FrameCorners::RoundSmall,
            border: Some(Argb::rgb(0x3366CC)),
            caption: Some(Argb::rgb(0x202020)),
            caption_text: Some(Argb::rgb(0xF0F0F0)),
        }),
        Step::Frame(FrameStyle {
            corners: FrameCorners::Round,
            border: Some(Argb::TRANSPARENT),
            ..FrameStyle::default()
        }),
        Step::Frame(FrameStyle::default()),
    ];
    for material in [
        NativeMaterial::Window,
        NativeMaterial::Sidebar,
        NativeMaterial::Toolbar,
        NativeMaterial::Menu,
        NativeMaterial::Popover,
        NativeMaterial::Hud,
        NativeMaterial::Glass,
        NativeMaterial::None,
    ] {
        steps.push(Step::Backdrop(material));
    }
    steps
}

#[derive(Default)]
struct Report {
    passed: u32,
    failed: u32,
    skipped: u32,
}

impl Report {
    fn check(&mut self, ok: bool, what: &str, detail: &str) {
        if ok {
            self.passed += 1;
            println!("PASS {what}");
        } else {
            self.failed += 1;
            println!("FAIL {what}: {detail}");
        }
    }

    fn skip(&mut self, what: &str, why: &str) {
        self.skipped += 1;
        println!("SKIP {what}: {why}");
    }
}

struct Demo {
    materials: NativeMaterials,
    frame: u32,
    selftest: Option<Vec<Step>>,
    report: Rc<RefCell<Report>>,
    /// The step applied on the last frame, checked on this one.
    pending: Option<Step>,
}

impl Demo {
    fn sidebar(&self, ui: &Ui<'_>) -> Rect {
        Rect::new(0, 0, ui.px(180), ui.painter.height())
    }

    fn draw_content(&self, ui: &mut Ui<'_>) {
        ui.painter.clear(ui.theme.background);
        let sidebar = self.sidebar(ui);
        // Every frame it is wanted; where the system does not draw it, the
        // application does.
        self.materials
            .region(SIDEBAR, sidebar, NativeMaterial::Sidebar, 0.0);
        if !self.materials.provides(NativeMaterial::Sidebar) {
            ui.painter.fill_rect(sidebar, ui.theme.panel);
        }
        let text = ui.theme.text;
        let rows = vstack(
            Rect::new(sidebar.x + ui.px(12), ui.px(12), sidebar.w, ui.px(200)),
            4,
            &[Length::Px(ui.px(24)); 3],
        );
        for (row, line) in rows.iter().zip(["Library", "Recent", "Shared"]) {
            ui.label(*row, line, text, Align::Left);
        }
        let support = self.materials.support();
        let page = Rect::new(sidebar.w + ui.px(16), ui.px(12), ui.px(420), ui.px(120));
        let lines = vstack(page, 4, &[Length::Px(ui.px(24)); 4]);
        ui.heading(lines[0], "Native materials");
        let detail = [
            format!("backdrop {}, regions {}", support.backdrop, support.regions),
            format!("glass {}, frame {}", support.glass, support.frame),
            "Escape quits.".to_owned(),
        ];
        for (row, line) in lines[1..].iter().zip(&detail) {
            ui.label(*row, line, text, Align::Left);
        }
    }

    /// One frame of the self-test: check what the last frame asked for,
    /// then ask for the next thing. Whether it is finished.
    fn selftest_frame(&mut self) -> bool {
        if self.frame == 1 {
            // The materials attached when the window was made.
            self.check_support();
        }
        if let Some(step) = self.pending.take() {
            os::check(&mut self.report.borrow_mut(), step);
        }
        let Some(steps) = &mut self.selftest else {
            return true;
        };
        if steps.is_empty() {
            return true;
        }
        let step = steps.remove(0);
        match step {
            Step::Frame(style) => self.materials.set_frame(style),
            Step::Backdrop(material) => self.materials.set_backdrop(material),
        }
        self.pending = Some(step);
        false
    }

    fn check_support(&mut self) {
        let support = self.materials.support();
        println!("support: {support:?}");
        let mut report = self.report.borrow_mut();
        report.check(
            !support.regions || support.backdrop,
            "regions are only reported with a backdrop",
            &format!("{support:?}"),
        );
        report.check(
            support.regions == self.materials.provides(NativeMaterial::Sidebar),
            "provides() follows support().regions",
            &format!("{support:?}"),
        );
        report.check(
            !self.materials.provides(NativeMaterial::None),
            "the None material is never provided",
            "",
        );
        os::check_support(&mut report, support);
    }
}

impl Screen for Demo {
    fn draw(&mut self, ui: &mut Ui<'_>, ctx: &mut Context) {
        self.frame += 1;
        if ctx.key_pressed(KeyInput::Escape) {
            ctx.exit = true;
        }
        if self.selftest.is_none() && self.frame == 1 {
            println!("support: {:?}", self.materials.support());
            self.materials.set_frame(FrameStyle {
                dark: Some(true),
                ..FrameStyle::default()
            });
            self.materials.set_backdrop(NativeMaterial::Window);
        }
        self.draw_content(ui);
        if self.selftest.is_some() && self.selftest_frame() {
            ctx.exit = true;
        }
    }

    fn title(&self) -> &str {
        if self.selftest.is_some() {
            SELFTEST_TITLE
        } else {
            TITLE
        }
    }

    fn on_appearance(&mut self, appearance: &SystemAppearance) {
        println!("appearance: {appearance:?}");
    }

    fn animation_interval(&self) -> Option<Duration> {
        // The self-test needs frames to come without input.
        self.selftest.as_ref().map(|_| Duration::from_millis(30))
    }
}

#[cfg(target_os = "windows")]
mod os {
    //! Reading back what Windows lets be read back.

    use std::ffi::c_void;

    use liminalkit::native::winsafe::{self as w, HWND};
    use liminalkit::native::{FrameCorners, MaterialSupport, NativeMaterial};

    use super::{Report, Step, SELFTEST_TITLE};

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
        fn DwmGetWindowAttribute(
            hwnd: *mut c_void,
            attribute: u32,
            value: *mut c_void,
            size: u32,
        ) -> i32;
    }

    fn build() -> Option<u32> {
        let mut info = OsVersionInfo {
            size: std::mem::size_of::<OsVersionInfo>() as u32,
            major: 0,
            minor: 0,
            build: 0,
            platform: 0,
            service_pack: [0; 128],
        };
        // SAFETY: fills the RTL_OSVERSIONINFOW whose size it is given.
        let status = unsafe { RtlGetVersion(&mut info) };
        (status >= 0 && info.major >= 10).then_some(info.build)
    }

    /// The self-test's window, if it is this process's.
    fn window() -> Option<HWND> {
        let hwnd = HWND::FindWindow(None, Some(SELFTEST_TITLE)).ok()??;
        (hwnd.GetWindowThreadProcessId().1 == w::GetCurrentProcessId()).then_some(hwnd)
    }

    /// A 32-bit window attribute, or the HRESULT that refused it.
    fn read(hwnd: &HWND, attribute: u32) -> Result<u32, String> {
        let mut value: u32 = 0;
        // SAFETY: every attribute read here is a BOOL, an enumeration, a
        // COLORREF or a UINT: four bytes, into a live u32 of that size.
        let result = unsafe {
            DwmGetWindowAttribute(
                hwnd.ptr(),
                attribute,
                std::ptr::from_mut(&mut value).cast(),
                4,
            )
        };
        if result >= 0 {
            Ok(value)
        } else {
            Err(format!("HRESULT 0x{:08X}", result as u32))
        }
    }

    pub fn check_support(report: &mut Report, support: MaterialSupport) {
        let build = build();
        println!("Windows build: {build:?}");
        let build = build.unwrap_or(0);
        report.check(
            support.frame == (build >= 22000),
            "frame support follows build 22000",
            &format!("{support:?}"),
        );
        report.check(
            support.backdrop == (build >= 22621),
            "backdrop support follows build 22621",
            &format!("{support:?}"),
        );
        report.check(
            !support.regions && !support.glass,
            "no regions and no glass on Windows",
            &format!("{support:?}"),
        );
        let Some(hwnd) = window() else {
            report.check(false, "the self-test window is found", "FindWindow");
            return;
        };
        // A get-only attribute from the same build as the frame ones.
        match read(&hwnd, 37) {
            Ok(width) => println!("INFO DWMWA_VISIBLE_FRAME_BORDER_THICKNESS = {width}"),
            Err(error) => println!("INFO DWMWA_VISIBLE_FRAME_BORDER_THICKNESS: {error}"),
        }
    }

    fn backdrop_value(material: NativeMaterial) -> u32 {
        match material {
            NativeMaterial::None => 1,
            NativeMaterial::Window => 2,
            NativeMaterial::Sidebar | NativeMaterial::Toolbar => 4,
            _ => 3,
        }
    }

    fn colour(value: Option<liminalkit::effects::geom::Argb>, border: bool) -> u32 {
        match value {
            None => 0xFFFF_FFFF,
            Some(colour) if border && colour.alpha() == 0 => 0xFFFF_FFFE,
            Some(colour) => {
                let [_, red, green, blue] = colour.channels();
                u32::from(red) | u32::from(green) << 8 | u32::from(blue) << 16
            }
        }
    }

    /// A set-only attribute: compare it if Windows reads it back anyway.
    fn compare(report: &mut Report, hwnd: &HWND, attribute: u32, want: u32, what: &str) {
        match read(hwnd, attribute) {
            Ok(got) => report.check(
                got == want,
                what,
                &format!("attribute {attribute}: read {got:#X}, wanted {want:#X}"),
            ),
            Err(error) => report.skip(
                what,
                &format!("attribute {attribute} not readable ({error}); documented set-only"),
            ),
        }
    }

    pub fn check(report: &mut Report, step: Step) {
        let Some(hwnd) = window() else {
            report.check(false, "the self-test window is found", "FindWindow");
            return;
        };
        match step {
            Step::Backdrop(material) => {
                let want = backdrop_value(material);
                let what = format!("backdrop {material:?} reads back as DWMSBT {want}");
                match read(&hwnd, 38) {
                    Ok(got) => report.check(got == want, &what, &format!("read {got}")),
                    Err(error) => report.check(false, &what, &error),
                }
            }
            Step::Frame(style) => {
                let label = format!("{style:?}");
                if let Some(dark) = style.dark {
                    let what = format!("dark title bar {dark} ({label})");
                    compare(report, &hwnd, 20, u32::from(dark), &what);
                }
                let corners = match style.corners {
                    FrameCorners::Default => 0,
                    FrameCorners::Square => 1,
                    FrameCorners::Round => 2,
                    FrameCorners::RoundSmall => 3,
                };
                compare(report, &hwnd, 33, corners, &format!("corners ({label})"));
                let colours = [
                    (34, colour(style.border, true), "border colour"),
                    (35, colour(style.caption, false), "caption colour"),
                    (36, colour(style.caption_text, false), "caption text colour"),
                ];
                for (attribute, want, name) in colours {
                    compare(report, &hwnd, attribute, want, &format!("{name} ({label})"));
                }
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod os {
    //! Nothing can be read back here; what is reported is checked for
    //! consistency.

    use liminalkit::native::MaterialSupport;

    use super::{Report, Step};

    pub fn check_support(report: &mut Report, support: MaterialSupport) {
        report.check(
            !support.frame || cfg!(target_os = "macos"),
            "the frame is only styled on Windows and macOS",
            &format!("{support:?}"),
        );
    }

    pub fn check(report: &mut Report, step: Step) {
        report.skip(&format!("{step:?}"), "no read-back on this platform");
    }
}

fn main() {
    let selftest = std::env::args().any(|arg| arg == "--selftest");
    let controls = NativeControls::new();
    let materials = controls.materials();
    let report = Rc::new(RefCell::new(Report::default()));
    let screen = Demo {
        materials,
        frame: 0,
        selftest: selftest.then(steps),
        report: report.clone(),
        pending: None,
    };
    let title = if selftest { SELFTEST_TITLE } else { TITLE };
    let config = WindowConfig::new(title, 640.0, 360.0);
    let app = App::new(screen, liminalkit_test_fonts::set());
    let result = run_app(controls.host(app), config);
    let report = report.borrow();
    if let Err(error) = result {
        println!("FAIL run_app: {error}");
        std::process::exit(1);
    }
    if !selftest {
        return;
    }
    println!(
        "native_materials self-test: {} passed, {} failed, {} skipped",
        report.passed, report.failed, report.skipped
    );
    if report.failed > 0 {
        std::process::exit(1);
    }
}
