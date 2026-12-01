//! End-to-end parity tests for the opt-in native Win32 host without `winit`.
//!
//! Run on Windows with:
//! ```sh
//! cargo test -p liminalkit --no-default-features --features win32-host,native,gpu,accessibility --test win32_host_parity -- --ignored --test-threads=1 --nocapture
//! ```

#![cfg(all(windows, feature = "win32-host"))]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use liminalkit::prelude::*;

struct ExitAfterDraw {
    frames: Rc<Cell<u32>>,
}

impl Screen for ExitAfterDraw {
    fn draw(&mut self, ui: &mut Ui<'_>, ctx: &mut Context) {
        ui.painter.clear(ui.theme.background);
        ui.heading(ui.rect(16, 16, 200, 28), "Win32 App parity");
        let n = self.frames.get() + 1;
        self.frames.set(n);
        ctx.title = Some(format!("Win32 parity frame {n}"));
        if n >= 1 {
            ctx.exit = true;
        }
    }
}

#[test]
#[ignore = "opens a real Win32 window through App<S> without winit"]
fn app_screen_runs_and_exits_from_draw_on_win32_host() {
    let frames = Rc::new(Cell::new(0));
    App::new(
        ExitAfterDraw {
            frames: frames.clone(),
        },
        liminalkit_test_fonts::set(),
    )
    .run(WindowConfig::new("Win32 App test", 320.0, 200.0).corner_resize())
    .expect("run App on win32-host");
    assert_eq!(frames.get(), 1);
}

#[cfg(feature = "native")]
#[test]
#[ignore = "exercises real Win32 NativeControls and NativeMaterials on win32-host without winit"]
fn native_controls_and_materials_attach_and_act_on_win32_host() {
    use liminalkit::native::{ControlId, NativeControls, NativeMaterial};

    struct ControlsApp {
        native: NativeControls,
        button: ControlId,
        check: ControlId,
        frame: u32,
        hwnds_created: Rc<Cell<bool>>,
        materials_attached: Rc<Cell<bool>>,
        errors: Rc<RefCell<Vec<String>>>,
    }

    impl PixelApp for ControlsApp {
        fn render(&mut self, buffer: &mut WindowBuffer, scale: Scale) {
            buffer.pixels.fill(0x001a_2026);
            self.native.materials().set_backdrop(NativeMaterial::Window);
            self.native
                .place(self.button, scale.rect(Rect::new(12, 12, 96, 28)));
            self.native
                .place(self.check, scale.rect(Rect::new(12, 48, 120, 24)));
            if self.frame == 1 {
                self.materials_attached
                    .set(self.native.materials().support().backdrop);
                self.hwnds_created.set(
                    self.native.hwnd(self.button).is_some()
                        && self.native.hwnd(self.check).is_some(),
                );
            }
            self.frame += 1;
        }

        fn animation_interval(&self) -> Option<std::time::Duration> {
            Some(std::time::Duration::from_millis(20))
        }

        fn should_exit(&self) -> bool {
            self.frame >= 2
        }

        fn on_host_error(&mut self, error: &str) {
            self.errors.borrow_mut().push(error.to_owned());
        }
    }

    let native = NativeControls::new();
    assert!(native.is_native(), "Windows should use real Win32 controls");
    let button = native.button("Run");
    let check = native.checkbox("Active", false);
    let hwnds_created = Rc::new(Cell::new(false));
    let materials_attached = Rc::new(Cell::new(false));
    let errors = Rc::new(RefCell::new(Vec::new()));

    let app = native.host(ControlsApp {
        native: native.clone(),
        button,
        check,
        frame: 0,
        hwnds_created: hwnds_created.clone(),
        materials_attached: materials_attached.clone(),
        errors: errors.clone(),
    });

    liminalkit::windowing::win32::run_app(
        app,
        WindowConfig::new("Win32 NativeControls test", 320.0, 200.0),
    )
    .expect("run NativeControls on win32-host");

    assert!(errors.borrow().is_empty(), "errors: {:?}", errors.borrow());
    assert!(hwnds_created.get(), "real Win32 control HWNDs created");
    println!(
        "WIN32 NATIVE | controls=ok | backdrop_support={}",
        materials_attached.get()
    );
}

#[cfg(feature = "gpu")]
#[test]
#[ignore = "presents opaque and see-through frames with GpuPresenter on win32-host without winit"]
fn gpu_presenter_runs_opaque_and_transparent_on_win32_host() {
    use liminalkit::effects::theme::MaterialTheme;
    use liminalkit::ui::Materials;

    struct GpuScreen {
        frames: Rc<Cell<u32>>,
        saw_see_through: Rc<Cell<bool>>,
        errors: Rc<RefCell<Vec<String>>>,
    }

    impl Screen for GpuScreen {
        fn draw(&mut self, ui: &mut Ui<'_>, ctx: &mut Context) {
            if !ctx.see_through {
                ui.painter.clear(ui.theme.background);
            }
            let _ = ui.button(ui.rect(20, 20, 140, 36), "GPU button");
            self.saw_see_through.set(ctx.see_through);
            let n = self.frames.get() + 1;
            self.frames.set(n);
            if n >= 2 {
                ctx.exit = true;
            } else {
                ctx.request_frame();
            }
        }

        fn on_host_error(&mut self, error: &str) {
            self.errors.borrow_mut().push(error.to_owned());
        }
    }

    for transparent in [false, true] {
        let frames = Rc::new(Cell::new(0));
        let saw_see_through = Rc::new(Cell::new(false));
        let errors = Rc::new(RefCell::new(Vec::new()));
        let app = App::new(
            GpuScreen {
                frames: frames.clone(),
                saw_see_through: saw_see_through.clone(),
                errors: errors.clone(),
            },
            liminalkit_test_fonts::set(),
        )
        .materials(Materials::new(MaterialTheme::for_appearance(
            &liminalkit::shell::SystemAppearance::default(),
        )));

        app.run_with_surface_presenter(
            WindowConfig::new("Win32 GPU test", 320.0, 200.0).transparent(transparent),
            liminalkit::gpu::surface_presenter_or_software(),
        )
        .expect("run GpuPresenter on win32-host");

        assert!(errors.borrow().is_empty(), "errors: {:?}", errors.borrow());
        assert!(frames.get() >= 2);
        println!(
            "WIN32 GPU | transparent={transparent} | frames={} | see_through={}",
            frames.get(),
            saw_see_through.get()
        );
    }
}
