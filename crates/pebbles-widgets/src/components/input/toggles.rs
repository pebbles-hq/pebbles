//! Selection controls: [`Checkbox`], [`Switch`], [`Radio`] and [`Toggle`].
//!
//! These are **controlled** (value in, `on_changed` out) and **animated**: each is a
//! function component that tweens its visual state whenever the value flips — the
//! switch thumb slides, the track/box colors cross-fade, and the check/dot fade in.
//!
//! Every control shares the button-grade capability set: three [`ToggleSize`]s, a
//! custom accent [`color`](Checkbox::color), a [`disabled`](Checkbox::disabled)
//! state (dimmed + not-allowed cursor, no callbacks), an optional in-line
//! [`label`](Checkbox::label) / [`description`](Checkbox::description) that becomes
//! part of the tap target, hover feedback, an animated focus ring, and keyboard
//! activation (Tab to focus, Space/Enter to toggle).

use pebbles_core::IntoCallback;
use std::rc::Rc;

use pebbles_foundation::{Alignment, Axis, Color, CrossAxisAlignment, EdgeInsets, MainAxisSize};
use pebbles_render::{
    Border, BorderRadius, BorderSide, BoxDecoration, BoxShadow, Cursor, IconData, IconKind, TextStyle,
};

use super::button_style::{ButtonStyle, OutlinedBorder, over};
use crate::components::icon;
use crate::design::widget_state::{Prop, WidgetState, WidgetStateProperty, WidgetStates, said};
use crate::theme::{ControlSize, mix, theme};
use crate::widgets::{
    ClipRRect, Container, GestureDetector, Opacity, Positioned, center, column, gap_h, gap_w, row, stack,
    text,
};
use pebbles_core::context::Callback;
use pebbles_core::focus::{FocusNode, create_focus};
use pebbles_core::reactive::{Signal, create_signal};
use pebbles_core::widget::{AnyWidget, IntoWidget};
use pebbles_core::{animated, children, component_props};

/// Default transition time for the controls.
const DUR: f64 = 0.16;

/// The size of a selection control — the shared [`ControlSize`] scale. Scales the
/// control, its label font and the gap between them; a [`Toggle`] button takes the
/// same height as a [`Button`](super::Button) of that size.
pub type ToggleSize = ControlSize;

impl ControlSize {
    /// Edge length of the checkbox box / radio ring.
    fn box_dim(self) -> f64 {
        match self {
            Self::Xs => 14.0,
            // Material's are larger, for a finger.
            Self::Md if theme().m3() => 18.0,
            Self::Sm | Self::Md => 16.0,
            Self::Lg => 18.0,
            Self::Custom(m) => (m.height * 0.57).round().max(8.0),
        }
    }
    /// Label font size.
    fn font(self) -> f32 {
        self.metrics().font
    }
    /// Gap between the control and its label.
    fn gap(self) -> f64 {
        (self.metrics().height * 0.29).round().max(4.0)
    }
    /// Switch geometry: `(track_w, track_h, thumb, inset)`.
    fn switch(self) -> (f64, f64, f64, f64) {
        let track_h = match self {
            Self::Xs => 16.0,
            Self::Sm => 18.0,
            Self::Md => 20.0,
            Self::Lg => 24.0,
            Self::Custom(m) => (m.height * 0.7).round().max(10.0),
        };
        (track_h * 1.8, track_h, track_h - 4.0, 2.0)
    }
}

// ---------------------------------------------------------------------------
// Shared composition helpers
// ---------------------------------------------------------------------------

/// The states a control is in, chosen or not.
fn states(chosen: bool, hovered: bool, focused: bool, disabled: bool) -> WidgetStates {
    WidgetStates::NONE
        .with(WidgetState::Selected, chosen)
        .with(WidgetState::Hovered, hovered)
        .with(WidgetState::Focused, focused)
        .with(WidgetState::Disabled, disabled)
}

/// A colour on its way from the one it has unchosen to the one it has chosen (`t`, 0 to 1): what the widget sets for
/// each, else its theme's `off` and `on`.
fn between(p: &Prop<Color>, at: impl Fn(bool) -> WidgetStates, off: Color, on: Color, t: f64) -> Color {
    mix(said(p, at(false)).unwrap_or(off), said(p, at(true)).unwrap_or(on), t as f32)
}

/// The same for a line, whose width moves too.
fn side_between(
    p: &Prop<BorderSide>,
    at: impl Fn(bool) -> WidgetStates,
    off: (Color, f64),
    on: (Color, f64),
    t: f64,
) -> BorderSide {
    let get = |chosen, own: (Color, f64)| said(p, at(chosen)).unwrap_or(BorderSide::new(own.0, own.1));
    let (a, b) = (get(false, off), get(true, on));
    BorderSide { color: mix(a.color, b.color, t as f32), width: a.width + (b.width - a.width) * t, ..b }
}

