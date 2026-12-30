//! [`Slider`] — a draggable value track in the shadcn style. A rounded `secondary`
//! track, a `primary`-filled range, and circular thumbs (2px primary border on
//! `background`, soft shadow, hover + focus ring).
//!
//! Mirrors shadcn/Radix `Slider`: a real `min`/`max`/`step` value domain, **one or
//! more thumbs** (pass [`range`](Slider::range) for a two-thumb range selector),
//! horizontal or vertical [`orientation`](Slider::orientation), a
//! [`disabled`](Slider::disabled) state, and full keyboard control (arrows step the
//! focused thumb, Home/End jump to the ends). Click/drag the track to move the
//! nearest thumb; every change is reported through `on_changed` as the current
//! value list.

use std::rc::Rc;

use pebbles_foundation::{Alignment, Axis, Color, EdgeInsets, Offset};
use pebbles_render::{Border, BorderRadius, BorderSide, BoxDecoration, BoxShadow, Cursor};

use crate::design::widget_state::{Prop, WidgetState, WidgetStateProperty, WidgetStates, said};
use crate::theme::theme;
use crate::widgets::{Container, GestureDetector, Opacity, Positioned, ignore_pointer, stack, text};
use pebbles_core::focus::create_focus;
use pebbles_core::keyboard::{KeyInput, Motion};
use pebbles_core::widget::{AnyWidget, IntoWidget};
use pebbles_core::{action_event, component_props, create_signal};

const HIT: f64 = 20.0; // interaction thickness (cross-axis)
const TRACK: f64 = 6.0; // shadcn track thickness
const THUMB: f64 = 16.0; // thumb diameter

/// How a slider looks where it doesn't follow its theme (Flutter's `Slider` colours and `SliderThemeData`).
#[derive(Clone, Default)]
struct Look {
    active: Prop<Color>,
    inactive: Prop<Color>,
    thumb: Prop<Color>,
    overlay: Prop<Color>,
    track_height: Option<f64>,
    thumb_size: Option<f64>,
    thumb_side: Prop<BorderSide>,
}

/// What a slider writes beside its track: a mark per step, the value over the thumb, and who is told when the thumb is let go.
#[derive(Clone, Default)]
struct Marks {
    ticks: bool,
    active_tick: Prop<Color>,
    inactive_tick: Prop<Color>,
    value_label: Option<Rc<dyn Fn(f64) -> String>>,
    on_change_end: Option<Rc<dyn Fn(Vec<f64>)>>,
}

/// A draggable value slider over a `min..=max` domain with one or more thumbs.
pub struct Slider {
    length: f64,
    min: f64,
    max: f64,
    step: f64,
    values: Option<Vec<f64>>,
    orientation: Axis,
    disabled: bool,
    autofocus: bool,
    /// The accessible name (read out by the screen reader).
    label: Option<String>,
    look: Look,
    marks: Marks,
    on_changed: Option<Rc<dyn Fn(Vec<f64>)>>,
}

/// Create a [`Slider`] of the given length (width when horizontal, height when
/// vertical). Defaults to the shadcn domain: `0..=100`, `step` 1, a single thumb at
/// the midpoint.
pub fn slider(length: f64) -> Slider {
    Slider {
        length,
        min: 0.0,
        max: 100.0,
        step: 1.0,
        values: None,
        orientation: Axis::Horizontal,
        disabled: false,
        autofocus: false,
        label: None,
        look: Look::default(),
        marks: Marks::default(),
        on_changed: None,
    }
}

