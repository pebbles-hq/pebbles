//! A tiny animation driver — the ticker behind smooth transitions.
//!
//! A **track** interpolates one `Signal<f64>` from a start value to a target over a
//! duration, with an ease-out curve. The shell calls [`tick`] once per frame with a
//! monotonic timestamp; each active track advances and writes its signal (which
//! re-renders whatever reads it). While [`active`] is true the shell keeps
//! requesting frames, so animations run without the app polling.
//!
//! The ergonomic entry point is [`animated`]: call it in a component with a target
//! value and it returns the current interpolated value, starting a new transition
//! only when the target actually changes. Perfect for "animate the switch thumb
//! whenever the boolean flips":
//!
//! ```no_run
//! use pebbles_core::animated;
//! let on = true;
//! let pos = animated(if on { 1.0 } else { 0.0 }, 0.16); // 0.0..=1.0, smooth
//! ```

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::reactive::{Signal, create_signal};

#[derive(Clone, Copy)]
struct Track {
    value: Signal<f64>,
    to: f64,
    mode: TrackMode,
}

/// How a [`Track`] advances toward `to` (H1).
#[derive(Clone, Copy)]
enum TrackMode {
    /// Duration + easing interpolation from `from` (the classic tween).
    Tween {
        from: f64,
        /// Filled on the first tick that sees this track (so timing starts at paint).
        start: Option<f64>,
        duration: f64,
        curve: Curve,
    },
    /// A damped harmonic oscillator integrated per frame — velocity-preserving on
    /// retarget. `last` is the previous tick time (per-track dt).
    Spring { stiffness: f64, damping: f64, velocity: f64, last: Option<f64> },
}

/// A physical spring for [`animated_spring`]. Defaults are a snappy UI spring.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub stiffness: f64,
    pub damping: f64,
}

impl Default for Spring {
    fn default() -> Self {
        Spring { stiffness: 240.0, damping: 22.0 }
    }
}

/// The result of [`transition`]: `t` is the 0→1 presence progress; `on_screen` stays
/// true through the exit tween so overlays keep rendering until `t` reaches 0.
#[derive(Clone, Copy, Debug)]
pub struct Transition {
    pub t: f64,
    pub on_screen: bool,
}

/// A continuous, repeating driver (spinners, indeterminate progress). Its signal
/// cycles `0.0..1.0` every `period` seconds until the owning component unmounts.
struct Loop {
    value: Signal<f64>,
    period: f64,
}

/// A one-shot delay: fires `action` once, `delay` seconds after it is registered.
struct Timeout {
    /// Absolute fire time; filled on the first tick that sees it (so timing starts at
    /// paint, like a track's `start`).
    at: Option<f64>,
    delay: f64,
    action: Rc<dyn Fn()>,
    /// Liveness handle — for the [`create_timeout`] hook, a component-owned signal; when
    /// its component unmounts the signal dies and the timeout is dropped. `None` for a
    /// keyed [`set_timeout`] whose lifecycle the caller owns (fire or `clear_timeout`).
    guard: Option<Signal<()>>,
}

thread_local! {
    static TRACKS: RefCell<Vec<Track>> = const { RefCell::new(Vec::new()) };
    static LOOPS: RefCell<std::collections::HashMap<u64, Loop>> =
        RefCell::new(std::collections::HashMap::new());
    static TIMEOUTS: RefCell<std::collections::HashMap<u64, Timeout>> =
        RefCell::new(std::collections::HashMap::new());
    /// The most recent [`tick`] timestamp — the monotonic "now" (seconds) in the
    /// animation clock's base. `set_timeout` bookkeeping (e.g. toast hover-pause
    /// remaining time) reads it via [`now`].
    static NOW: Cell<f64> = const { Cell::new(0.0) };
    /// Whether the user has asked the OS to minimize non-essential motion
    /// (`prefers-reduced-motion`). The shell sets it from the platform at startup (and on
    /// change); widgets read it via [`prefers_reduced_motion`] to default animations off.
    static REDUCED_MOTION: Cell<bool> = const { Cell::new(false) };
}

