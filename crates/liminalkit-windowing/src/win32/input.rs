use std::cell::Cell;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::time::Instant;

use liminalkit_shell::scroll::{host_time, GesturePhase, WheelSample};
use liminalkit_shell::Modifiers;
use windows_sys::Win32::Foundation::{HWND, POINT, RECT, WPARAM};
use windows_sys::Win32::UI::Input::Ime::*;
use windows_sys::Win32::UI::Shell::{DragFinish, DragQueryFileW, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::WHEEL_DELTA;

use crate::{ImeCursorArea, ImeEvent};

pub(super) fn wheel(
    wparam: WPARAM,
    horizontal: bool,
    modifiers: Modifiers,
    after_busy: bool,
) -> WheelSample {
    let notches = f32::from((wparam >> 16) as i16) / WHEEL_DELTA as f32;
    let (x, y) = if horizontal {
        (-notches, 0.0)
    } else {
        (0.0, notches)
    };
    let mut sample =
        WheelSample::from_lines(x, y, true, GesturePhase::Moved, host_time(Instant::now()))
            .with_modifiers(modifiers);
    sample.after_busy = after_busy;
    sample
}

/// Owns an HDROP delivered to the window by WM_DROPFILES.
pub(super) struct DropFiles(pub HDROP);

impl Drop for DropFiles {
    fn drop(&mut self) {
        // SAFETY: the receiving window owns this HDROP.
        unsafe { DragFinish(self.0) };
    }
}

impl DropFiles {
    pub(super) unsafe fn paths(&self) -> Vec<PathBuf> {
        let count = DragQueryFileW(self.0, u32::MAX, null_mut(), 0);
        let mut paths = Vec::new();
        for index in 0..count {
            let len = DragQueryFileW(self.0, index, null_mut(), 0);
            if len != 0 {
                let mut wide = vec![0; len as usize + 1];
                let written = DragQueryFileW(self.0, index, wide.as_mut_ptr(), len + 1);
                if written == len {
                    paths.push(PathBuf::from(OsString::from_wide(
                        &wide[..written as usize],
                    )));
                }
            }
        }
        paths
    }
}

#[derive(Default)]
pub(super) struct Ime {
    allowed: Cell<Option<bool>>,
    composition: Cell<Composition>,
    caret: Cell<Option<ImeCursorArea>>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Composition {
    #[default]
    Idle,
    Started,
    Preedit,
}

impl Ime {
    pub(super) fn allowed(&self) -> bool {
        self.allowed.get() == Some(true)
    }

    pub(super) fn reset(&self) {
        self.composition.set(Composition::Idle);
        self.caret.set(None);
    }

    pub(super) unsafe fn sync(
        &self,
        hwnd: HWND,
        allowed: bool,
        area: Option<ImeCursorArea>,
    ) -> bool {
        let mut cancelled = false;
        if self.allowed.replace(Some(allowed)) != Some(allowed) {
            if !allowed {
                cancelled = self.composition.get() != Composition::Idle;
            }
            self.reset();
            ImmAssociateContextEx(hwnd, null_mut(), if allowed { IACE_DEFAULT } else { 0 });
        }
        if allowed && area != self.caret.get() {
            if let Some(area) = area {
                if let Some(context) = Context::get(hwnd) {
                    if context.place_candidate(area) {
                        self.caret.set(Some(area));
                    }
                }
            }
        }
        cancelled
    }

    pub(super) fn start(&self) -> Option<ImeEvent> {
        if !self.allowed() {
            return None;
        }
        self.composition.set(Composition::Started);
        Some(ImeEvent::Enabled)
    }

    pub(super) unsafe fn change(&self, hwnd: HWND, flags: u32, mut emit: impl FnMut(ImeEvent)) {
        if self.composition.get() == Composition::Idle {
            return;
        }
        if flags == 0 {
            emit(ImeEvent::Preedit(String::new(), None));
            self.composition.set(Composition::Started);
            return;
        }
        let Some(context) = Context::get(hwnd) else {
            return;
        };
        if flags & GCS_RESULTSTR != 0 {
            if let Some(text) = context.text(GCS_RESULTSTR).filter(|text| !text.is_empty()) {
                self.composition.set(Composition::Started);
                emit(ImeEvent::Commit(text));
            }
        }
        if flags & (GCS_COMPSTR | GCS_CURSORPOS) != 0 {
            if let Some(text) = context.text(GCS_COMPSTR) {
                let cursor = ImmGetCompositionStringW(context.handle, GCS_CURSORPOS, null_mut(), 0);
                let range = usize::try_from(cursor).ok().map(|index| {
                    let offset = utf16_offset(&text, index);
                    (offset, offset)
                });
                self.composition.set(Composition::Preedit);
                emit(ImeEvent::Preedit(text, range));
            }
        }
    }

    pub(super) unsafe fn end(&self, hwnd: HWND, mut emit: impl FnMut(ImeEvent)) {
        let old = self.composition.replace(Composition::Idle);
        if old == Composition::Idle {
            return;
        }
        if old == Composition::Preedit {
            // Some Korean IMEs report the final composition message after
            // WM_IME_ENDCOMPOSITION. Read its result here before detaching.
            if let Some(text) = Context::get(hwnd)
                .and_then(|context| context.text(GCS_RESULTSTR))
                .filter(|text| !text.is_empty())
            {
                emit(ImeEvent::Commit(text));
            }
        }
        emit(ImeEvent::Disabled);
    }
}

struct Context {
    hwnd: HWND,
    handle: HIMC,
}

impl Context {
    unsafe fn get(hwnd: HWND) -> Option<Self> {
        let handle = ImmGetContext(hwnd);
        (!handle.is_null()).then(|| Self { hwnd, handle })
    }

    unsafe fn text(&self, kind: u32) -> Option<String> {
        let bytes = ImmGetCompositionStringW(self.handle, kind, null_mut(), 0);
        if bytes < 0 || bytes % 2 != 0 {
            return None;
        }
        if bytes == 0 {
            return Some(String::new());
        }
        let mut units = vec![0u16; bytes as usize / 2];
        let written =
            ImmGetCompositionStringW(self.handle, kind, units.as_mut_ptr().cast(), bytes as u32);
        if written < 0 || written > bytes || written % 2 != 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&units[..written as usize / 2]))
    }

    unsafe fn place_candidate(&self, area: ImeCursorArea) -> bool {
        let (x, y) = (area.x.round() as i32, area.y.round() as i32);
        let bounds = RECT {
            left: x,
            top: y,
            right: x.saturating_add(area.width.ceil().max(1.0) as i32),
            bottom: y.saturating_add(area.height.ceil().max(1.0) as i32),
        };
        let candidate = CANDIDATEFORM {
            dwIndex: 0,
            dwStyle: CFS_EXCLUDE,
            ptCurrentPos: POINT { x, y },
            rcArea: bounds,
        };
        let composition = COMPOSITIONFORM {
            dwStyle: CFS_POINT,
            ptCurrentPos: POINT {
                x,
                y: bounds.bottom,
            },
            rcArea: bounds,
        };
        let composition_set = ImmSetCompositionWindow(self.handle, &composition) != 0;
        let candidate_set = ImmSetCandidateWindow(self.handle, &candidate) != 0;
        composition_set || candidate_set
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        // SAFETY: release the context on the thread and HWND that got it.
        unsafe { ImmReleaseContext(self.hwnd, self.handle) };
    }
}

fn utf16_offset(text: &str, mut units: usize) -> usize {
    for (byte, ch) in text.char_indices() {
        if units < ch.len_utf16() {
            return byte;
        }
        units -= ch.len_utf16();
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_keeps_fractional_notches_and_compatibility_signs() {
        let wparam = usize::from(-30i16 as u16) << 16;
        assert_eq!(
            wheel(wparam, false, Modifiers::default(), false).notches(),
            Some((0.0, -0.25))
        );
        assert_eq!(
            wheel(wparam, true, Modifiers::default(), true).notches(),
            Some((0.25, 0.0))
        );
        assert!(wheel(wparam, true, Modifiers::default(), true).after_busy);
    }

    #[test]
    fn caret_offsets_are_utf8_boundaries() {
        let text = "가🦀b";
        assert_eq!(
            (0..=5)
                .map(|units| utf16_offset(text, units))
                .collect::<Vec<_>>(),
            [0, 3, 3, 7, 8, 8]
        );
    }
}