impl Slider {
    /// The chosen part of the track (Flutter `Slider.activeColor`), a value per state.
    pub fn active_color(mut self, value: impl Into<WidgetStateProperty<Color>>) -> Self {
        self.look.active = Some(value.into());
        self
    }
    /// The rest of the track.
    pub fn inactive_color(mut self, value: impl Into<WidgetStateProperty<Color>>) -> Self {
        self.look.inactive = Some(value.into());
        self
    }
    /// The thumb's fill.
    pub fn thumb_color(mut self, value: impl Into<WidgetStateProperty<Color>>) -> Self {
        self.look.thumb = Some(value.into());
        self
    }
    /// The thumb's line.
    pub fn thumb_side(mut self, value: impl Into<WidgetStateProperty<BorderSide>>) -> Self {
        self.look.thumb_side = Some(value.into());
        self
    }
    /// The ring around the thumb while hovered, focused or dragged.
    pub fn overlay_color(mut self, value: impl Into<WidgetStateProperty<Color>>) -> Self {
        self.look.overlay = Some(value.into());
        self
    }
    /// How thick the track is (default 6; Material 4).
    pub fn track_height(mut self, height: f64) -> Self {
        self.look.track_height = Some(height);
        self
    }
    /// The thumb's diameter (default 16; Material 20).
    pub fn thumb_size(mut self, diameter: f64) -> Self {
        self.look.thumb_size = Some(diameter);
        self
    }
    /// A mark at every step (Flutter's `divisions`); none when they would lie closer than 4 px.
    pub fn ticks(mut self, on: bool) -> Self {
        self.marks.ticks = on;
        self
    }
    /// The marks on the chosen part (Flutter `SliderThemeData.activeTickMarkColor`).
    pub fn active_tick_color(mut self, value: impl Into<WidgetStateProperty<Color>>) -> Self {
        self.marks.active_tick = Some(value.into());
        self
    }
    /// The marks on the rest of the track.
    pub fn inactive_tick_color(mut self, value: impl Into<WidgetStateProperty<Color>>) -> Self {
        self.marks.inactive_tick = Some(value.into());
        self
    }
    /// The value in a bubble over the thumb while it is hovered, focused or dragged (Flutter's value indicator), written by `f`:
    /// `.value_label(|v| format!("{v:.0} %"))`.
    pub fn value_label(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.marks.value_label = Some(Rc::new(f));
        self
    }
    /// Told the values when the thumb is let go or a key has moved it (Flutter `onChangeEnd`): the moment to save.
    pub fn on_change_end(mut self, f: impl Fn(Vec<f64>) + 'static) -> Self {
        self.marks.on_change_end = Some(Rc::new(f));
        self
    }
    /// Lower bound of the value domain (default `0`).
    pub fn min(mut self, v: f64) -> Self {
        self.min = v;
        self
    }
    /// Upper bound of the value domain (default `100`).
    pub fn max(mut self, v: f64) -> Self {
        self.max = v;
        self
    }
    /// Snap increment; `0` for a continuous slider (default `1`).
    pub fn step(mut self, v: f64) -> Self {
        self.step = v.max(0.0);
        self
    }
    /// A single-thumb initial value.
    pub fn value(mut self, v: f64) -> Self {
        self.values = Some(vec![v]);
        self
    }
    /// A two-thumb range selector, seeded with `[lo, hi]`.
    pub fn range(mut self, lo: f64, hi: f64) -> Self {
        self.values = Some(vec![lo.min(hi), lo.max(hi)]);
        self
    }
    /// Orient vertically instead of horizontally.
    pub fn orientation(mut self, axis: Axis) -> Self {
        self.orientation = axis;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn autofocus(mut self) -> Self {
        self.autofocus = true;
        self
    }
    /// The accessible name read out by the screen reader (default "Slider").
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// Fired with the full value list on every click / drag / key step.
    pub fn on_changed(mut self, f: impl Fn(Vec<f64>) + 'static) -> Self {
        self.on_changed = Some(Rc::new(f));
        self
    }
}

struct SliderProps {
    length: f64,
    min: f64,
    max: f64,
    step: f64,
    values: Vec<f64>,
    orientation: Axis,
    disabled: bool,
    autofocus: bool,
    label: Option<String>,
    look: Look,
    marks: Marks,
    on_changed: Option<Rc<dyn Fn(Vec<f64>)>>,
}

impl IntoWidget for Slider {
    fn into_widget(self) -> AnyWidget {
        // Resolve the seed values: default to a single mid-domain thumb.
        let values = self.values.unwrap_or_else(|| vec![self.min + (self.max - self.min) * 0.5]);
        component_props(
            render_slider,
            SliderProps {
                length: self.length,
                // Guard: order the domain so downstream clamp(min, max) never panics.
                min: self.min.min(self.max),
                max: self.max.max(self.min),
                step: self.step,
                values,
                orientation: self.orientation,
                disabled: self.disabled,
                autofocus: self.autofocus,
                label: self.label,
                look: self.look,
                marks: self.marks,
                on_changed: self.on_changed,
            },
        )
        .into_widget()
    }
}

fn render_slider(p: &SliderProps) -> AnyWidget {
    let c = theme().colors;
    let (min, max, step, len, orient) = (p.min, p.max, p.step, p.length, p.orientation);
    let domain = (max - min).abs().max(1e-9);

    let vals = create_signal(p.values.clone());
    let active = create_signal(0usize);
    let hovered = create_signal(false);
    let node = create_focus();
    let pressed = create_signal(false);

    // Commit a new value to thumb `i`, snapped to `step` and clamped between its
    // neighbors, then report the whole list.
    let apply: Rc<dyn Fn(usize, f64)> = {
        let on = p.on_changed.clone();
        Rc::new(move |i: usize, v: f64| {
            vals.update(|xs| {
                let lo = if i > 0 { xs[i - 1] } else { min };
                let hi = if i + 1 < xs.len() { xs[i + 1] } else { max };
                let snapped = {
                    let v = v.clamp(min, max);
                    if step > 0.0 { min + ((v - min) / step).round() * step } else { v }
                };
                xs[i] = snapped.clamp(lo.min(hi), lo.max(hi));
            });
            if let Some(cb) = &on {
                cb(vals.peek());
            }
        })
    };

    // Map a local pointer position to a value and move the nearest thumb to it.
    let move_to: Rc<dyn Fn(f64, f64)> = {
        let apply = apply.clone();
        Rc::new(move |px: f64, py: f64| {
            let frac = match orient {
                Axis::Horizontal => px / len,
                Axis::Vertical => 1.0 - py / len,
            }
            .clamp(0.0, 1.0);
            let v = min + frac * domain;
            let xs = vals.peek();
            let mut i = 0;
            let mut best = f64::MAX;
            for (k, &x) in xs.iter().enumerate() {
                let d = (x - v).abs();
                if d < best {
                    best = d;
                    i = k;
                }
            }
            active.set(i);
            node.request_focus();
            apply(i, v);
        })
    };

    // Keyboard: arrows step the active thumb; Home/End jump to the domain ends.
    if !p.disabled {
        node.register(Rc::new(|| {}), None, p.autofocus);
        let apply_kb = apply.clone();
        let ended = p.marks.on_change_end.clone();
        node.register_editor(Rc::new(move |k: KeyInput| {
            let i = active.peek();
            let cur = vals.peek()[i];
            let stp = if step > 0.0 { step } else { domain / 100.0 };
            let nv = match k {
                KeyInput::Move { motion, .. } => match motion {
                    Motion::Left | Motion::Down => Some(cur - stp),
                    Motion::Right | Motion::Up => Some(cur + stp),
                    Motion::LineStart | Motion::DocStart => Some(min),
                    Motion::LineEnd | Motion::DocEnd => Some(max),
                    _ => None,
                },
                _ => None,
            };
            if let Some(nv) = nv {
                apply_kb(i, nv);
                if let Some(f) = &ended {
                    f(vals.peek());
                }
            }
        }));
    }

    // ----- geometry -----
    let m3 = theme().m3();
    let (thumb, bar) = if m3 { (20.0, 4.0) } else { (THUMB, TRACK) };
    let (thumb, bar) = (p.look.thumb_size.unwrap_or(thumb), p.look.track_height.unwrap_or(bar));
    let hit = HIT.max(thumb).max(bar);
    let values = vals.get();
    let active_i = active.get();
    let is_hovered = hovered.get();
    let focused = !p.disabled && node.is_focus_visible();
    let frac = |v: f64| ((v - min) / domain).clamp(0.0, 1.0);
    let lo_f = if values.len() > 1 { frac(values[0]) } else { 0.0 };
    let hi_f = frac(*values.last().unwrap());

    let horiz = orient == Axis::Horizontal;
    let cross_off = |thickness: f64| (hit - thickness) / 2.0;

    let now = WidgetStates::NONE
        .with(WidgetState::Focused, focused)
        .with(WidgetState::Hovered, is_hovered)
        .with(WidgetState::Disabled, p.disabled);
    let active_color = said(&p.look.active, now).unwrap_or(c.primary);
    let rest_color = said(&p.look.inactive, now).unwrap_or(c.secondary);
    let thumb_color = said(&p.look.thumb, now);
    let side = said(&p.look.thumb_side, now);
    let overlay = said(&p.look.overlay, now);

    // Track + filled range.
    let track = if horiz {
        Positioned::new(rounded(len, bar, rest_color)).left(0.0).top(cross_off(bar))
    } else {
        Positioned::new(rounded(bar, len, rest_color)).left(cross_off(bar)).top(0.0)
    };
    let fill_len = ((hi_f - lo_f) * len).max(0.0);
    let fill = if horiz {
        Positioned::new(rounded(fill_len, bar, active_color)).left(lo_f * len).top(cross_off(bar))
    } else {
        // vertical fill grows from the bottom (top = max)
        Positioned::new(rounded(bar, fill_len, active_color)).left(cross_off(bar)).top(len * (1.0 - hi_f))
    };

    let mut kids: Vec<AnyWidget> = vec![track.into_widget(), fill.into_widget()];
    // A mark per step, on the track.
    let steps = if step > 0.0 { (domain / step).round() as usize } else { 0 };
    let dot = (bar / 2.0).clamp(2.0, 4.0);
    if p.marks.ticks && steps > 0 && (len - dot) / steps as f64 >= 4.0 {
        let on = said(&p.marks.active_tick, now).unwrap_or(c.primary_foreground.with_alpha(0.6));
        let off = said(&p.marks.inactive_tick, now).unwrap_or(c.muted_foreground.with_alpha(0.6));
        for i in 0..=steps {
            let f = (i as f64 * step / domain).min(1.0);
            let mark = rounded(dot, dot, if f >= lo_f && f <= hi_f { on } else { off });
            let along = (f * len - dot / 2.0).clamp(1.0, len - dot - 1.0);
            let mark = Positioned::new(mark);
            kids.push(
                if horiz {
                    mark.left(along).top(cross_off(dot))
                } else {
                    mark.left(cross_off(dot)).top(len - along - dot)
                }
                .into_widget(),
            );
        }
    }
    // Thumbs.
    for (i, &v) in values.iter().enumerate() {
        let f = frac(v);
        let ring = if focused && i == active_i {
            overlay.or(Some(c.ring.with_alpha(0.55)))
        } else if is_hovered {
            overlay.or(Some(c.ring.with_alpha(0.22)))
        } else {
            None
        };
        let t = if m3 {
            let halo = if focused && i == active_i {
                0.1
            } else if is_hovered {
                0.08
            } else {
                0.0
            };
            let fill = thumb_color.unwrap_or(active_color);
            let around = overlay.filter(|_| halo > 0.0).unwrap_or(fill.with_alpha(halo));
            let mut disc = BoxDecoration::new().color(fill).radius(BorderRadius::all(999.0));
            if let Some(side) = side {
                disc = disc.border(Border::all(side));
            }
            let disc = disc.shadow(BoxShadow::new(around, Offset::ZERO, 0.0, 10.0));
            Container::new().width(thumb).height(thumb).decoration(disc)
        } else {
            mk_thumb(
                thumb,
                thumb_color.unwrap_or(c.background),
                side.unwrap_or(BorderSide::new(active_color, 2.0)),
                ring,
            )
        };
        let pos = if horiz {
            Positioned::new(t).left((f * len - thumb / 2.0).clamp(0.0, len - thumb)).top(cross_off(thumb))
        } else {
            Positioned::new(t)
                .left(cross_off(thumb))
                .top((len * (1.0 - f) - thumb / 2.0).clamp(0.0, len - thumb))
        };
        kids.push(pos.into_widget());
    }

    // The value over the thumb being used. It lies outside the slider's own box and takes no presses.
    if let Some(write) =
        p.marks.value_label.as_ref().filter(|_| !p.disabled && (is_hovered || focused || pressed.get()))
    {
        let v = values[active_i.min(values.len() - 1)];
        let bubble = Container::new()
            .padding(EdgeInsets::symmetric(8.0, 3.0))
            .decoration(BoxDecoration::new().color(c.primary).radius(BorderRadius::all(6.0)))
            .child(text(write(v)).size(12.0).weight(500.0).color(c.primary_foreground));
        let (w, h, f) = (120.0, 24.0, frac(v));
        let (across, spot) = if horiz {
            (Alignment::BOTTOM_CENTER, (f * len - w / 2.0, -h - 4.0))
        } else {
            (Alignment::CENTER_LEFT, (hit + 6.0, len * (1.0 - f) - h / 2.0))
        };
        let place = Container::new().width(w).height(h).alignment(across).child(bubble);
        kids.push(Positioned::new(ignore_pointer(place)).left(spot.0).top(spot.1).into_widget());
    }

    let (body_w, body_h) = if horiz { (len, hit) } else { (hit, len) };
    let body = Container::new()
        .width(body_w)
        .height(body_h)
        .alignment(Alignment::TOP_LEFT)
        .child(stack(kids).alignment(Alignment::TOP_LEFT));

    let control: AnyWidget = if p.disabled {
        GestureDetector::new(Opacity::new(0.55, body)).cursor(Cursor::NotAllowed).into_widget()
    } else {
        let a_press = move_to.clone();
        let a_start = move_to.clone();
        let a_move = move_to.clone();
        let ended = p.marks.on_change_end.clone();
        let end: Rc<dyn Fn()> = Rc::new(move || {
            pressed.set(false);
            if let Some(f) = &ended {
                f(vals.peek());
            }
        });
        let tap_end = end.clone();
        GestureDetector::new(body)
            .cursor(crate::design::theme::action_cursor())
            .on_hover_enter(move || hovered.set(true))
            .on_hover_exit(move || hovered.set(false))
            // Jump to the press point on pointer-down (Flutter/VS Code); the drag
            // then follows once the gesture layer's pan slop is crossed.
            .on_pointer_down(action_event(move |e| {
                pressed.set(true);
                a_press(e.position.x, e.position.y);
            }))
            .on_pan_start(action_event(move |e| a_start(e.position.x, e.position.y)))
            .on_pan_update(action_event(move |e| a_move(e.position.x, e.position.y)))
            .on_pan_end(move || end())
            .on_tap(move || tap_end())
            // Sliders consume right-clicks by default.
            .on_secondary_tap(|| {})
            .into_widget()
    };

    // Accessibility: the slider announces its name + current values.
    let name = p.label.clone().unwrap_or_else(|| "Slider".to_string());
    let value = vals.get().iter().map(|v| format!("{v:.0}")).collect::<Vec<_>>().join(", ");
    crate::widgets::semantics(pebbles_render::SemanticsRole::Slider, name, control)
        .value(value)
        .disabled(p.disabled)
        .into_widget()
}

/// A rounded, solidly-colored bar.
fn rounded(w: f64, h: f64, color: Color) -> Container {
    Container::new()
        .width(w)
        .height(h)
        .decoration(BoxDecoration::new().color(color).radius(BorderRadius::all(999.0)))
}

/// The circular thumb: white fill, 2px accent border, soft drop shadow, plus an
/// optional hover/focus ring rendered as a spread shadow.
fn mk_thumb(size: f64, bg: Color, side: BorderSide, ring: Option<Color>) -> Container {
    let mut deco = BoxDecoration::new()
        .color(bg)
        .border(Border::all(side))
        .radius(BorderRadius::all(999.0))
        .shadow(BoxShadow::new(Color::from_rgba8(0, 0, 0, 30), Offset::new(0.0, 1.0), 2.0, 0.0));
    if let Some(ring) = ring {
        // A 0-blur spread reads as a solid ring around the thumb.
        deco = deco.shadow(BoxShadow::new(ring, Offset::new(0.0, 0.0), 0.0, 4.0));
    }
    Container::new().width(size).height(size).decoration(deco)
}