/// The disc a state lays around a control (Flutter's overlay), over nothing of the layout.
fn halo(control: Container, overlay: &Prop<Color>, states: WidgetStates, room: f64) -> Container {
    let Some(color) = said(overlay, states).filter(|c| c.components[3] > 0.0) else { return control };
    let disc = BoxShadow::new(color, pebbles_foundation::Offset::ZERO, 0.0, room);
    Container::new()
        .decoration(BoxDecoration::new().radius(BorderRadius::all(999.0)).shadow(disc))
        .child(control)
}

/// Lay an optional label / description beside a control. The whole row becomes the
/// tap target (wired by [`wire`]), so clicking the text toggles too. A single-line
/// label centers against the control; a description top-aligns them.
fn labeled(
    control: AnyWidget,
    size: ToggleSize,
    label: Option<String>,
    desc: Option<String>,
    disabled: bool,
    words: Option<&TextStyle>,
) -> AnyWidget {
    if label.is_none() && desc.is_none() {
        return control;
    }
    let c = theme().colors;
    let has_desc = desc.is_some();
    let fg = if disabled { c.muted_foreground } else { c.foreground };
    let mut lines: Vec<AnyWidget> = Vec::new();
    if let Some(l) = label {
        let label = text(l).size(size.font()).weight(500.0).color(fg);
        lines.push(match words {
            Some(own) => label.text_style(own).into_widget(),
            None => label.into_widget(),
        });
    }
    if let Some(d) = desc {
        if !lines.is_empty() {
            lines.push(gap_h(2.0).into_widget());
        }
        lines.push(text(d).size(size.font() - 1.0).line_height(1.35).color(c.muted_foreground).into_widget());
    }
    let block =
        column(lines).cross_axis_alignment(CrossAxisAlignment::Start).main_axis_size(MainAxisSize::Min);
    let cross = if has_desc { CrossAxisAlignment::Start } else { CrossAxisAlignment::Center };
    row(children![control, gap_w(size.gap()), block])
        .cross_axis_alignment(cross)
        .main_axis_size(MainAxisSize::Min)
        .into_widget()
}

/// Wrap the control body in its gesture + focus behavior. When `disabled`, the body
/// is dimmed and shows the not-allowed cursor with no handlers. Otherwise it takes a
/// pointer cursor, tracks hover, focuses on press, registers Space/Enter activation,
/// and fires `on` on tap.
fn wire(
    body: AnyWidget,
    disabled: bool,
    on: &Option<Callback>,
    hovered: Signal<bool>,
    node: FocusNode,
    autofocus: bool,
) -> AnyWidget {
    if disabled {
        return GestureDetector::new(Opacity::new(0.55, body)).cursor(Cursor::NotAllowed).into_widget();
    }
    // Keyboard activation reuses the tap callback (Space/Enter while focused).
    let activation: Rc<dyn Fn()> = match on {
        Some(Callback::Plain(f)) => f.clone(),
        _ => Rc::new(|| {}),
    };
    node.register(activation, None, autofocus);
    node.set_enter_goes_on();
    let mut g = GestureDetector::new(body)
        .cursor(crate::design::theme::action_cursor())
        .on_hover_enter(move || hovered.set(true))
        .on_hover_exit(move || hovered.set(false))
        .on_pointer_down(move || node.request_focus());
    if let Some(cb) = on.clone() {
        g = g.on_tap(cb);
    }
    // Selection controls consume right-clicks by default.
    g = g.on_secondary_tap(|| {});
    g.into_widget()
}

// ---------------------------------------------------------------------------
// Checkbox
// ---------------------------------------------------------------------------

/// A checkbox. `value` is the current state; `on_changed` fires on tap with the new
/// value (Flutter `Checkbox.onChanged`).
#[derive(Clone, Default)]
pub struct Checkbox {
    value: bool,
    indeterminate: bool,
    size: ToggleSize,
    color: Option<Color>,
    disabled: bool,
    autofocus: bool,
    label: Option<String>,
    description: Option<String>,
    on_changed: Option<Rc<dyn Fn(bool)>>,
    on_tap: Option<Callback>,
    label_style: Option<TextStyle>,
    fill: Prop<Color>,
    check: Prop<Color>,
    overlay: Prop<Color>,
    side: Prop<BorderSide>,
    shape: Option<OutlinedBorder>,
}

/// The line of an empty checkbox or radio button: Material's is heavier and darker.
fn rest_line() -> (Color, f64) {
    let c = theme().colors;
    if theme().m3() { (c.muted_foreground, 2.0) } else { (c.border, 1.5) }
}

/// A checkbox's corners: the theme's, but never so round that it reads as a radio button.
fn checkbox_radius() -> f64 {
    let own = theme().radius_sm();
    if theme().m3() { 2.0 } else { own.min(5.0) }
}

