use std::time::Instant;

use liminalkit_shell::{TouchEvent, TouchId, TouchPhase, TouchState};
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::{
    Input::Pointer::*,
    WindowsAndMessaging::{GetMessageExtraInfo, PT_TOUCH, TOUCH_MASK_PRESSURE},
};

use crate::PixelApp;

pub(super) type PointerSample = POINTER_TOUCH_INFO;

pub(super) unsafe fn is_touch(id: u32) -> bool {
    let mut kind = 0;
    GetPointerType(id, &mut kind) != 0 && kind == PT_TOUCH
}

pub(super) unsafe fn read(
    hwnd: HWND,
    id: u32,
    history: &mut Vec<PointerSample>,
    mut deliver: impl FnMut(TouchEvent),
) -> bool {
    let mut latest = PointerSample::default();
    if GetPointerTouchInfo(id, &mut latest) == 0 {
        return false;
    }
    let received = Instant::now();
    let mut count = latest.pointerInfo.historyCount;
    // In the normal case the newest sample is already all we need. A
    // coalesced message can carry updates that preceded the newest sample.
    if (2..=256).contains(&count) {
        history.resize(count as usize, PointerSample::default());
        if GetPointerTouchInfoHistory(id, &mut count, history.as_mut_ptr()) != 0 {
            for item in history.iter().take(count as usize).rev() {
                if let Some(event) = to_client(hwnd, item, received) {
                    deliver(event);
                }
            }
            return true;
        }
    }
    if let Some(event) = to_client(hwnd, &latest, received) {
        deliver(event);
    }
    true
}

unsafe fn to_client(hwnd: HWND, sample: &PointerSample, received: Instant) -> Option<TouchEvent> {
    let mut position = sample.pointerInfo.ptPixelLocation;
    if ScreenToClient(hwnd, &mut position) == 0 {
        return None;
    }
    translate(sample, position, received)
}

fn translate(sample: &PointerSample, position: POINT, received: Instant) -> Option<TouchEvent> {
    let pointer = &sample.pointerInfo;
    let flags = pointer.pointerFlags;
    let phase = if flags & POINTER_FLAG_CANCELED != 0 {
        TouchPhase::Cancelled
    } else if flags & POINTER_FLAG_UP != 0 {
        TouchPhase::Ended
    } else if flags & POINTER_FLAG_DOWN != 0 {
        TouchPhase::Started
    } else if flags & POINTER_FLAG_INCONTACT != 0 && flags & POINTER_FLAG_UPDATE != 0 {
        TouchPhase::Moved
    } else {
        return None;
    };
    Some(TouchEvent {
        id: TouchId {
            device: pointer.sourceDevice as usize as u64,
            contact: u64::from(pointer.pointerId),
        },
        phase,
        position: (f64::from(position.x), f64::from(position.y)),
        pressure: (sample.touchMask & TOUCH_MASK_PRESSURE != 0)
            .then(|| f64::from(sample.pressure.min(1024)) / 1024.0),
        received_at: received,
    })
}

pub(super) unsafe fn promoted_mouse() -> bool {
    // Windows marks mouse messages synthesized from a touch contact.
    const TOUCH_SIGNATURE: usize = 0xff51_5780;
    const TOUCH_MASK: usize = 0xffff_ff80;
    GetMessageExtraInfo() as usize & TOUCH_MASK == TOUCH_SIGNATURE
}

#[derive(Default)]
pub(super) struct Contacts(TouchState);

impl Contacts {
    pub(super) fn deliver(&mut self, event: TouchEvent, app: &mut dyn PixelApp) {
        let known = self.0.contacts().iter().any(|active| active.id == event.id);
        if known == (event.phase == TouchPhase::Started) {
            // Windows can repeat a start in coalesced history, or deliver a
            // belated release after focus/capture has already cancelled it.
            return;
        }
        self.0.update(event);
        app.on_touch(&event);
    }

    pub(super) fn cancel(&mut self, pointer: u32, app: &mut dyn PixelApp) {
        if let Some(mut event) = self
            .0
            .contacts()
            .iter()
            .find(|event| event.id.contact == u64::from(pointer))
            .copied()
        {
            event.phase = TouchPhase::Cancelled;
            event.received_at = Instant::now();
            self.deliver(event, app);
        }
    }

