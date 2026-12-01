use std::cell::{Cell, RefCell};
use std::sync::mpsc;

use accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use accesskit_windows::{Adapter, HWND, LPARAM, LRESULT, WPARAM};

use crate::{PixelApp, Waker};

pub(super) struct Accessibility {
    adapter: RefCell<Adapter>,
    active: Cell<bool>,
    actions: mpsc::Receiver<ActionRequest>,
}

#[derive(Default)]
struct Activation(bool);

impl ActivationHandler for Activation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0 = true;
        // The next frame supplies the full tree, including the controls
        // drawn by the app. UIA receives a placeholder in the meantime.
        None
    }
}

struct Actions {
    send: mpsc::Sender<ActionRequest>,
    waker: Waker,
}

impl ActionHandler for Actions {
    fn do_action(&mut self, request: ActionRequest) {
        // A UIA client can call this from a different thread.
        if self.send.send(request).is_ok() {
            self.waker.wake();
        }
    }
}

impl Accessibility {
    pub(super) fn new(hwnd: HWND, waker: Waker) -> Self {
        let (send, actions) = mpsc::channel();
        Self {
            adapter: RefCell::new(Adapter::new(hwnd, false, Actions { send, waker })),
            active: Cell::new(false),
            actions,
        }
    }

    pub(super) fn handle_get_object(
        &self,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Option<(LRESULT, bool)> {
        let mut activation = Activation::default();
        let result =
            self.adapter
                .borrow_mut()
                .handle_wm_getobject(wparam, lparam, &mut activation)?;
        let activated = activation.0;
        if activated {
            self.active.set(true);
        }
        // UIA can reenter the window procedure during the conversion.
        Some((result.into(), activated))
    }

    pub(super) fn deliver_actions(&self, app: &mut dyn PixelApp) {
        for request in self.actions.try_iter() {
            app.on_accessibility_action(request);
        }
    }

    pub(super) fn update_focus(&self, focused: bool) {
        let events = self.adapter.borrow_mut().update_window_focus_state(focused);
        if let Some(events) = events {
            events.raise();
        }
    }

    pub(super) fn publish(&self, app: &mut dyn PixelApp) {
        if self.is_active() {
            if let Some(tree) = app.accessibility_tree() {
                let events = self.adapter.borrow_mut().update_if_active(|| tree);
                if let Some(events) = events {
                    events.raise();
                }
            }
        }
    }

    pub(super) fn is_active(&self) -> bool {
        self.active.get()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use accesskit::{Action, Node, NodeId, Role, TreeId, TreeInfo};
    use liminalkit_raster::WindowBuffer;
    use liminalkit_shell::Scale;
    use raw_window_handle::RawWindowHandle;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED,
    };
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationInvokePattern, TreeScope_Descendants,
        UIA_InvokePatternId,
    };

    use super::*;
    use crate::{win32, WindowConfig, WindowHandles};

    const ROOT: NodeId = NodeId(1);
    const BUTTON: NodeId = NodeId(2);
    const BUTTON_NAME: &str = "Native Win32 test button";

    #[derive(Default)]
    struct Outcome {
        client: Option<Result<(), String>>,
        invoked: bool,
        deactivated: bool,
        publications: u32,
    }

    struct App {
        outcome: Rc<RefCell<Outcome>>,
        wake: Option<Waker>,
        result: Option<mpsc::Receiver<Result<(), String>>>,
    }

    impl PixelApp for App {
        fn attach(&mut self, waker: Waker) {
            self.wake = Some(waker);
        }

        fn on_window_attached(&mut self, window: &dyn WindowHandles) {
            let handle = window.window_handle().expect("window handle");
            let RawWindowHandle::Win32(handle) = handle.as_raw() else {
                panic!("native Windows handle expected");
            };
            let hwnd = handle.hwnd.get();
            let wake = self.wake.take().expect("UI thread waker");
            let (send, receive) = mpsc::channel();
            self.result = Some(receive);
            std::thread::spawn(move || {
                // SAFETY: the host runs until the client thread publishes
                // its result. COM is initialized on this separate client.
                let result = unsafe { invoke_button(HWND(hwnd as _)) };
                let _ = send.send(result);
                wake.wake();
            });
        }