/// Create a [`Checkbox`].
pub fn checkbox(value: bool) -> Checkbox {
    Checkbox { value, ..Default::default() }
}

impl Checkbox {
    /// The box's fill, a value per state (Flutter `Checkbox.fillColor`): `Selected` is checked.
    pub fn fill_color(mut self, value: impl Into<WidgetStateProperty<Color>>) -> Self {
        self.fill = Some(value.into());
        self
    }
    /// The check's colour.
    pub fn check_color(mut self, value: impl Into<WidgetStateProperty<Color>>) -> Self {
        self.check = Some(value.into());
        self
    }
    /// A disc around the box while hovered, focused…; none by default.
    pub fn overlay_color(mut self, value: impl Into<WidgetStateProperty<Color>>) -> Self {
        self.overlay = Some(value.into());
        self
    }
    /// The box's line, a value per state.
    pub fn side(mut self, value: impl Into<WidgetStateProperty<BorderSide>>) -> Self {
        self.side = Some(value.into());
        self
    }
    /// The box's corners.
    pub fn shape(mut self, shape: OutlinedBorder) -> Self {
        self.shape = Some(shape);
        self
    }
    /// How the label is written; what it leaves out stays the theme's.
    pub fn label_style(mut self, style: TextStyle) -> Self {
        self.label_style = Some(style);
        self
    }
    pub fn size(mut self, size: ToggleSize) -> Self {
        self.size = size;
        self
    }
    /// Show the indeterminate ("mixed") state — a filled box with a dash instead of a
    /// check. Tapping it fires `on_changed` (the caller typically resolves to checked).
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }
    /// Custom accent color for the checked fill (defaults to the theme primary).
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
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
    /// An in-line label beside the box; clicking it toggles the box.
    pub fn label(mut self, s: impl Into<String>) -> Self {
        self.label = Some(s.into());
        self
    }
    /// A muted secondary line under the label.
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = Some(s.into());
        self
    }
    /// Called on tap / Space / Enter with the **new** value: `!value`, or `true` from the
    /// indeterminate state (Flutter `Checkbox.onChanged(bool?)`, non-tristate).
    pub fn on_changed(mut self, cb: impl Fn(bool) + 'static) -> Self {
        self.on_changed = Some(Rc::new(cb));
        self
    }
    /// Argument-less tap callback (the pre-0.x `on_changed` shape) — for callers that
    /// flip their own state. Prefer [`on_changed`](Self::on_changed).
    pub fn on_tap(mut self, cb: impl IntoCallback) -> Self {
        self.on_tap = Some(cb.into_callback());
        self
    }
    /// The combined tap callback handed to the gesture/focus wiring.
    fn tap_callback(&self) -> Option<Callback> {
        let next = self.indeterminate || !self.value;
        match (self.on_changed.clone(), self.on_tap.clone()) {
            (None, tap) => tap,
            (Some(f), tap) => Some(pebbles_core::action(move || {
                f(next);
                if let Some(Callback::Plain(t)) = &tap {
                    t();
                }
            })),
        }
    }
}

impl IntoWidget for Checkbox {
    fn into_widget(self) -> AnyWidget {
        component_props(render_checkbox, self).into_widget()
    }
}

fn render_checkbox(p: &Checkbox) -> AnyWidget {
    let c = theme().colors;
    let hovered = create_signal(false);
    let node = create_focus();
    let accent = p.color.unwrap_or(c.primary);
    // Both checked and indeterminate read as a filled box.
    let filled = p.value || p.indeterminate;
    let t = animated(if filled { 1.0 } else { 0.0 }, DUR);
    let hv = if p.disabled { 0.0 } else { animated(if hovered.get() { 1.0 } else { 0.0 }, 0.12) };
    let focused = !p.disabled && node.is_focus_visible();
    let dim = p.size.box_dim();
    let glyph = if p.indeterminate { IconKind::Minus } else { IconKind::Check };

    let at = |chosen| states(chosen, hovered.get(), focused, p.disabled);
    let bg = between(&p.fill, at, c.background, accent, t);
    // Fill/border track the accent as it checks; hover darkens the border only while
    // unchecked (checked already reads as filled).
    let (line, line_w) = rest_line();
    let on_line = said(&p.fill, at(true)).unwrap_or(accent);
    let mut side = side_between(&p.side, at, (line, line_w), (on_line, line_w), t);
    if p.side.is_none() {
        side.color = mix(side.color, c.foreground, 0.22 * hv as f32 * (1.0 - t as f32));
    }
    let corners = p.shape.map_or(BorderRadius::all(checkbox_radius()), OutlinedBorder::radius);
    let mark = said(&p.check, at(true)).unwrap_or(c.primary_foreground);

    let deco = BoxDecoration::new().color(bg).radius(corners).border(Border::all(side));
    let mut box_ = Container::new()
        .decoration(deco)
        .width(dim)
        .height(dim)
        .alignment(Alignment::CENTER)
        .child(center(Opacity::new(t as f32, icon(glyph).size(dim * 0.72).color(mark))));
    if focused {
        // A foreground ring never moves the content (PB2).
        box_ =
            box_.foreground_decoration(BoxDecoration::new().radius(corners).border(Border::new(c.ring, 2.0)));
    }
    let box_ = halo(box_, &p.overlay, at(filled), dim * 0.5);

    let body = labeled(
        box_.into_widget(),
        p.size,
        p.label.clone(),
        p.description.clone(),
        p.disabled,
        p.label_style.as_ref(),
    );
    let out = wire(body, p.disabled, &p.tap_callback(), hovered, node, p.autofocus);
    crate::widgets::semantics(
        crate::widgets::SemanticsRole::Checkbox,
        p.label.clone().unwrap_or_default(),
        out,
    )
    .checked(p.value)
    .disabled(p.disabled)
    .into_widget()
}

