//! How a control gets from one look to the next.
//!
//! A button does not jump from resting to pressed: it takes 60 ms to go
//! down and 120 ms to come back. These types hold that motion. Each is
//! caller-owned state — one per control that animates, kept wherever the
//! application keeps that control's other state — driven by the host's
//! clock, as everything in [`anim`](crate::anim) is.
//!
//! Each `update` reports whether it is still moving. A screen asks for
//! another frame only while something is, so nothing is drawn at rest.
//! With reduced motion, or with no clock, every change lands at once.

use std::time::Duration;

use crate::anim::{Ease, Trigger, Tween};
use crate::geom::RectF;
use crate::material::Ripple;
use crate::theme::Interaction;

/// How long each kind of change takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    /// The pointer arriving over, or leaving, a control.
    pub hover: Duration,
    /// A control going down.
    pub press: Duration,
    /// A control coming back up.
    pub release: Duration,
    /// Focus arriving or leaving.
    pub focus: Duration,
    /// The selection moving from one item to another.
    pub select: Duration,
    /// A popup appearing or going.
    pub popup: Duration,
    /// A ripple spreading across a control.
    pub ripple: Duration,
}

impl Timing {
    /// Quick enough to feel immediate, slow enough to be seen.
    pub const DEFAULT: Timing = Timing {
        hover: Duration::from_millis(100),
        press: Duration::from_millis(60),
        release: Duration::from_millis(120),
        focus: Duration::from_millis(100),
        select: Duration::from_millis(160),
        popup: Duration::from_millis(150),
        ripple: Duration::from_millis(350),
    };

    /// Every change at once: for reduced motion.
    pub const INSTANT: Timing = Timing {
        hover: Duration::ZERO,
        press: Duration::ZERO,
        release: Duration::ZERO,
        focus: Duration::ZERO,
        select: Duration::ZERO,
        popup: Duration::ZERO,
        ripple: Duration::ZERO,
    };

    /// [`Timing::DEFAULT`], or [`Timing::INSTANT`] when motion is to be
    /// reduced.
    pub const fn for_motion(reduce_motion: bool) -> Timing {
        if reduce_motion {
            Timing::INSTANT
        } else {
            Timing::DEFAULT
        }
    }
}

/// What a control is being used for this frame, as plain facts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ControlState {
    /// The pointer is over it.
    pub hovered: bool,
    /// It is held down.
    pub pressed: bool,
    /// It has keyboard focus.
    pub focused: bool,
    /// It is the chosen one of a set.
    pub selected: bool,
    /// It cannot be used.
    pub disabled: bool,
}

/// One control's way between its looks: give it the facts each frame, and
/// it gives back an [`Interaction`] that moves smoothly between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interact {
    hover: Tween<f32>,
    press: Tween<f32>,
    focus: Tween<f32>,
    selected: Tween<f32>,
    disabled: Tween<f32>,
}

impl Default for Interact {
    fn default() -> Self {
        Interact::new()
    }
}

impl Interact {
    /// At rest.
    pub fn new() -> Interact {
        let rest = Tween::new(0.0);
        Interact {
            hover: rest,
            press: rest,
            focus: rest,
            selected: rest,
            disabled: rest,
        }
    }

    /// Head for `state`, and report where the control is at `now` and
    /// whether it is still on its way.
    pub fn update(
        &mut self,
        now: Option<Duration>,
        state: ControlState,
        timing: &Timing,
    ) -> (Interaction, bool) {
        // A disabled control does not answer the pointer.
        let live = !state.disabled;
        let press = if state.pressed {
            timing.press
        } else {
            timing.release
        };
        let mut moving = false;
        let mut step = |tween: &mut Tween<f32>, on: bool, over: Duration| {
            let target = if on { 1.0 } else { 0.0 };
            if tween.target() != target {
                tween.start(now, target, over, Ease::CubicOut);
            }
            let shown = tween.update(now);
            moving |= shown.animating;
            shown.value
        };
        let interaction = Interaction {
            hover: step(&mut self.hover, state.hovered && live, timing.hover),
            press: step(&mut self.press, state.pressed && live, press),
            focus: step(&mut self.focus, state.focused && live, timing.focus),
            selected: step(&mut self.selected, state.selected, timing.select),
            disabled: step(&mut self.disabled, state.disabled, timing.focus),
        };
        (interaction, moving)
    }
}

/// A surface that slides from one place to the next: the selection of a
/// segmented control, the indicator under a row of tabs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slide {
    rect: Tween<RectF>,
    placed: bool,
}

impl Default for Slide {
    fn default() -> Self {
        Slide::new()
    }
}

impl Slide {
    /// Nowhere yet: the first place it is sent, it appears at.
    pub fn new() -> Slide {
        Slide {
            rect: Tween::new(RectF::default()),
            placed: false,
        }
    }