    pub(super) fn cancel_all(&mut self, app: &mut dyn PixelApp) {
        for event in self.0.cancel(Instant::now()) {
            app.on_touch(&event);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;

    use liminalkit_raster::WindowBuffer;
    use liminalkit_shell::{MouseButton, Scale};
    use raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, WindowFromPoint, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        TOUCH_MASK_CONTACTAREA, TOUCH_MASK_ORIENTATION,
    };

    use super::*;

    #[derive(Default)]
    struct Trace(Vec<TouchEvent>);

    impl PixelApp for Trace {
        fn render(&mut self, _: &mut WindowBuffer, _: Scale) {}

        fn on_touch(&mut self, event: &TouchEvent) {
            self.0.push(*event);
        }
    }

    fn sample(id: u32, flags: u32) -> PointerSample {
        PointerSample {
            pointerInfo: POINTER_INFO {
                pointerId: id,
                pointerFlags: flags,
                ..POINTER_INFO::default()
            },
            touchMask: TOUCH_MASK_PRESSURE,
            pressure: 256,
            ..PointerSample::default()
        }
    }

    #[test]
    fn cancellation_retires_only_the_contact_that_lost_capture() {
        let now = Instant::now();
        let event = |id, flags| translate(&sample(id, flags), POINT { x: -5, y: 40 }, now).unwrap();
        let mut contacts = Contacts::default();
        let mut trace = Trace::default();
        contacts.deliver(event(7, POINTER_FLAG_DOWN), &mut trace);
        contacts.deliver(event(7, POINTER_FLAG_DOWN), &mut trace);
        contacts.deliver(event(8, POINTER_FLAG_DOWN), &mut trace);
        contacts.cancel(7, &mut trace);
        contacts.deliver(event(7, POINTER_FLAG_UP), &mut trace);
        contacts.deliver(
            event(8, POINTER_FLAG_INCONTACT | POINTER_FLAG_UPDATE),
            &mut trace,
        );
        contacts.cancel_all(&mut trace);
        contacts.deliver(event(8, POINTER_FLAG_UP), &mut trace);
        contacts.deliver(event(7, POINTER_FLAG_DOWN), &mut trace);
        contacts.deliver(
            event(7, POINTER_FLAG_UP | POINTER_FLAG_CANCELED),
            &mut trace,
        );
        assert_eq!(
            trace
                .0
                .iter()
                .map(|e| (e.id.contact, e.phase))
                .collect::<Vec<_>>(),
            [
                (7, TouchPhase::Started),
                (8, TouchPhase::Started),
                (7, TouchPhase::Cancelled),
                (8, TouchPhase::Moved),
                (8, TouchPhase::Cancelled),
                (7, TouchPhase::Started),
                (7, TouchPhase::Cancelled),
            ]
        );
        assert_eq!(trace.0[0].position, (-5.0, 40.0));
        assert_eq!(trace.0[0].pressure, Some(0.25));
    }

    #[derive(Default)]
    struct LiveTrace {
        contacts: Vec<TouchEvent>,
        mouse_presses: u32,
        error: Option<String>,
    }

    struct InjectionApp {
        trace: Rc<RefCell<LiveTrace>>,
        hwnd: HWND,
        phase: usize,
        last_contact: Option<PointerSample>,
        deadline: Instant,
    }

    impl PixelApp for InjectionApp {
        fn on_window_attached(&mut self, window: &dyn crate::WindowHandles) {
            let RawWindowHandle::Win32(handle) = window.window_handle().unwrap().as_raw() else {
                panic!("expected a Win32 window");
            };
            self.hwnd = handle.hwnd.get() as HWND;
            // SAFETY: keep the short-lived fixture above ordinary windows.
            assert_ne!(
                unsafe {
                    SetWindowPos(
                        self.hwnd,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                    )
                },
                0
            );
        }

        fn render(&mut self, buffer: &mut WindowBuffer, _: Scale) {
            buffer.pixels.fill(0x0040_6080);
        }

        fn on_touch(&mut self, event: &TouchEvent) {
            self.trace.borrow_mut().contacts.push(*event);
        }

        fn on_mouse(&mut self, _: MouseButton, pressed: bool) {
            if pressed {
                self.trace.borrow_mut().mouse_presses += 1;
            }
        }

        fn animation_interval(&self) -> Option<Duration> {
            Some(Duration::from_millis(60))
        }

        fn tick(&mut self) {
            if self.phase >= 3 {
                return;
            }
            // SAFETY: inject only at a point belonging to this visible test
            // window. Never send the start or the update to another window.
            unsafe {
                let mut position = POINT {
                    x: if self.phase == 0 { 60 } else { 70 },
                    y: 60,
                };
                if ClientToScreen(self.hwnd, &mut position) == 0
                    || WindowFromPoint(position) != self.hwnd
                {
                    self.trace.borrow_mut().error =
                        Some("test window is not exposed on the input desktop".into());
                    return;
                }
                let flags = [
                    POINTER_FLAG_DOWN | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT,
                    POINTER_FLAG_UPDATE | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT,
                    POINTER_FLAG_UP,
                ][self.phase];
                let mut contact = sample(1, flags);
                contact.pointerInfo.pointerType = PT_TOUCH;
                contact.pointerInfo.ptPixelLocation = position;
                contact.touchMask =
                    TOUCH_MASK_CONTACTAREA | TOUCH_MASK_ORIENTATION | TOUCH_MASK_PRESSURE;
                contact.orientation = 90;
                contact.rcContact = RECT {
                    left: position.x - 2,
                    top: position.y - 2,
                    right: position.x + 2,
                    bottom: position.y + 2,
                };
                if InjectTouchInput(1, &contact) == 0 {
                    self.trace.borrow_mut().error = Some(format!(
                        "phase {}: {}",
                        self.phase,
                        std::io::Error::last_os_error()
                    ));
                    return;
                }
                self.phase += 1;
                self.last_contact = (self.phase < 3).then_some(contact);
            }
        }

        fn should_exit(&self) -> bool {
            let trace = self.trace.borrow();
            trace.error.is_some()
                || trace.contacts.iter().any(|contact| {
                    matches!(contact.phase, TouchPhase::Ended | TouchPhase::Cancelled)
                })
                || Instant::now() >= self.deadline
        }
    }

    impl Drop for InjectionApp {
        fn drop(&mut self) {
            if let Some(mut contact) = self.last_contact.take() {
                contact.pointerInfo.pointerFlags = POINTER_FLAG_UP | POINTER_FLAG_CANCELED;
                // SAFETY: release the contact this test injected earlier.
                unsafe { InjectTouchInput(1, &contact) };
            }
        }
    }

    #[test]
    #[ignore = "sends a Windows touch gesture to an exposed test window on an interactive desktop"]
    fn injected_contact_reaches_win32_without_a_duplicate_mouse_press() {
        // SAFETY: initializes touch injection in the test process only.
        assert_ne!(
            unsafe { InitializeTouchInjection(1, TOUCH_FEEDBACK_NONE) },
            0
        );
        let trace = Rc::new(RefCell::new(LiveTrace::default()));
        let app = InjectionApp {
            trace: trace.clone(),
            hwnd: std::ptr::null_mut(),
            phase: 0,
            last_contact: None,
            deadline: Instant::now() + Duration::from_secs(3),
        };
        crate::win32::run_app(
            app,
            crate::WindowConfig::new("Win32 touch test", 320.0, 200.0),
        )
        .unwrap();
        let trace = trace.borrow();
        assert!(trace.error.is_none(), "{:?}", trace.error);
        assert_eq!(
            trace.contacts.first().map(|e| e.phase),
            Some(TouchPhase::Started)
        );
        assert!(trace.contacts.iter().any(|e| e.phase == TouchPhase::Moved));
        assert_eq!(
            trace.contacts.last().map(|e| e.phase),
            Some(TouchPhase::Ended)
        );
        assert_eq!(trace.mouse_presses, 0);
    }
}