// ---------------------------------------------------------------------------
// Switch
// ---------------------------------------------------------------------------

/// A toggle switch. The thumb slides and the track fades between states.
#[derive(Clone, Default)]
pub struct Switch {
    value: bool,
    size: ToggleSize,
    color: Option<Color>,
    disabled: bool,
    autofocus: bool,
    label: Option<String>,
    description: Option<String>,
    on_changed: Option<Callback>,
    label_style: Option<TextStyle>,
    thumb: Prop<Color>,
    track: Prop<Color>,
    outline: Prop<Color>,
    outline_width: Prop<f64>,
    thumb_icon: Prop<IconData>,
    overlay: Prop<Color>,
}

/// Create a [`Switch`].
pub fn switch(value: bool) -> Switch {
    Switch { value, ..Default::default() }
}

impl Switch {
    /// The thumb, a value per state (Flutter `Switch.thumbColor`): `Selected` is on.
    pub fn thumb_color(mut self, value: impl Into<WidgetStateProperty<Color>>) -> Self {
        self.thumb = Some(value.into());
        self
    }
    /// The track, a value per state.
    pub fn track_color(mut self, value: impl Into<WidgetStateProperty<Color>>) -> Self {
        self.track = Some(value.into());
        self
    }
    /// The line around the track.
    pub fn track_outline_color(mut self, value: impl Into<WidgetStateProperty<Color>>) -> Self {
        self.outline = Some(value.into());
        self
    }
    /// How thick that line is (Material's 2; the other looks have none until it is set).
    pub fn track_outline_width(mut self, value: impl Into<WidgetStateProperty<f64>>) -> Self {
        self.outline_width = Some(value.into());
        self
    }
    /// An icon in the thumb, a value per state.
    pub fn thumb_icon(mut self, value: impl Into<WidgetStateProperty<IconData>>) -> Self {
        self.thumb_icon = Some(value.into());
        self
    }
    /// A disc around the thumb while hovered, focused…; none by default.
    pub fn overlay_color(mut self, value: impl Into<WidgetStateProperty<Color>>) -> Self {
        self.overlay = Some(value.into());
        self
    }
    /// The thumb while on, and while off.
    pub fn thumb_colors(self, on: Color, off: Color) -> Self {
        self.thumb_color(WidgetStateProperty::all(off).when(WidgetState::Selected, on))
    }
    /// The track while on, and while off.
    pub fn track_colors(self, on: Color, off: Color) -> Self {
        self.track_color(WidgetStateProperty::all(off).when(WidgetState::Selected, on))
    }
    /// How the label is written; what it leaves out stays the theme's.
    pub fn label_style(mut self, style: TextStyle) -> Self {
        self.label_style = Some(style);
        self
    }
    pub fn size(mut self, size: ToggleSize) -> Self {
        self.size = size;
        self
    }
    /// Custom accent color for the "on" track (defaults to the theme primary).
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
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
    pub fn label(mut self, s: impl Into<String>) -> Self {
        self.label = Some(s.into());
        self
    }
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = Some(s.into());
        self
    }
    pub fn on_changed(mut self, cb: impl IntoCallback) -> Self {
        self.on_changed = Some(cb.into_callback());
        self
    }
}

impl IntoWidget for Switch {
    fn into_widget(self) -> AnyWidget {
        component_props(render_switch, self).into_widget()
    }
}