    /// Head for `rect`, and report where the surface is at `now` and
    /// whether it is still moving.
    pub fn update(&mut self, now: Option<Duration>, rect: RectF, timing: &Timing) -> (RectF, bool) {
        if !self.placed {
            self.rect.jump(rect);
            self.placed = true;
        } else if self.rect.target() != rect {
            self.rect.start(now, rect, timing.select, Ease::CubicInOut);
        }
        let shown = self.rect.update(now);
        (shown.value, shown.animating)
    }
}

/// A popup arriving or leaving: it fades, and grows from slightly small.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Popup {
    shown: Tween<f32>,
}

/// Where a [`Popup`] is in its arrival.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopupFrame {
    /// How opaque it is, 0 to 1.
    pub opacity: f32,
    /// How large it is, as a share of its full size: 0.96 arriving, 1 there.
    pub scale: f32,
    /// Whether any of it is to be drawn.
    pub visible: bool,
    /// Whether it is still arriving or leaving.
    pub animating: bool,
}

impl Default for Popup {
    fn default() -> Self {
        Popup::new()
    }
}

impl Popup {
    /// Closed.
    pub fn new() -> Popup {
        Popup {
            shown: Tween::new(0.0),
        }
    }

    /// Head for open or closed, and report where the popup is at `now`.
    pub fn update(&mut self, now: Option<Duration>, open: bool, timing: &Timing) -> PopupFrame {
        let target = if open { 1.0 } else { 0.0 };
        if self.shown.target() != target {
            self.shown.start(now, target, timing.popup, Ease::CubicOut);
        }
        let shown = self.shown.update(now);
        PopupFrame {
            opacity: shown.value,
            scale: 0.96 + 0.04 * shown.value,
            visible: shown.value > 0.0,
            animating: shown.animating,
        }
    }
}

impl PopupFrame {
    /// `rect` at this frame's scale, about its centre.
    pub fn place(&self, rect: RectF) -> RectF {
        let (w, h) = (rect.w * self.scale, rect.h * self.scale);
        RectF::new(
            rect.x + (rect.w - w) / 2.0,
            rect.y + (rect.h - h) / 2.0,
            w,
            h,
        )
    }
}

/// A ripple from where a control was pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rippling {
    fired: Trigger,
    centre: [f32; 2],
}

impl Rippling {
    /// Not rippling.
    pub fn new() -> Rippling {
        Rippling::default()
    }

    /// Start a ripple at `centre`, in device pixels from the control's
    /// top-left corner.
    pub fn press(&mut self, now: Option<Duration>, centre: [f32; 2]) {
        self.centre = centre;
        self.fired.fire(now);
    }

    /// The ripple at `now` in `color`, if one is spreading: it grows to
    /// cover the control and fades as it goes.
    pub fn update(
        &mut self,
        now: Option<Duration>,
        color: crate::geom::Argb,
        timing: &Timing,
    ) -> Option<Ripple> {
        let elapsed = self.fired.elapsed(now)?;
        if timing.ripple.is_zero() || elapsed >= timing.ripple {
            self.fired.clear();
            return None;
        }
        let progress = Ease::CubicOut.apply(elapsed.as_secs_f32() / timing.ripple.as_secs_f32());
        let alpha = f32::from(color.alpha()) * (1.0 - progress);
        Some(Ripple {
            color: color.with_alpha(alpha.round() as u8),
            centre: self.centre,
            progress,
        })
    }
}

/// How far through a repeating cycle of `period` the clock is, 0 to 1: the
/// phase of a shimmer or of moving stripes. With no clock, or no period, it
/// is 0, and the effect stands still.
pub fn phase(now: Option<Duration>, period: Duration) -> f32 {
    let (Some(now), false) = (now, period.is_zero()) else {
        return 0.0;
    };
    let turns = now.as_secs_f64() / period.as_secs_f64();
    (turns - turns.floor()) as f32
}