        fn render(&mut self, _: &mut WindowBuffer, _: Scale) {}

        fn accessibility_tree(&mut self) -> Option<TreeUpdate> {
            self.outcome.borrow_mut().publications += 1;
            let mut root = Node::new(Role::Window);
            root.set_children(vec![BUTTON]);
            let mut button = Node::new(Role::Button);
            button.set_label(BUTTON_NAME);
            button.set_bounds(accesskit::Rect::new(10.0, 10.0, 110.0, 40.0));
            button.add_action(Action::Click);
            Some(TreeUpdate {
                nodes: vec![(ROOT, root), (BUTTON, button)],
                tree: Some(TreeInfo::new(ROOT)),
                tree_id: TreeId::ROOT,
                focus: BUTTON,
            })
        }

        fn on_accessibility_action(&mut self, request: ActionRequest) {
            if request.action == Action::Click {
                assert_eq!(request.target_node, BUTTON);
                self.outcome.borrow_mut().invoked = true;
            }
        }

        fn on_accessibility_deactivated(&mut self) {
            self.outcome.borrow_mut().deactivated = true;
        }

        fn tick(&mut self) {
            if let Some(result) = self.result.as_ref().and_then(|rx| rx.try_recv().ok()) {
                self.outcome.borrow_mut().client = Some(result);
            }
        }

        fn should_exit(&self) -> bool {
            self.outcome.borrow().client.is_some()
        }
    }