fn render_switch(p: &Switch) -> AnyWidget {
    let c = theme().colors;
    let hovered = create_signal(false);
    let node = create_focus();
    let accent = p.color.unwrap_or(c.primary);
    let t = animated(if p.value { 1.0 } else { 0.0 }, 0.18);
    let focused = !p.disabled && node.is_focus_visible();
    if theme().m3() {
        return material_switch(p, hovered, node, focused, accent, t);
    }
    let (tw, th, thumb, inset) = p.size.switch();

    let at = |chosen| states(chosen, hovered.get(), focused, p.disabled);
    let track_color = between(&p.track, at, c.input, accent, t);
    // Off thumb is the muted foreground (Material: the off handle contrasts the track); `c.background` vanished on a dark panel.
    let thumb_color = between(&p.thumb, at, c.muted_foreground, c.background, t);
    let left = inset + (tw - thumb - inset * 2.0) * t;
    let knob = Container::new().color(thumb_color).width(thumb).height(thumb);
    let thumb_w =
        ClipRRect::new(BorderRadius::all(thumb / 2.0), thumb_glyph(p, knob, at(p.value), thumb, track_color));
    let thumb_w = halo(Container::new().child(thumb_w), &p.overlay, at(p.value), thumb * 0.5);
    let mut deco = BoxDecoration::new().color(track_color).radius(BorderRadius::all(999.0));
    if focused {
        deco = deco.border(Border::new(c.ring, 2.0));
    } else if let Some(line) = said(&p.outline, at(p.value)) {
        deco = deco.border(Border::new(line, said(&p.outline_width, at(p.value)).unwrap_or(1.0)));
    }
    let track = Container::new()
        .decoration(deco)
        .width(tw)
        .height(th)
        .child(stack(children![Positioned::new(thumb_w).left(left).top(inset)]));

    let body = labeled(
        track.into_widget(),
        p.size,
        p.label.clone(),
        p.description.clone(),
        p.disabled,
        p.label_style.as_ref(),
    );
    let out = wire(body, p.disabled, &p.on_changed, hovered, node, p.autofocus);
    crate::widgets::semantics(crate::widgets::SemanticsRole::Switch, p.label.clone().unwrap_or_default(), out)
        .checked(p.value)
        .disabled(p.disabled)
        .into_widget()
}

/// The icon a switch has in its thumb, in the track's colour.
fn thumb_glyph(p: &Switch, knob: Container, states: WidgetStates, thumb: f64, ink: Color) -> Container {
    match said(&p.thumb_icon, states) {
        Some(glyph) => {
            knob.alignment(Alignment::CENTER).child(center(icon(glyph).size(thumb * 0.66).color(ink)))
        }
        None => knob,
    }
}

/// Material 3's switch: a wide track with a line around it, and a thumb that grows when it is on.
fn material_switch(
    p: &Switch,
    hovered: Signal<bool>,
    node: FocusNode,
    focused: bool,
    accent: Color,
    t: f64,
) -> AnyWidget {
    let c = theme().colors;
    let at = |chosen| states(chosen, hovered.get(), focused, p.disabled);
    // 52 x 32 at the standard size, the others in proportion.
    let k = p.size.switch().1 / 20.0;
    let (tw, th) = (52.0 * k, 32.0 * k);
    let thumb = (16.0 + 8.0 * t) * k;
    let center_x = (16.0 + 20.0 * t) * k;
    let knob = Container::new()
        .decoration(
            BoxDecoration::new()
                .color(between(&p.thumb, at, c.muted_foreground, c.primary_foreground, t))
                .radius(BorderRadius::all(999.0)),
        )
        .width(thumb)
        .height(thumb);
    let track_color = between(&p.track, at, c.muted, accent, t);
    let knob = halo(thumb_glyph(p, knob, at(p.value), thumb, track_color), &p.overlay, at(p.value), 8.0 * k);
    let round = || BoxDecoration::new().radius(BorderRadius::all(999.0));
    let own_line = said(&p.track, at(true)).unwrap_or(accent);
    let line = if focused { c.ring } else { between(&p.outline, at, c.muted_foreground, own_line, t) };
    let line_w = said(&p.outline_width, at(p.value)).unwrap_or(2.0 * k.min(1.0));
    let track = Container::new()
        .decoration(round().color(track_color))
        .foreground_decoration(round().border(Border::new(line, line_w)))
        .width(tw)
        .height(th)
        .child(stack(children![Positioned::new(knob).left(center_x - thumb / 2.0).top((th - thumb) / 2.0)]));
    let body = labeled(
        track.into_widget(),
        p.size,
        p.label.clone(),
        p.description.clone(),
        p.disabled,
        p.label_style.as_ref(),
    );
    let out = wire(body, p.disabled, &p.on_changed, hovered, node, p.autofocus);
    crate::widgets::semantics(crate::widgets::SemanticsRole::Switch, p.label.clone().unwrap_or_default(), out)
        .checked(p.value)
        .disabled(p.disabled)
        .into_widget()
}

// ---------------------------------------------------------------------------
// Radio
// ---------------------------------------------------------------------------

/// A radio button. `selected` is the current state; `on_selected` fires on tap.
#[derive(Clone, Default)]
pub struct Radio {
    selected: bool,
    size: ToggleSize,
    color: Option<Color>,
    disabled: bool,
    autofocus: bool,
    label: Option<String>,
    description: Option<String>,
    on_selected: Option<Callback>,
    label_style: Option<TextStyle>,
    fill: Prop<Color>,
    background: Prop<Color>,
    overlay: Prop<Color>,
    side: Prop<BorderSide>,
    inner_size: Option<f64>,
}