/// How far through one pass of `length` a [`Trigger`] is, 0 to 1, or
/// `None` once it is over or if it was never fired: the phase of a
/// [pulse](crate::material::SurfaceMaterial::pulse).
pub fn once(trigger: &Trigger, now: Option<Duration>, length: Duration) -> Option<f32> {
    let elapsed = trigger.elapsed(now)?;
    if length.is_zero() || elapsed >= length {
        return None;
    }
    Some(elapsed.as_secs_f32() / length.as_secs_f32())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Argb;

    fn at(ms: u64) -> Option<Duration> {
        Some(Duration::from_millis(ms))
    }

    const HELD: ControlState = ControlState {
        hovered: true,
        pressed: true,
        focused: false,
        selected: false,
        disabled: false,
    };

    #[test]
    fn a_press_goes_down_quickly_and_comes_back_more_slowly() {
        let timing = Timing::DEFAULT;
        let mut control = Interact::new();
        let (rest, moving) = control.update(at(0), ControlState::default(), &timing);
        assert_eq!((rest, moving), (Interaction::REST, false));
        let (start, moving) = control.update(at(1000), HELD, &timing);
        assert!(start.press == 0.0 && moving);
        let (mid, _) = control.update(at(1030), HELD, &timing);
        assert!(mid.press > 0.5 && mid.press < 1.0, "{}", mid.press);
        let (down, moving) = control.update(at(1100), HELD, &timing);
        assert!(down.press == 1.0 && down.hover == 1.0 && !moving);
        // Released: 60 ms later it is still on its way back up.
        control.update(at(2000), ControlState::default(), &timing);
        let (up, moving) = control.update(at(2060), ControlState::default(), &timing);
        assert!(up.press > 0.0 && up.press < 0.5 && moving, "{}", up.press);
        let (rest, moving) = control.update(at(2200), ControlState::default(), &timing);
        assert_eq!((rest, moving), (Interaction::REST, false));
    }

    #[test]
    fn reduced_motion_and_no_clock_both_land_at_once() {
        let mut control = Interact::new();
        control.update(at(0), ControlState::default(), &Timing::INSTANT);
        let (now, moving) = control.update(at(10), HELD, &Timing::for_motion(true));
        assert!(now.press == 1.0 && now.hover == 1.0 && !moving);
        let mut clockless = Interact::new();
        let (now, moving) = clockless.update(None, HELD, &Timing::DEFAULT);
        assert!(now.press == 1.0 && !moving);
    }

    #[test]
    fn a_disabled_control_ignores_the_pointer() {
        let mut control = Interact::new();
        let state = ControlState {
            disabled: true,
            ..HELD
        };
        let (now, _) = control.update(None, state, &Timing::DEFAULT);
        assert_eq!((now.hover, now.press, now.disabled), (0.0, 0.0, 1.0));
    }

    #[test]
    fn a_slide_appears_in_place_then_travels() {
        let timing = Timing::DEFAULT;
        let (a, b) = (
            RectF::new(0.0, 0.0, 50.0, 20.0),
            RectF::new(100.0, 0.0, 80.0, 20.0),
        );
        let mut slide = Slide::new();
        assert_eq!(slide.update(at(0), a, &timing), (a, false));
        let (start, moving) = slide.update(at(500), b, &timing);
        assert!(start == a && moving);
        let (mid, _) = slide.update(at(580), b, &timing);
        assert!(mid.x > 30.0 && mid.x < 70.0 && mid.w > 50.0, "{mid:?}");
        assert_eq!(slide.update(at(700), b, &timing), (b, false));
    }

    #[test]
    fn a_popup_fades_and_grows_in_and_is_gone_when_closed() {
        let timing = Timing::DEFAULT;
        let mut popup = Popup::new();
        assert!(!popup.update(at(0), false, &timing).visible);
        popup.update(at(100), true, &timing);
        let mid = popup.update(at(150), true, &timing);
        assert!(mid.visible && mid.animating && mid.opacity > 0.3 && mid.opacity < 1.0);
        assert!(mid.scale > 0.96 && mid.scale < 1.0);
        let open = popup.update(at(300), true, &timing);
        assert_eq!(
            (open.opacity, open.scale, open.animating),
            (1.0, 1.0, false)
        );
        let rect = RectF::new(100.0, 100.0, 200.0, 100.0);
        assert_eq!(open.place(rect), rect);
        assert_eq!(mid.place(rect).centre(), rect.centre());
    }

    #[test]
    fn a_ripple_spreads_fades_and_ends() {
        let timing = Timing::DEFAULT;
        let white = Argb::WHITE.with_alpha(80);
        let mut ripple = Rippling::new();
        assert!(ripple.update(at(0), white, &timing).is_none());
        ripple.press(at(100), [12.0, 8.0]);
        let early = ripple.update(at(150), white, &timing).unwrap();
        let late = ripple.update(at(400), white, &timing).unwrap();
        assert_eq!(early.centre, [12.0, 8.0]);
        assert!(late.progress > early.progress && late.color.alpha() < early.color.alpha());
        assert!(ripple.update(at(460), white, &timing).is_none());
        // With reduced motion there is no ripple at all.
        ripple.press(at(500), [0.0, 0.0]);
        assert!(ripple.update(at(510), white, &Timing::INSTANT).is_none());
    }

    #[test]
    fn phase_wraps_and_stands_still_without_a_clock() {
        let second = Duration::from_secs(1);
        assert_eq!(phase(at(250), second), 0.25);
        assert_eq!(phase(at(2250), second), 0.25);
        assert_eq!(phase(None, second), 0.0);
        assert_eq!(phase(at(250), Duration::ZERO), 0.0);
        let mut trigger = Trigger::default();
        assert_eq!(once(&trigger, at(0), second), None);
        trigger.fire(at(1000));
        assert_eq!(once(&trigger, at(1500), second), Some(0.5));
        assert_eq!(once(&trigger, at(2000), second), None);
    }
}