    unsafe fn invoke_button(hwnd: HWND) -> Result<(), String> {
        struct Com;
        impl Drop for Com {
            fn drop(&mut self) {
                // SAFETY: this guard's thread successfully initialized COM.
                unsafe { CoUninitialize() };
            }
        }
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(|e| e.to_string())?;
        let _com = Com;
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| e.to_string())?;
        let condition = automation
            .CreateTrueCondition()
            .map_err(|e| e.to_string())?;
        let deadline = Instant::now() + Duration::from_secs(4);
        let mut last = String::new();
        while Instant::now() < deadline {
            let descendants = automation
                .ElementFromHandle(hwnd)
                .map_err(|e| format!("ElementFromHandle: {e}"))
                .and_then(|root| {
                    root.FindAll(TreeScope_Descendants, &condition)
                        .map_err(|e| format!("FindAll: {e}"))
                });
            last = match descendants {
                Ok(descendants) => {
                    let count = descendants.Length().map_err(|e| e.to_string())?;
                    let mut names = Vec::new();
                    for index in 0..count {
                        let element = descendants.GetElement(index).map_err(|e| e.to_string())?;
                        let name = element
                            .CurrentName()
                            .map_err(|e| e.to_string())?
                            .to_string();
                        if name == BUTTON_NAME {
                            let invoke: IUIAutomationInvokePattern = element
                                .GetCurrentPatternAs(UIA_InvokePatternId)
                                .map_err(|e| e.to_string())?;
                            return invoke.Invoke().map_err(|e| e.to_string());
                        }
                        names.push(name);
                    }
                    format!("found other descendants: {names:?}")
                }
                Err(error) => error,
            };
            std::thread::sleep(Duration::from_millis(25));
        }
        Err(format!(
            "UI Automation did not find the drawn button: {last}"
        ))
    }

    #[test]
    #[ignore = "uses a real Windows UI Automation client and HWND"]
    fn uia_client_discovers_and_invokes_a_drawn_button() {
        let outcome = Rc::new(RefCell::new(Outcome::default()));
        let app = App {
            outcome: outcome.clone(),
            wake: None,
            result: None,
        };
        win32::run_app(
            app,
            WindowConfig::new("LiminalKit UIA smoke test", 320.0, 200.0),
        )
        .expect("run native host");
        let outcome = outcome.borrow();
        assert_eq!(
            outcome.client,
            Some(Ok(())),
            "tree publications: {}",
            outcome.publications
        );
        assert!(outcome.invoked, "UI thread received the button action");
        assert!(
            outcome.deactivated,
            "the host released the active accessibility session"
        );
    }

    #[test]
    #[ignore = "uses a real Windows UI Automation client across two simultaneous Win32 windows"]
    fn uia_client_navigates_two_windows_invokes_and_closes_focused() {
        const FIRST_NAME: &str = "First Win32 accessibility button";
        const SECOND_NAME: &str = "Second Win32 accessibility button";

        #[derive(Default)]
        struct MultiOutcome {
            first_invoked: bool,
            second_invoked: bool,
            first_deactivated: bool,
            second_deactivated: bool,
            client: Option<Result<(), String>>,
        }

        struct MultiWin {
            label: &'static str,
            close_on_invoke: bool,
            invoked: bool,
            close_sent: bool,
            outcome: Rc<RefCell<MultiOutcome>>,
            hwnd_tx: Option<mpsc::Sender<isize>>,
            done_rx: Option<mpsc::Receiver<Result<(), String>>>,
        }

        impl PixelApp for MultiWin {
            fn on_window_attached(&mut self, window: &dyn WindowHandles) {
                let handle = window.window_handle().expect("window handle");
                let RawWindowHandle::Win32(handle) = handle.as_raw() else {
                    panic!("native Windows handle expected");
                };
                if let Some(tx) = self.hwnd_tx.take() {
                    let _ = tx.send(handle.hwnd.get());
                }
            }

            fn render(&mut self, _: &mut WindowBuffer, _: Scale) {}

            fn accessibility_tree(&mut self) -> Option<TreeUpdate> {
                let mut root = Node::new(Role::Window);
                root.set_children(vec![BUTTON]);
                let mut button = Node::new(Role::Button);
                button.set_label(self.label);
                button.set_bounds(accesskit::Rect::new(10.0, 10.0, 140.0, 44.0));
                button.add_action(Action::Click);
                Some(TreeUpdate {
                    nodes: vec![(ROOT, root), (BUTTON, button)],
                    tree: Some(TreeInfo::new(ROOT)),
                    tree_id: TreeId::ROOT,
                    focus: BUTTON,
                })
            }

            fn on_accessibility_action(&mut self, request: ActionRequest) {
                if request.action == Action::Click && request.target_node == BUTTON {
                    self.invoked = true;
                    let mut outcome = self.outcome.borrow_mut();
                    if self.close_on_invoke {
                        outcome.second_invoked = true;
                    } else {
                        outcome.first_invoked = true;
                    }
                }
            }

            fn on_accessibility_deactivated(&mut self) {
                let mut outcome = self.outcome.borrow_mut();
                if self.close_on_invoke {
                    outcome.second_deactivated = true;
                } else {
                    outcome.first_deactivated = true;
                }
            }

            fn poll_window(&mut self) -> Option<crate::WindowRequest> {
                if self.close_on_invoke && self.invoked && !self.close_sent {
                    self.close_sent = true;
                    Some(crate::WindowRequest::Close)
                } else {
                    None
                }
            }

            fn tick(&mut self) {
                if let Some(result) = self.done_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
                    self.outcome.borrow_mut().client = Some(result);
                }
            }

            fn should_exit(&self) -> bool {
                !self.close_on_invoke && self.outcome.borrow().client.is_some()
            }

            fn animation_interval(&self) -> Option<Duration> {
                Some(Duration::from_millis(25))
            }
        }

        unsafe fn invoke_named(hwnd: HWND, expected_name: &str) -> Result<(), String> {
            struct Com;
            impl Drop for Com {
                fn drop(&mut self) {
                    unsafe { CoUninitialize() };
                }
            }
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(|e| e.to_string())?;
            let _com = Com;
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| e.to_string())?;
            let condition = automation
                .CreateTrueCondition()
                .map_err(|e| e.to_string())?;
            let deadline = Instant::now() + Duration::from_secs(4);
            let mut last = String::new();
            while Instant::now() < deadline {
                let descendants = automation
                    .ElementFromHandle(hwnd)
                    .map_err(|e| format!("ElementFromHandle: {e}"))
                    .and_then(|root| {
                        root.FindAll(TreeScope_Descendants, &condition)
                            .map_err(|e| format!("FindAll: {e}"))
                    });
                last = match descendants {
                    Ok(descendants) => {
                        let count = descendants.Length().map_err(|e| e.to_string())?;
                        let mut names = Vec::new();
                        for index in 0..count {
                            let element =
                                descendants.GetElement(index).map_err(|e| e.to_string())?;
                            let name = element
                                .CurrentName()
                                .map_err(|e| e.to_string())?
                                .to_string();
                            if name == expected_name {
                                let invoke: IUIAutomationInvokePattern = element
                                    .GetCurrentPatternAs(UIA_InvokePatternId)
                                    .map_err(|e| e.to_string())?;
                                return invoke.Invoke().map_err(|e| e.to_string());
                            }
                            names.push(name);
                        }
                        format!("found other descendants: {names:?}")
                    }
                    Err(error) => error,
                };
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(format!("UIA did not find {expected_name:?}: {last}"))
        }

        let outcome = Rc::new(RefCell::new(MultiOutcome::default()));
        let (tx1, rx1) = mpsc::channel();
        let (tx2, rx2) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();

        let client_thread = std::thread::spawn(move || {
            let result = (|| -> Result<(), String> {
                let h1 = rx1
                    .recv_timeout(Duration::from_secs(4))
                    .map_err(|e| format!("hwnd1: {e}"))?;
                let h2 = rx2
                    .recv_timeout(Duration::from_secs(4))
                    .map_err(|e| format!("hwnd2: {e}"))?;
                // Invoke the button in window 2 (which closes window 2 only), then
                // verify window 1 remains accessible and invoke its button.
                unsafe {
                    invoke_named(HWND(h2 as _), SECOND_NAME)?;
                    std::thread::sleep(Duration::from_millis(120));
                    invoke_named(HWND(h1 as _), FIRST_NAME)?;
                }
                Ok(())
            })();
            let _ = done_tx.send(result);
        });

        let first = MultiWin {
            label: FIRST_NAME,
            close_on_invoke: false,
            invoked: false,
            close_sent: false,
            outcome: outcome.clone(),
            hwnd_tx: Some(tx1),
            done_rx: Some(done_rx),
        };
        let second = MultiWin {
            label: SECOND_NAME,
            close_on_invoke: true,
            invoked: false,
            close_sent: false,
            outcome: outcome.clone(),
            hwnd_tx: Some(tx2),
            done_rx: None,
        };

        win32::run_windows(vec![
            (
                WindowConfig::new("Win32 UIA Window 1", 300.0, 180.0),
                Box::new(first),
            ),
            (
                WindowConfig::new("Win32 UIA Window 2", 300.0, 180.0),
                Box::new(second),
            ),
        ])
        .expect("run two Win32 accessible windows");
        client_thread.join().expect("UIA client thread");

        let outcome = outcome.borrow();
        assert_eq!(outcome.client, Some(Ok(())));
        assert!(outcome.second_invoked, "second window received click");
        assert!(
            outcome.second_deactivated,
            "second window deactivated on close"
        );
        assert!(
            outcome.first_invoked,
            "first window remained active and received click"
        );
        assert!(
            outcome.first_deactivated,
            "first window deactivated on shutdown"
        );
    }
}