/// Create a [`Radio`].
pub fn radio(selected: bool) -> Radio {
    Radio { selected, ..Default::default() }
}

impl Radio {
    /// The ring and the dot, a value per state (Flutter `Radio.fillColor`): `Selected` is chosen.
    pub fn fill_color(mut self, value: impl Into<WidgetStateProperty<Color>>) -> Self {
        self.fill = Some(value.into());
        self
    }
    /// Inside the ring.
    pub fn background_color(mut self, value: impl Into<WidgetStateProperty<Color>>) -> Self {
        self.background = Some(value.into());
        self
    }
    /// A disc around the button while hovered, focused…; none by default.
    pub fn overlay_color(mut self, value: impl Into<WidgetStateProperty<Color>>) -> Self {
        self.overlay = Some(value.into());
        self
    }
    /// The ring's line, a value per state.
    pub fn side(mut self, value: impl Into<WidgetStateProperty<BorderSide>>) -> Self {
        self.side = Some(value.into());
        self
    }
    /// The dot's diameter (default: half the button).
    pub fn inner_size(mut self, diameter: f64) -> Self {
        self.inner_size = Some(diameter);
        self
    }
    /// How the label is written; what it leaves out stays the theme's.
    pub fn label_style(mut self, style: TextStyle) -> Self {
        self.label_style = Some(style);
        self
    }
    pub fn size(mut self, size: ToggleSize) -> Self {
        self.size = size;
        self
    }
    /// Custom accent color for the selected dot/ring (defaults to the theme primary).
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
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
    pub fn label(mut self, s: impl Into<String>) -> Self {
        self.label = Some(s.into());
        self
    }
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = Some(s.into());
        self
    }
    pub fn on_selected(mut self, cb: impl IntoCallback) -> Self {
        self.on_selected = Some(cb.into_callback());
        self
    }
}

impl IntoWidget for Radio {
    fn into_widget(self) -> AnyWidget {
        component_props(render_radio, self).into_widget()
    }
}

fn render_radio(p: &Radio) -> AnyWidget {
    let c = theme().colors;
    let hovered = create_signal(false);
    let node = create_focus();
    let accent = p.color.unwrap_or(c.primary);
    let t = animated(if p.selected { 1.0 } else { 0.0 }, DUR);
    let hv = if p.disabled { 0.0 } else { animated(if hovered.get() { 1.0 } else { 0.0 }, 0.12) };
    let focused = !p.disabled && node.is_focus_visible();
    let dim = p.size.box_dim();

    let at = |chosen| states(chosen, hovered.get(), focused, p.disabled);
    let (line, line_w) = rest_line();
    let off_line = said(&p.fill, at(false)).unwrap_or(line);
    let accent = said(&p.fill, at(true)).unwrap_or(accent);
    let mut side = side_between(&p.side, at, (off_line, line_w), (accent, line_w), t);
    if p.side.is_none() && p.fill.is_none() {
        side.color = mix(side.color, c.foreground, 0.22 * hv as f32 * (1.0 - t as f32));
    }
    let inner = p.inner_size.unwrap_or(dim * 0.5);
    let dot = Opacity::new(
        t as f32,
        Container::new()
            .decoration(BoxDecoration::new().color(accent).radius(BorderRadius::all(999.0)))
            .width(inner)
            .height(inner),
    );
    let deco = BoxDecoration::new()
        .color(between(&p.background, at, c.background, c.background, t))
        .radius(BorderRadius::all(999.0))
        .border(Border::all(side));
    let mut ring = Container::new()
        .decoration(deco)
        .width(dim)
        .height(dim)
        .alignment(Alignment::CENTER)
        .child(center(dot));
    if focused {
        ring = ring.foreground_decoration(
            BoxDecoration::new().radius(BorderRadius::all(999.0)).border(Border::new(c.ring, 2.0)),
        );
    }
    let ring = halo(ring, &p.overlay, at(p.selected), dim * 0.5);

    let body = labeled(
        ring.into_widget(),
        p.size,
        p.label.clone(),
        p.description.clone(),
        p.disabled,
        p.label_style.as_ref(),
    );
    let out = wire(body, p.disabled, &p.on_selected, hovered, node, p.autofocus);
    crate::widgets::semantics(
        crate::widgets::SemanticsRole::RadioButton,
        p.label.clone().unwrap_or_default(),
        out,
    )
    .checked(p.selected)
    .disabled(p.disabled)
    .into_widget()
}

// ---------------------------------------------------------------------------
// Toggle
// ---------------------------------------------------------------------------

/// The visual style of a [`Toggle`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ToggleVariant {
    /// Transparent until hovered/active (shadcn `default`).
    #[default]
    Default,
    /// Bordered even when inactive (shadcn `outline`).
    Outline,
}