/// The current animation-clock time (seconds) — the last value passed to [`tick`].
/// Zero until the first frame. Use for elapsed/remaining math around [`set_timeout`].
pub fn now() -> f64 {
    NOW.with(Cell::get)
}

/// Whether the user prefers reduced motion (`prefers-reduced-motion: reduce`). The shell
/// populates this from the platform; default `false` until it does. The animation primitives
/// ([`animate_to`], [`animate_to_with`], [`animate_spring`] — and the `animated*` hooks built
/// on them) honor it by **snapping to the final value** instead of tweening, so every implicit
/// animation goes still automatically. Widgets can also read it to drop non-essential motion.
pub fn prefers_reduced_motion() -> bool {
    REDUCED_MOTION.with(Cell::get)
}

/// Set the reduced-motion preference (called by the shell from the platform query). Apps
/// rarely call this directly; prefer letting the shell wire it from the OS setting.
pub fn set_prefers_reduced_motion(reduced: bool) {
    REDUCED_MOTION.with(|c| c.set(reduced));
}

/// Ease-out cubic — fast start, gentle settle. The default UI curve.
fn ease_out_cubic(t: f64) -> f64 {
    let f = 1.0 - t;
    1.0 - f * f * f
}

/// An easing curve mapping linear progress `0..=1` onto eased progress.
/// Flutter's `Curves` vocabulary, the subset every UI actually needs.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Curve {
    /// Slow at both ends, fast in the middle (the default when unspecified).
    #[default]
    EaseInOut,
    /// Constant speed.
    Linear,
    /// Slow start, accelerating.
    EaseIn,
    /// Fast start, decelerating.
    EaseOut,
    /// Ease-out with a cubic shape (the house default for tweens).
    EaseOutCubic,
    /// CSS `cubic-bezier(x1, y1, x2, y2)`; x values are clamped to `0..=1`.
    CubicBezier(f64, f64, f64, f64),
    /// CSS `steps(n, pos)`: `n` equal jumps (`n` >= 1).
    Steps(u32, StepPos),
}

/// Where the jump happens in a [`Curve::Steps`] interval (CSS `jump-*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepPos {
    /// Jump at the start of each interval (`jump-start`).
    Start,
    /// Jump at the end of each interval (`jump-end`, the CSS default).
    End,
}

/// Solve the CSS cubic-bezier easing at progress `x` (Newton, bisection fallback).
fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    let (x1, x2) = (x1.clamp(0.0, 1.0), x2.clamp(0.0, 1.0));
    let at = |a: f64, b: f64, t: f64| {
        3.0 * a * (1.0 - t) * (1.0 - t) * t + 3.0 * b * (1.0 - t) * t * t + t * t * t
    };
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    let mut t = x;
    for _ in 0..40 {
        let cx = at(x1, x2, t);
        if (cx - x).abs() < 1e-7 {
            break;
        }
        if cx < x {
            lo = t
        } else {
            hi = t
        }
        t = (lo + hi) / 2.0;
    }
    at(y1, y2, t)
}

impl Curve {
    /// Map linear progress `t` (already clamped to `0..=1`) through the curve.
    pub fn apply(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Curve::Linear => t,
            Curve::EaseIn => t * t * t,
            Curve::EaseOut => ease_out_cubic(t),
            Curve::EaseInOut => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
            Curve::EaseOutCubic => ease_out_cubic(t),
            Curve::CubicBezier(x1, y1, x2, y2) => cubic_bezier(x1, y1, x2, y2, t),
            Curve::Steps(n, pos) => {
                let n = n.max(1) as f64;
                match pos {
                    StepPos::End => (t * n).floor() / n,
                    StepPos::Start => ((t * n).ceil() / n).min(1.0),
                }
            }
        }
    }
}

/// Animate `value` from its current reading to `to` over `duration` seconds. A new
/// call to the same signal replaces any in-flight animation (smooth reversal). A
/// zero-distance change snaps immediately.
pub fn animate_to(value: Signal<f64>, to: f64, duration: f64) {
    animate_to_with(value, to, duration, Curve::EaseOutCubic);
}

/// Like [`animate_to`], with an explicit easing [`Curve`].
pub fn animate_to_with(value: Signal<f64>, to: f64, duration: f64, curve: Curve) {
    let from = value.peek();
    TRACKS.with(|t| {
        let mut t = t.borrow_mut();
        t.retain(|tr| tr.value != value);
        // Honor the reduced-motion preference: snap to the final value instead of tweening
        // (the accessibility contract — the animation primitives all funnel through here).
        if duration <= 0.0 || (from - to).abs() <= 1e-4 || prefers_reduced_motion() {
            value.set(to);
        } else {
            t.push(Track { value, to, mode: TrackMode::Tween { from, start: None, duration, curve } });
        }
    });
}

/// Animate `value` toward `to` with a [`Spring`], preserving the current velocity if a
/// spring on the same signal is already in flight (a smooth mid-flight retarget). A
/// non-hook primitive (mirrors [`animate_to`]); the ergonomic form is [`animated_spring`].
pub fn animate_spring(value: Signal<f64>, to: f64, spring: Spring) {
    TRACKS.with(|t| {
        let mut t = t.borrow_mut();
        // Inherit velocity from an in-flight spring on this signal; drop it either way.
        let mut velocity = 0.0;
        t.retain(|tr| {
            if tr.value == value {
                if let TrackMode::Spring { velocity: v, .. } = tr.mode {
                    velocity = v;
                }
                false
            } else {
                true
            }
        });
        let x = value.peek();
        // Reduced-motion: snap to the target rather than springing (see `animate_to_with`).
        if prefers_reduced_motion() || ((x - to).abs() <= 1e-4 && velocity.abs() <= 1e-4) {
            value.set(to);
            return;
        }
        t.push(Track {
            value,
            to,
            mode: TrackMode::Spring {
                stiffness: spring.stiffness,
                damping: spring.damping,
                velocity,
                last: None,
            },
        });
    });
}

/// Whether any animation (tween, spring or loop) is currently running (the shell polls
/// this to decide whether to schedule another frame).
///
/// Pending timeouts do **not** count: a timer is not an animation, and counting it made an
/// idle app redraw every frame for the timer's whole delay. The shell instead sleeps until
/// [`next_deadline`] and draws one frame when the timer is due (Flutter's `Timer` likewise
/// doesn't schedule frames).
pub fn active() -> bool {
    TRACKS.with(|t| !t.borrow().is_empty()) || LOOPS.with(|l| !l.borrow().is_empty())
}

/// Whether any timeout is pending (fired or not yet anchored).
pub fn has_pending_timeouts() -> bool {
    TIMEOUTS.with(|t| !t.borrow().is_empty())
}

/// Number of live loops.
pub fn census_loops() -> usize {
    LOOPS.with(|l| l.borrow().len())
}

/// Number of pending timeouts.
pub fn census_timeouts() -> usize {
    TIMEOUTS.with(|t| t.borrow().len())
}

/// A component hook: run `f` **once**, `secs` seconds from now. The delay is anchored
/// at the next frame (paint), ticked by the driver, and fires exactly once — then it
/// is removed. If the owning component unmounts first, it never fires. The basis for
/// tooltip show-delays and toast auto-dismiss. Call it at the top level of a component.
pub fn create_timeout(secs: f64, f: impl Fn() + 'static) {
    let guard = create_signal(()); // hook-owned: stable id + liveness across renders
    let id = guard.raw_id();
    TIMEOUTS.with(|t| {
        // `or_insert_with` so a re-render doesn't restart the countdown (the pending
        // timeout persists by hook position, like `create_loop`'s loop).
        t.borrow_mut().entry(id).or_insert_with(|| Timeout {
            at: None,
            delay: secs.max(0.0),
            action: Rc::new(f),
            guard: Some(guard),
        });
    });
    crate::reactive::create_cleanup(move || {
        TIMEOUTS.with(|t| {
            t.borrow_mut().remove(&id);
        });
    });
}