/// A two-state toggle button wrapping any child.
#[derive(Clone, Default)]
pub struct Toggle {
    pressed: bool,
    child: Option<AnyWidget>,
    variant: ToggleVariant,
    size: ToggleSize,
    color: Option<Color>,
    radius: Option<f64>,
    disabled: bool,
    autofocus: bool,
    on_changed: Option<Callback>,
    label: Option<String>,
    style: Option<ButtonStyle>,
}

/// Create a [`Toggle`] around `child`.
pub fn toggle(pressed: bool, child: impl IntoWidget) -> Toggle {
    Toggle { pressed, child: Some(child.into_widget()), ..Default::default() }
}

impl Toggle {
    /// How it looks, a value per state (Flutter `ToggleButtons` / `SegmentedButton.style`): `Selected` is pressed. Used: the
    /// background, the foreground, the text style, the overlay, the side, the shape, the padding, the least and the fixed size.
    pub fn style(mut self, style: ButtonStyle) -> Self {
        self.style = Some(style);
        self
    }
    pub fn variant(mut self, variant: ToggleVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn size(mut self, size: ToggleSize) -> Self {
        self.size = size;
        self
    }
    /// Custom background for the active (pressed) state (defaults to the theme accent).
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
    /// Corner radius override (defaults to the theme radius; a joined
    /// [`ToggleGroup`](super::ToggleGroup) flattens its cells with `0.0`).
    pub fn radius(mut self, radius: f64) -> Self {
        self.radius = Some(radius);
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
    pub fn on_changed(mut self, cb: impl IntoCallback) -> Self {
        self.on_changed = Some(cb.into_callback());
        self
    }
    /// The accessible label announced by screen readers. A Toggle usually wraps a
    /// bare icon, which carries no text, so set this for an operable a11y node.
    pub fn label(mut self, s: impl Into<String>) -> Self {
        self.label = Some(s.into());
        self
    }
}

struct ToggleProps {
    pressed: bool,
    child: AnyWidget,
    variant: ToggleVariant,
    size: ToggleSize,
    color: Option<Color>,
    radius: Option<f64>,
    disabled: bool,
    autofocus: bool,
    on_changed: Option<Callback>,
    label: Option<String>,
    style: Option<ButtonStyle>,
}

impl IntoWidget for Toggle {
    fn into_widget(mut self) -> AnyWidget {
        // Guard: a child-less Toggle (e.g. Toggle::default()) renders an empty box, not a panic.
        let child = self.child.take().unwrap_or_else(|| crate::widgets::SizedBox::shrink().into_widget());
        component_props(
            render_toggle,
            ToggleProps {
                pressed: self.pressed,
                child,
                variant: self.variant,
                size: self.size,
                color: self.color,
                radius: self.radius,
                disabled: self.disabled,
                autofocus: self.autofocus,
                on_changed: self.on_changed,
                label: self.label,
                style: self.style,
            },
        )
        .into_widget()
    }
}

fn render_toggle(p: &ToggleProps) -> AnyWidget {
    let c = theme().colors;
    let hovered = create_signal(false);
    let node = create_focus();
    let t = animated(if p.pressed { 1.0 } else { 0.0 }, DUR);
    let hv = if p.disabled { 0.0 } else { animated(if hovered.get() { 1.0 } else { 0.0 }, 0.12) };
    let focused = !p.disabled && node.is_focus_visible();

    // Active = accent fill; inactive fades the accent in on hover.
    let active = p.color.unwrap_or(c.accent);
    let hover_bg = mix(c.background, c.accent, 0.6 * hv as f32);
    let own = p.style.clone().unwrap_or_default();
    let at = |chosen| states(chosen, hovered.get(), focused, p.disabled);
    let now = at(p.pressed);
    let mut bg = between(&own.background_color, at, hover_bg, active, t);
    if let Some(shade) = said(&own.overlay_color, now) {
        bg = over(shade, bg);
    }

    let corners = said(&own.shape, now).map(OutlinedBorder::radius);
    let corners = corners
        .unwrap_or(BorderRadius::all(p.radius.unwrap_or(theme().corner(crate::design::look::Part::Control))));
    let mut deco = BoxDecoration::new().color(bg).radius(corners);
    if focused {
        deco = deco.border(Border::new(c.ring, 2.0));
    } else if let Some(side) = said(&own.side, now) {
        deco = deco.border(Border::all(side));
    } else if p.variant == ToggleVariant::Outline {
        deco = deco.border(Border::new(c.border, theme().border_width));
    }
    // The words and icons inside take what isn't theirs already.
    let ink = said(&own.foreground_color, now);
    let mut words = said(&own.text_style, now).unwrap_or_default();
    words.color = ink.or(words.color);
    let child = if words == TextStyle::default() {
        p.child.clone()
    } else {
        crate::widgets::default_text_style(p.child.clone()).text_style(&words).into_widget()
    };
    // Same height as a Button of this size; at least square (icon cells).
    let m = p.size.metrics();
    let container = Container::new()
        .decoration(deco)
        .padding(said(&own.padding, now).unwrap_or(EdgeInsets::symmetric(m.padding_x, 0.0)))
        .height(said(&own.fixed_size, now).map_or(m.height, |s| s.height))
        .constraints(pebbles_render::BoxConstraints {
            min_width: said(&own.minimum_size, now).map_or(m.height, |s| s.width),
            max_width: f64::INFINITY,
            min_height: 0.0,
            max_height: f64::INFINITY,
        })
        .alignment(Alignment::CENTER)
        .child(center(child));

    let out = wire(container.into_widget(), p.disabled, &p.on_changed, hovered, node, p.autofocus);
    // Expose the toggle button to screen readers with its pressed state — Checkbox /
    // Switch / Radio already emit their own nodes; the plain Toggle previously did not.
    crate::widgets::semantics(crate::widgets::SemanticsRole::Button, p.label.clone().unwrap_or_default(), out)
        .checked(p.pressed)
        .disabled(p.disabled)
        .into_widget()
}

// ---------------------------------------------------------------------------
// RadioGroup
// ---------------------------------------------------------------------------

/// A set of mutually-exclusive [`Radio`]s — shadcn's `RadioGroup`. Self-managing
/// (seed the choice with [`value`](RadioGroup::value)); picking one selects it and
/// reports the chosen index through [`on_changed`](RadioGroup::on_changed).
pub struct RadioGroup {
    options: Vec<String>,
    descriptions: Vec<Option<String>>,
    value: usize,
    orientation: Axis,
    size: ToggleSize,
    color: Option<Color>,
    disabled: bool,
    on_changed: Option<Rc<dyn Fn(usize)>>,
}

/// Create a [`RadioGroup`] over `options`.
pub fn radio_group<I, S>(options: I) -> RadioGroup
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let options: Vec<String> = options.into_iter().map(Into::into).collect();
    let descriptions = vec![None; options.len()];
    RadioGroup {
        options,
        descriptions,
        value: 0,
        orientation: Axis::Vertical,
        size: ToggleSize::default(),
        color: None,
        disabled: false,
        on_changed: None,
    }
}

impl RadioGroup {
    /// The initially-selected index (default `0`).
    pub fn value(mut self, index: usize) -> Self {
        self.value = index;
        self
    }
    /// A muted description under option `index`.
    pub fn description(mut self, index: usize, s: impl Into<String>) -> Self {
        if index < self.descriptions.len() {
            self.descriptions[index] = Some(s.into());
        }
        self
    }
    /// Lay the options out horizontally instead of vertically.
    pub fn orientation(mut self, axis: Axis) -> Self {
        self.orientation = axis;
        self
    }
    pub fn size(mut self, size: ToggleSize) -> Self {
        self.size = size;
        self
    }
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Called with the chosen index when the selection changes.
    pub fn on_changed(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_changed = Some(Rc::new(f));
        self
    }
}

struct RadioGroupProps {
    options: Vec<String>,
    descriptions: Vec<Option<String>>,
    value: usize,
    orientation: Axis,
    size: ToggleSize,
    color: Option<Color>,
    disabled: bool,
    on_changed: Option<Rc<dyn Fn(usize)>>,
}

impl IntoWidget for RadioGroup {
    fn into_widget(self) -> AnyWidget {
        component_props(
            render_radio_group,
            RadioGroupProps {
                options: self.options,
                descriptions: self.descriptions,
                value: self.value,
                orientation: self.orientation,
                size: self.size,
                color: self.color,
                disabled: self.disabled,
                on_changed: self.on_changed,
            },
        )
        .into_widget()
    }
}

fn render_radio_group(p: &RadioGroupProps) -> AnyWidget {
    let selected = create_signal(p.value);
    let cur = selected.get();

    let items: Vec<AnyWidget> = p
        .options
        .iter()
        .enumerate()
        .map(|(i, opt)| {
            let mut r = radio(cur == i).label(opt.clone()).size(p.size).disabled(p.disabled);
            if let Some(c) = p.color {
                r = r.color(c);
            }
            if let Some(Some(d)) = p.descriptions.get(i) {
                r = r.description(d.clone());
            }
            let on = p.on_changed.clone();
            r.on_selected(move || {
                selected.set(i);
                if let Some(cb) = &on {
                    cb(i);
                }
            })
            .into_widget()
        })
        .collect();

    match p.orientation {
        Axis::Vertical => column(items)
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .main_axis_size(MainAxisSize::Min)
            .spacing(12.0)
            .into_widget(),
        Axis::Horizontal => row(items).main_axis_size(MainAxisSize::Min).spacing(20.0).into_widget(),
    }
}