/// A non-hook one-shot timer keyed by a caller-supplied `id`: fires `f` once after
/// `secs`, then removes itself. Unlike [`create_timeout`] it is NOT tied to a component
/// — the caller owns its lifecycle and cancels early with [`clear_timeout`]. Registering
/// the same `id` again replaces the pending timer. For app services (toast auto-dismiss)
/// that schedule from an event handler rather than a component body.
pub fn set_timeout(id: u64, secs: f64, f: impl Fn() + 'static) {
    TIMEOUTS.with(|t| {
        t.borrow_mut()
            .insert(id, Timeout { at: None, delay: secs.max(0.0), action: Rc::new(f), guard: None });
    });
}

/// Cancel a pending [`set_timeout`] by its `id` (a no-op if it already fired/absent).
pub fn clear_timeout(id: u64) {
    TIMEOUTS.with(|t| {
        t.borrow_mut().remove(&id);
    });
}

/// The earliest absolute fire time (in the [`tick`] time base) among pending
/// timeouts, if any. The shell uses this to wake a waiting event loop exactly
/// when the next timer is due — otherwise hover timers (tooltips, hover cards)
/// would sleep until the next unrelated event.
///
/// Not-yet-anchored timeouts are anchored at `now` here, so the deadline doesn't recede on
/// every call while no frame runs (timers no longer keep frames coming; see [`active`]).
pub fn next_deadline(now: f64) -> Option<f64> {
    TIMEOUTS.with(|t| {
        t.borrow_mut()
            .values_mut()
            .filter(|to| to.guard.is_none_or(|g| g.alive()))
            .map(|to| *to.at.get_or_insert(now + to.delay))
            .min_by(f64::total_cmp)
    })
}

/// A component hook: returns a value that cycles `0.0..1.0` every `period` seconds,
/// forever (until this component unmounts). The basis for spinners / indeterminate
/// indicators. Reading it re-renders the component every frame.
pub fn create_loop(period: f64) -> Signal<f64> {
    let value = create_signal(0.0_f64);
    let id = value.raw_id();
    LOOPS.with(|l| {
        l.borrow_mut().insert(id, Loop { value, period: period.max(0.05) });
    });
    crate::reactive::create_cleanup(move || {
        LOOPS.with(|l| {
            l.borrow_mut().remove(&id);
        });
    });
    value
}

/// Like [`create_loop`], but the loop ticks ONLY while `active` is true. The signal
/// (and its hook position) is stable across renders; the ticking entry is inserted or
/// removed to match `active` on each render. An inactive loop costs nothing — in
/// particular it does **not** keep the shell's frame loop running — so use this for
/// effects that should animate only in one state (a caret blinking only while its
/// field is focused).
pub fn create_loop_while(active: bool, period: f64) -> Signal<f64> {
    let value = create_signal(0.0_f64);
    let id = value.raw_id();
    LOOPS.with(|l| {
        let mut l = l.borrow_mut();
        if active {
            l.entry(id).or_insert(Loop { value, period: period.max(0.05) });
        } else {
            l.remove(&id);
        }
    });
    crate::reactive::create_cleanup(move || {
        LOOPS.with(|l| {
            l.borrow_mut().remove(&id);
        });
    });
    value
}

/// A timer-driven on/off blinker (a text caret): see [`create_blink`]. `Copy`, so event
/// handlers and effects can hold it.
#[derive(Clone, Copy)]
pub struct Blink {
    on: Signal<bool>,
    half: f64,
}

impl Blink {
    /// Whether the blinker is in its visible half now. Subscribes the reader, which then
    /// re-renders once per half-period — not every frame.
    pub fn visible(&self) -> bool {
        self.on.get()
    }

    /// Show solid again and restart the countdown (an edit or a caret move: the caret
    /// stays visible while you work, as in Flutter and VS Code).
    pub fn restart(&self) {
        self.on.set_if_changed(true);
        if has_timeout(self.key()) {
            schedule_blink(*self);
        }
    }

    fn key(&self) -> u64 {
        BLINK_KEY_BASE ^ self.on.raw_id()
    }
}

/// Timer keys for blinkers (disjoint from caller `set_timeout` ids in practice).
const BLINK_KEY_BASE: u64 = 0xB11C_0000_0000_0000;

fn schedule_blink(b: Blink) {
    set_timeout(b.key(), b.half, move || {
        if b.on.alive() {
            b.on.set(!b.on.peek());
            schedule_blink(b);
        }
    });
}

/// Whether a [`set_timeout`] with this `id` is pending.
pub fn has_timeout(id: u64) -> bool {
    TIMEOUTS.with(|t| t.borrow().contains_key(&id))
}

/// A component hook: a discrete blinker that toggles every `half_period` seconds while
/// `active` (a focused text field's caret). Driven by a timer, NOT an animation loop: the
/// shell sleeps between toggles and draws one frame per toggle (Flutter's caret uses a
/// `Timer` with a 500 ms half-period the same way), where a [`create_loop_while`] phase
/// pins the frame loop at the display rate for as long as the field is focused.
pub fn create_blink(active: bool, half_period: f64) -> Blink {
    let on = create_signal(true);
    let b = Blink { on, half: half_period.max(0.05) };
    let key = b.key();
    if active {
        if !has_timeout(key) {
            schedule_blink(b);
        }
    } else if has_timeout(key) {
        clear_timeout(key);
        on.set_untracked(true);
    }
    crate::reactive::create_cleanup(move || clear_timeout(key));
    b
}

/// Advance all animations to `now` (monotonic seconds). Returns whether any remain
/// active. Called once per frame by the shell.
pub fn tick(now: f64) -> bool {
    NOW.with(|n| n.set(now));
    let tweening = TRACKS.with(|t| {
        let mut t = t.borrow_mut();
        t.retain_mut(|tr| {
            // Drop tracks whose component unmounted mid-animation.
            if !tr.value.alive() {
                return false;
            }
            let to = tr.to;
            match &mut tr.mode {
                TrackMode::Tween { from, start, duration, curve } => {
                    let s = *start.get_or_insert(now);
                    let elapsed = now - s;
                    if elapsed >= *duration {
                        tr.value.set(to);
                        false
                    } else {
                        let p = (elapsed / *duration).clamp(0.0, 1.0);
                        tr.value.set(*from + (to - *from) * curve.apply(p));
                        true
                    }
                }
                TrackMode::Spring { stiffness, damping, velocity, last } => {
                    match last.replace(now) {
                        // First tick just establishes the clock — move next frame.
                        None => true,
                        Some(prev) => {
                            // Clamp dt so a stalled frame can't explode the integrator.
                            let dt = (now - prev).clamp(0.0, 0.064);
                            let x = tr.value.peek();
                            let disp = x - to;
                            *velocity += (-*stiffness * disp - *damping * *velocity) * dt;
                            let nx = x + *velocity * dt;
                            if disp.abs() < 0.001 && velocity.abs() < 0.01 {
                                tr.value.set(to);
                                false
                            } else {
                                tr.value.set(nx);
                                true
                            }
                        }
                    }
                }
            }
        });
        !t.is_empty()
    });
    let looping = LOOPS.with(|l| {
        let mut l = l.borrow_mut();
        // Drop loops whose component unmounted (else they spin forever, pinning the
        // frame loop). `create_cleanup` normally removes them; this is the backstop.
        l.retain(|_, lp| lp.value.alive());
        for lp in l.values() {
            lp.value.set((now / lp.period).rem_euclid(1.0));
        }
        !l.is_empty()
    });
    // Collect due timeouts and drop them from the map BEFORE firing (an action may
    // register another timeout / write signals — must not alias the borrow).
    let due: Vec<Rc<dyn Fn()>> = TIMEOUTS.with(|t| {
        let mut t = t.borrow_mut();
        let mut due = Vec::new();
        let mut done = Vec::new();
        for (id, to) in t.iter_mut() {
            if to.guard.is_some_and(|g| !g.alive()) {
                done.push(*id);
                continue;
            }
            let at = *to.at.get_or_insert(now + to.delay);
            if now >= at {
                due.push(to.action.clone());
                done.push(*id);
            }
        }
        for id in done {
            t.remove(&id);
        }
        due
    });
    for f in &due {
        f();
    }
    // A timer an action just (re)armed started NOW, not at the next frame — a repeating
    // timer (a caret blink) must not drift by the idle gap until something else draws.
    if !due.is_empty() {
        TIMEOUTS.with(|t| {
            for to in t.borrow_mut().values_mut() {
                to.at.get_or_insert(now + to.delay);
            }
        });
    }
    // Pending timeouts don't keep the driver hot (see `active`).
    tweening || looping
}

/// Reset the driver (used when tearing down between apps/tests).
pub fn reset() {
    TRACKS.with(|t| t.borrow_mut().clear());
    TIMEOUTS.with(|t| t.borrow_mut().clear());
    LOOPS.with(|l| l.borrow_mut().clear());
    NOW.with(|n| n.set(0.0));
}

/// Component hook: returns the current animated value that smoothly follows
/// `target`, starting a transition of `secs` seconds only when `target` changes.
///
/// Call it at the top level of a component (React rules of hooks). It owns two
/// local signals — the animated value and the last target — so successive renders
/// during a transition don't restart it.
pub fn animated(target: f64, secs: f64) -> f64 {
    animated_with(target, secs, Curve::EaseOutCubic)
}

/// Like [`animated`], with an explicit easing [`Curve`]. The basis for implicit
/// animations (`AnimatedContainer`-style) that need a curve other than the
/// default ease-out cubic.
pub fn animated_with(target: f64, secs: f64, curve: Curve) -> f64 {
    let value = create_signal(target);
    let last = create_signal(target);
    if (last.peek() - target).abs() > 1e-9 {
        last.set(target);
        animate_to_with(value, target, secs, curve);
    }
    value.get()
}

/// Component hook: like [`animated`], but the value follows `target` with a physical
/// [`Spring`] instead of a fixed-duration curve — a retarget mid-flight preserves
/// velocity (no snap). Call at the top level of a component.
pub fn animated_spring(target: f64, spring: Spring) -> f64 {
    let value = create_signal(target);
    let last = create_signal(target);
    if (last.peek() - target).abs() > 1e-9 {
        last.set(target);
        animate_spring(value, target, spring);
    }
    value.get()
}

/// Component hook: presence (mount/unmount) motion in one call. Returns a
/// [`Transition`] whose `t` eases 0→1 while `visible` and 1→0 when hidden; `on_screen`
/// stays true through the exit tween so the caller keeps rendering until `t` hits 0
/// (dialogs/sheets/toasts/menus use this for exit frames). Re-showing mid-exit reverses
/// smoothly. Enter is animated too: `t` starts at 0 and eases up one frame after mount.
pub fn transition(visible: bool, secs: f64) -> Transition {
    // Flip one frame after mount so a first-render `visible == true` still animates in.
    let entered = create_signal(false);
    let e = entered;
    create_timeout(0.0, move || {
        if !e.peek() {
            e.set(true);
        }
    });
    let target = if visible && entered.get() { 1.0 } else { 0.0 };
    let t = animated(target, secs);
    let on_screen = visible || t > 0.001;
    Transition { t, on_screen }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reactive::create_signal;

    #[test]
    fn curves_hit_endpoints_and_are_monotonic() {
        for c in [Curve::Linear, Curve::EaseIn, Curve::EaseOut, Curve::EaseInOut, Curve::EaseOutCubic] {
            assert!(c.apply(0.0).abs() < 1e-6, "{c:?} starts at 0");
            assert!((c.apply(1.0) - 1.0).abs() < 1e-6, "{c:?} ends at 1");
            let mut prev = c.apply(0.0);
            for i in 1..=20 {
                let v = c.apply(i as f64 / 20.0);
                assert!(v + 1e-6 >= prev, "{c:?} non-decreasing");
                prev = v;
            }
        }
    }

    #[test]
    fn bezier_and_steps_curves() {
        let ease = Curve::CubicBezier(0.25, 0.1, 0.25, 1.0);
        assert!(ease.apply(0.0).abs() < 1e-6 && (ease.apply(1.0) - 1.0).abs() < 1e-6);
        // CSS `ease` at x=0.5 is ~0.8024.
        assert!((ease.apply(0.5) - 0.8024).abs() < 1e-3);
        assert!((Curve::CubicBezier(0.0, 0.0, 1.0, 1.0).apply(0.3) - 0.3).abs() < 1e-5);
        assert_eq!(Curve::Steps(4, StepPos::End).apply(0.3), 0.25);
        assert_eq!(Curve::Steps(4, StepPos::End).apply(1.0), 1.0);
        assert_eq!(Curve::Steps(4, StepPos::Start).apply(0.3), 0.5);
        assert_eq!(Curve::Steps(4, StepPos::Start).apply(0.0), 0.0);
    }

    #[test]
    fn spring_settles_at_its_target() {
        reset();
        let s = create_signal(0.0);
        animate_spring(s, 1.0, Spring::default());
        let mut now = 0.0;
        for _ in 0..240 {
            now += 1.0 / 60.0;
            tick(now);
        }
        assert!((s.peek() - 1.0).abs() < 0.01, "settles near target, got {}", s.peek());
        assert!(!active(), "the spring finished (track dropped)");
    }

    #[test]
    fn spring_retarget_preserves_forward_motion() {
        reset();
        let s = create_signal(0.0);
        animate_spring(s, 1.0, Spring::default());
        let mut now = 0.0;
        for _ in 0..10 {
            now += 1.0 / 60.0;
            tick(now);
        }
        let mid = s.peek();
        assert!(mid > 0.0 && mid < 1.0, "moving toward target mid-flight, got {mid}");
        // Retarget upward mid-flight → keeps moving up (velocity preserved), no snap-back.
        animate_spring(s, 2.0, Spring::default());
        now += 1.0 / 60.0;
        tick(now);
        assert!(s.peek() >= mid, "retarget keeps forward motion");
    }

    #[test]
    fn pending_timeout_is_not_animation_and_draws_no_frames_until_due() {
        // Regression: a pending 2 s timeout kept `active()` true, so an idle shell
        // redrew every frame. Model the shell loop: draw a frame only while `active()`
        // or when `next_deadline` is due; otherwise sleep until the deadline.
        reset();
        let fired = Rc::new(Cell::new(0));
        let f = fired.clone();
        set_timeout(42, 2.0, move || f.set(f.get() + 1));
        assert!(!active(), "a timer is not an animation");
        assert!(has_pending_timeouts());
        // The shell's `about_to_wait` right after the registering event anchors it.
        assert_eq!(next_deadline(0.0), Some(2.0));
        let mut frames = 0;
        let mut now = 0.0;
        while now < 1.99 {
            now += 1.0 / 60.0;
            let due = next_deadline(now).is_some_and(|at| at <= now);
            if active() || due {
                frames += 1;
                tick(now);
            }
        }
        assert_eq!(frames, 0, "idle app draws no frames while a timer is pending");
        assert_eq!(next_deadline(now), Some(2.0), "deadline anchored at registration, not receding");
        assert_eq!(fired.get(), 0);
        assert!(!tick(2.0), "firing the timer leaves the driver idle");
        assert_eq!(fired.get(), 1);
        assert!(!has_pending_timeouts());
    }
}
