//! [`Button`] and [`IconButton`] — function components with signal-based hover/press
//! state, the full Flutter event set, an arbitrary child, and per-instance style
//! overrides. The fluent builder *is* the component's props; `into_widget` wraps it
//! with [`component_props`](pebbles_core::component::component_props).

use pebbles_core::IntoCallback;
use std::rc::Rc;

use pebbles_foundation::{Alignment, Color, EdgeInsets, MainAxisSize};
use pebbles_render::{
    Border, BorderRadius, BorderSide, BoxDecoration, BoxShadow, BoxShape, Cursor, IconData,
};

use crate::theme::{ControlMetrics, ControlSize, mix, theme};
use crate::widgets::{
    Align, Container, GestureDetector, Opacity, center, default_text_style, gap_w, row, spinner, text,
};
use pebbles_core::animated;
use pebbles_core::component::{Element, component_props};
use pebbles_core::context::Callback;
use pebbles_core::focus::create_focus;
use pebbles_core::reactive::create_signal;
use pebbles_core::widget::{AnyWidget, IntoWidget};

use super::button_style::{ButtonStyle, Moment, OutlinedBorder};
use crate::components::icon;
use crate::design::look::Part;
use crate::design::widget_state::{WidgetState, WidgetStateProperty, WidgetStates};

/// The visual style of a [`Button`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    #[default]
    Primary,
    Secondary,
    Outline,
    Ghost,
    Destructive,
    Link,
}

/// The size of a [`Button`] / [`IconButton`] — the shared [`ControlSize`]
/// scale (xs / sm / md / lg / custom). At the same size every control has the
/// same height, so text and icon buttons line up.
pub type ButtonSize = ControlSize;

/// A clickable action button.
#[derive(Default)]
pub struct Button {
    label: String,
    leading: Option<IconData>,
    trailing: Option<IconData>,
    content: Option<AnyWidget>,
    variant: ButtonVariant,
    size: ButtonSize,
    color: Option<Color>,
    text_color: Option<Color>,
    radius: Option<f64>,
    padding: Option<EdgeInsets>,
    shadow: Option<BoxShadow>,
    state_fill: Option<(Color, Color)>,
    style: ButtonStyle,
    full_width: bool,
    disabled: bool,
    loading: bool,
    autofocus: bool,
    on_pressed: Option<Callback>,
    on_long_press: Option<Callback>,
    on_double_tap: Option<Callback>,
    on_secondary_tap: Option<Callback>,
    on_tap_down: Option<Callback>,
    on_tap_up: Option<Callback>,
    on_tap_cancel: Option<Callback>,
    on_secondary_tap_down: Option<Callback>,
    on_secondary_tap_up: Option<Callback>,
    on_secondary_tap_cancel: Option<Callback>,
    on_hover_enter: Option<Callback>,
    on_hover_exit: Option<Callback>,
    on_focus_change: Option<Rc<dyn Fn(bool)>>,
    on_highlight_changed: Option<Rc<dyn Fn(bool)>>,
    on_long_press_down: Option<Callback>,
    on_long_press_start: Option<Callback>,
    on_long_press_move: Option<Callback>,
    on_long_press_up: Option<Callback>,
    on_long_press_end: Option<Callback>,
    on_long_press_cancel: Option<Callback>,
    on_tertiary_tap_down: Option<Callback>,
    on_tertiary_tap_up: Option<Callback>,
    on_tertiary_tap_cancel: Option<Callback>,
}

/// Create a [`Button`] with the given text label.
pub fn button(label: impl Into<String>) -> Button {
    Button { label: label.into(), ..Default::default() }
}

impl Button {
    /// Replace the label with an arbitrary child (icon+text, a `Row`, a `Column`, …).
    pub fn child(mut self, child: impl IntoWidget) -> Self {
        self.content = Some(child.into_widget());
        self
    }
    /// An icon before the label.
    pub fn leading(mut self, icon: impl Into<IconData>) -> Self {
        self.leading = Some(icon.into());
        self
    }
    /// An icon after the label.
    pub fn trailing(mut self, icon: impl Into<IconData>) -> Self {
        self.trailing = Some(icon.into());
        self
    }
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
    pub fn text_color(mut self, color: Color) -> Self {
        self.text_color = Some(color);
        self
    }
    pub fn radius(mut self, radius: f64) -> Self {
        self.radius = Some(radius);
        self
    }
    pub fn padding(mut self, padding: EdgeInsets) -> Self {
        self.padding = Some(padding);
        self
    }
    /// Cast a drop shadow under the button (elevation).
    pub fn shadow(mut self, shadow: BoxShadow) -> Self {
        self.shadow = Some(shadow);
        self
    }
    /// Ghost / Link only: the fill shown on hover and on press, replacing the theme accent. Each is
    /// used with its own alpha (a translucent foreground tint reads the same over any backdrop).
    pub fn state_fill(mut self, hover: Color, pressed: Color) -> Self {
        self.state_fill = Some((hover, pressed));
        self
    }
    /// The look as Flutter's [`ButtonStyle`], over the variant, the size and the setters above.
    pub fn style(mut self, style: ButtonStyle) -> Self {
        self.style = style;
        self
    }
    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Show a spinner and disable interaction while an async action runs.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }
    /// Grab keyboard focus on mount.
    pub fn autofocus(mut self) -> Self {
        self.autofocus = true;
        self
    }
    /// Called with `true`/`false` when the button gains/loses focus.
    pub fn on_focus_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_focus_change = Some(Rc::new(f));
        self
    }
    /// Primary tap (Flutter's `onPressed`).
    pub fn on_pressed(mut self, cb: impl IntoCallback) -> Self {
        self.on_pressed = Some(cb.into_callback());
        self
    }
    /// Alias for [`Button::on_pressed`].
    pub fn on_click(self, cb: impl IntoCallback) -> Self {
        self.on_pressed(cb)
    }
    pub fn on_long_press(mut self, cb: impl IntoCallback) -> Self {
        self.on_long_press = Some(cb.into_callback());
        self
    }
    pub fn on_double_tap(mut self, cb: impl IntoCallback) -> Self {
        self.on_double_tap = Some(cb.into_callback());
        self
    }
    pub fn on_secondary_tap(mut self, cb: impl IntoCallback) -> Self {
        self.on_secondary_tap = Some(cb.into_callback());
        self
    }
    /// Attach a right-click action (the developer's own menu or anything else).
    /// By default a button CONSUMES right-clicks silently — the global context
    /// menu never opens over it — set this to opt in.
    pub fn context_menu(mut self, cb: impl IntoCallback) -> Self {
        self.on_secondary_tap = Some(cb.into_callback());
        self
    }
    pub fn on_tap_down(mut self, cb: impl IntoCallback) -> Self {
        self.on_tap_down = Some(cb.into_callback());
        self
    }
    pub fn on_tap_up(mut self, cb: impl IntoCallback) -> Self {
        self.on_tap_up = Some(cb.into_callback());
        self
    }
    /// Press began but ended without a tap (released off / dragged away).
    pub fn on_tap_cancel(mut self, cb: impl IntoCallback) -> Self {
        self.on_tap_cancel = Some(cb.into_callback());
        self
    }
    pub fn on_secondary_tap_down(mut self, cb: impl IntoCallback) -> Self {
        self.on_secondary_tap_down = Some(cb.into_callback());
        self
    }
    pub fn on_secondary_tap_up(mut self, cb: impl IntoCallback) -> Self {
        self.on_secondary_tap_up = Some(cb.into_callback());
        self
    }
    pub fn on_secondary_tap_cancel(mut self, cb: impl IntoCallback) -> Self {
        self.on_secondary_tap_cancel = Some(cb.into_callback());
        self
    }
    /// Called with the pressed (highlight) state as it changes.
    pub fn on_highlight_changed(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_highlight_changed = Some(Rc::new(f));
        self
    }
    // ----- long-press lifecycle -----
    pub fn on_long_press_down(mut self, cb: impl IntoCallback) -> Self {
        self.on_long_press_down = Some(cb.into_callback());
        self
    }
    pub fn on_long_press_start(mut self, cb: impl IntoCallback) -> Self {
        self.on_long_press_start = Some(cb.into_callback());
        self
    }
    pub fn on_long_press_move(mut self, cb: impl IntoCallback) -> Self {
        self.on_long_press_move = Some(cb.into_callback());
        self
    }
    pub fn on_long_press_up(mut self, cb: impl IntoCallback) -> Self {
        self.on_long_press_up = Some(cb.into_callback());
        self
    }
    pub fn on_long_press_end(mut self, cb: impl IntoCallback) -> Self {
        self.on_long_press_end = Some(cb.into_callback());
        self
    }
    pub fn on_long_press_cancel(mut self, cb: impl IntoCallback) -> Self {
        self.on_long_press_cancel = Some(cb.into_callback());
        self
    }
    // ----- tertiary (middle) button -----
    pub fn on_tertiary_tap_down(mut self, cb: impl IntoCallback) -> Self {
        self.on_tertiary_tap_down = Some(cb.into_callback());
        self
    }
    pub fn on_tertiary_tap_up(mut self, cb: impl IntoCallback) -> Self {
        self.on_tertiary_tap_up = Some(cb.into_callback());
        self
    }
    pub fn on_tertiary_tap_cancel(mut self, cb: impl IntoCallback) -> Self {
        self.on_tertiary_tap_cancel = Some(cb.into_callback());
        self
    }
    pub fn on_hover_enter(mut self, cb: impl IntoCallback) -> Self {
        self.on_hover_enter = Some(cb.into_callback());
        self
    }
    pub fn on_hover_exit(mut self, cb: impl IntoCallback) -> Self {
        self.on_hover_exit = Some(cb.into_callback());
        self
    }

    fn resolved_colors(&self) -> (Option<Color>, Color, bool) {
        let c = theme().colors;
        let (bg, fg, border) = match self.variant {
            ButtonVariant::Primary => (Some(c.primary), c.primary_foreground, false),
            ButtonVariant::Secondary => (Some(c.secondary), c.secondary_foreground, false),
            ButtonVariant::Outline => (Some(c.background), c.foreground, true),
            ButtonVariant::Ghost => (None, c.foreground, false),
            ButtonVariant::Destructive => (Some(c.destructive), c.destructive_foreground, false),
            ButtonVariant::Link => (None, c.primary, false),
        };
        (self.color.or(bg), self.text_color.unwrap_or(fg), border)
    }

    fn metrics(&self) -> ControlMetrics {
        self.size.metrics()
    }

    /// Horizontal padding from the size scale; the height is fixed by the size
    /// (the label is centered vertically), so no vertical padding is needed.
    fn resolved_padding(&self) -> EdgeInsets {
        if let Some(p) = self.padding {
            return p;
        }
        EdgeInsets::symmetric(self.metrics().padding_x, 0.0)
    }

    fn font_size(&self) -> f32 {
        self.metrics().font
    }
}

impl IntoWidget for Button {
    fn into_widget(self) -> AnyWidget {
        Box::new(component_props(render_button, self))
    }
}

/// Resolve the background for the current interaction state, blended continuously
/// by the animated hover (`hv`) and press (`pr`) factors (each `0.0..=1.0`).
fn interactive_bg(
    variant: ButtonVariant,
    base_bg: Option<Color>,
    override_color: bool,
    state_fill: Option<(Color, Color)>,
    hv: f64,
    pr: f64,
) -> Option<Color> {
    let c = theme().colors;
    let filled = override_color
        || matches!(variant, ButtonVariant::Primary | ButtonVariant::Secondary | ButtonVariant::Destructive);
    if filled {
        let base = base_bg.unwrap_or(c.primary);
        let hover_c = mix(base, c.background, 0.14);
        let press_c = mix(base, c.foreground, 0.16);
        let cur = mix(base, hover_c, hv as f32);
        Some(mix(cur, press_c, pr as f32))
    } else if matches!(variant, ButtonVariant::Outline) {
        let base = base_bg.unwrap_or(c.background);
        let acc = mix(c.accent, c.foreground, 0.10 * pr as f32);
        Some(mix(base, acc, hv.max(pr) as f32))
    } else {
        // Ghost / Link: fade the accent's opacity in from fully transparent.
        let level = hv.max(pr);
        if level < 0.004 {
            None
        } else {
            // The target keeps its own alpha: the fade scales it, it never replaces it.
            let acc = match state_fill {
                Some((h, p)) => mix(h, p, pr as f32),
                None => mix(c.accent, c.foreground, 0.10 * pr as f32),
            };
            let [r, g, b, a] = acc.components;
            Some(Color::new([r, g, b, a * level as f32]))
        }
    }
}

/// Material 3's buttons as Flutter has them (filled, tonal, outlined, text), under the developer's own style;
/// `None` in the other looks. `bg` and `fg` are the button's own colours, `own_*` what the developer set by hand.
fn material_style(
    variant: ButtonVariant,
    bg: Option<Color>,
    fg: Color,
    own_shades: bool,
    own_corners: bool,
) -> Option<ButtonStyle> {
    let th = theme();
    if !th.m3() {
        return None;
    }
    let c = th.colors;
    let off = |a: f32| c.foreground.with_alpha(a);
    let filled =
        matches!(variant, ButtonVariant::Primary | ButtonVariant::Secondary | ButtonVariant::Destructive);
    // An outlined button's text is in the primary colour, like a text button's; one given a colour keeps it.
    let fg = if filled || fg != c.foreground { fg } else { c.primary };
    let veil = |a: f32| fg.with_alpha(a);
    let mut s = ButtonStyle::new()
        .foreground_color(WidgetStateProperty::all(fg).when(WidgetState::Disabled, off(0.38)))
        .elevation(if filled {
            WidgetStateProperty::all(0.0).when(WidgetState::Hovered, 1.0).when(WidgetState::Pressed, 0.0)
        } else {
            WidgetStateProperty::all(0.0)
        });
    if !own_corners && th.corner(Part::Control) > 100.0 {
        s = s.shape(OutlinedBorder::Stadium);
    }
    if !own_shades {
        s = s.overlay_color(
            WidgetStateProperty::new()
                .when(WidgetState::Focused, veil(0.1))
                .when(WidgetState::Hovered, veil(0.08))
                .when(WidgetState::Pressed, veil(0.1)),
        );
    }
    let rest = if filled { bg.unwrap_or(c.primary) } else { Color::TRANSPARENT };
    if filled {
        s = s.background_color(WidgetStateProperty::all(rest).when(WidgetState::Disabled, off(0.12)));
    } else if variant == ButtonVariant::Outline {
        // The page shows through, unless the button has a fill of its own.
        let rest = bg.filter(|b| *b != c.background).unwrap_or(rest);
        let line = BorderSide::new(c.input, th.border_width);
        s = s.background_color(rest).side(
            WidgetStateProperty::all(line)
                .when(WidgetState::Disabled, BorderSide::new(off(0.12), th.border_width)),
        );
    }
    Some(s)
}

/// Where a button is between its states.
pub(super) fn moment(hover: f64, press: f64, focused: bool, disabled: bool) -> Moment {
    let states = WidgetStates::NONE.with(WidgetState::Focused, focused).with(WidgetState::Disabled, disabled);
    Moment { hover, press, states }
}

/// A button's outline: its corners, or a circle.
#[derive(Clone, Copy)]
pub(super) struct Outline(BorderRadius, BoxShape);

impl Outline {
    /// The style's shape, else `own` corners.
    pub(super) fn of(shape: Option<OutlinedBorder>, own: BorderRadius) -> Self {
        match shape {
            None => Self(own, BoxShape::Rectangle),
            Some(OutlinedBorder::RoundedRectangle(r)) => Self(r, BoxShape::Rectangle),
            Some(OutlinedBorder::Stadium) => Self(BorderRadius::all(9999.0), BoxShape::Rectangle),
            Some(OutlinedBorder::Circle) => Self(BorderRadius::ZERO, BoxShape::Circle),
        }
    }
    pub(super) fn on(self, d: BoxDecoration) -> BoxDecoration {
        d.radius(self.0).shape(self.1)
    }
}

/// The line around a button now: the style's, else `own`.
pub(super) fn side_now(st: &ButtonStyle, now: &Moment, own: Option<BorderSide>) -> Option<BorderSide> {
    if st.side.is_none() {
        return own;
    }
    let side = now.mixed(&st.side, own.unwrap_or(BorderSide::NONE), |a, b, t| BorderSide::lerp(*a, *b, t));
    (side.drawn() > 0.0).then_some(side)
}

/// A button that is off: as its style says, else dimmed as a whole.
pub(super) fn dimmed(st: &ButtonStyle, now: &Moment, body: Container) -> AnyWidget {
    let cursor = now.pick(&st.mouse_cursor).unwrap_or(Cursor::NotAllowed);
    let gesture = if st.has_disabled_look() {
        GestureDetector::new(body)
    } else {
        GestureDetector::new(Opacity::new(0.55, body))
    };
    gesture.cursor(cursor).into_widget()
}

/// The [`Button`] component.
fn render_button(b: &Button) -> Element {
    let hovered = create_signal(false);
    let pressed = create_signal(false);
    let node = create_focus();
    let th = theme();
    let (base_bg, fg, border) = b.resolved_colors();
    let inert = b.disabled || b.loading;
    let material = material_style(b.variant, base_bg, fg, b.state_fill.is_some(), b.radius.is_some());
    let st = &material.map_or_else(|| b.style.clone(), |m| b.style.clone().merge(&m));
    let (hover_secs, press_secs) = st.animation_duration.map_or((0.12, 0.07), |s| (s, s));
    let hv = if inert { 0.0 } else { animated(if hovered.get() { 1.0 } else { 0.0 }, hover_secs) };
    let pr = if inert { 0.0 } else { animated(if pressed.get() { 1.0 } else { 0.0 }, press_secs) };
    let focused = !inert && node.is_focus_visible();
    let now = moment(hv, pr, focused, b.disabled);
    let bg = st.fill(
        &now,
        base_bg,
        interactive_bg(b.variant, base_bg, b.color.is_some(), b.state_fill, hv, pr),
        |c| interactive_bg(b.variant, Some(c), true, None, hv, pr),
    );
    let fg = now.color(&st.foreground_color, fg);
    let icon_fg = now.color(&st.icon_color, fg);
    let text_style = now.pick(&st.text_style).unwrap_or_default();

    let content: AnyWidget = match b.content.clone() {
        // Its own child takes the style's text, as in Flutter.
        Some(child) if st.text_style.is_some() || st.foreground_color.is_some() => {
            default_text_style(child).text_style(&text_style).color(fg).into_widget()
        }
        Some(child) => child,
        None => {
            let label =
                text(b.label.clone()).size(b.font_size()).weight(500.0).text_style(&text_style).color(fg);
            if b.leading.is_none() && b.trailing.is_none() {
                label.into_widget()
            } else {
                let isz = now.pick(&st.icon_size).unwrap_or(b.metrics().icon);
                let mut kids: Vec<AnyWidget> = Vec::new();
                if let Some(kind) = b.leading {
                    kids.push(icon(kind).size(isz).color(icon_fg).into_widget());
                    if !b.label.is_empty() {
                        kids.push(gap_w(8.0).into_widget());
                    }
                }
                kids.push(label.into_widget());
                if let Some(kind) = b.trailing {
                    if !b.label.is_empty() {
                        kids.push(gap_w(8.0).into_widget());
                    }
                    kids.push(icon(kind).size(isz).color(icon_fg).into_widget());
                }
                row(kids).main_axis_size(MainAxisSize::Min).into_widget()
            }
        }
    };
    // While loading, prepend a spinner (keeps the label so the button doesn't jump).
    let content: AnyWidget = if b.loading {
        let sp = spinner(b.metrics().icon).color(fg);
        row(pebbles_core::children![sp, gap_w(8.0), content]).main_axis_size(MainAxisSize::Min).into_widget()
    } else {
        content
    };
    // Center the label/icon within the button. `full_width` fills the parent and
    // centers; otherwise the button shrink-wraps to its content BUT still centers it
    // when a parent stretches the button wider/taller than the content (e.g. a button
    // in a `CrossAxisAlignment::Stretch` column). `width_factor`/`height_factor` = 1.0
    // keep the shrink-wrap; the centering only bites once the box is forced larger.
    let inner: AnyWidget = if b.full_width {
        center(content).into_widget()
    } else {
        let at = st.alignment.unwrap_or(Alignment::CENTER);
        Align::new(at, content).width_factor(1.0).height_factor(1.0).into_widget()
    };

    let outline =
        Outline::of(now.pick(&st.shape), BorderRadius::all(b.radius.unwrap_or(th.corner(Part::Control))));
    let mut decoration = outline.on(BoxDecoration::new());
    if let Some(shadows) = st.shadows(&now) {
        decoration.shadows = shadows;
    } else if let Some(shadow) = b.shadow {
        decoration = decoration.shadow(shadow);
    }
    if let Some(bg) = bg {
        decoration = decoration.color(bg);
    }
    // The input border (shadcn's `border-input`): the hairline `border` all but vanishes on a dark panel.
    if let Some(side) = side_now(st, &now, border.then(|| BorderSide::new(th.colors.input, th.border_width)))
    {
        decoration = decoration.border(Border::all(side));
    }
    // Focus ring: a foreground decoration, so a border that takes layout space never moves the label on focus.
    let ring = focused.then(|| outline.on(BoxDecoration::new()).border(Border::new(th.colors.ring, 2.0)));
    // The button shrink-wraps its content (+ padding) — shadcn-style. `full_width`
    // opts into filling the parent (handled above via `center`).
    // Uniform height: every button of a size is exactly `metrics.height` tall
    // (a custom `.padding(..)` or `.child(..)` keeps it as a minimum instead,
    // so bigger content still fits).
    let m = b.metrics();
    let mut container = Container::new()
        .decoration(decoration)
        .padding(now.pick(&st.padding).unwrap_or_else(|| b.resolved_padding()))
        .child(inner);
    if let Some(ring) = ring {
        container = container.foreground_decoration(ring);
    }
    if let Some(c) = st.constraints(&now, m.height) {
        container = container.constraints(c);
    } else if b.padding.is_none() && st.padding.is_none() && b.content.is_none() {
        container = container.height(m.height);
    } else {
        container = container.constraints(pebbles_render::BoxConstraints {
            min_width: 0.0,
            max_width: f64::INFINITY,
            min_height: m.height,
            max_height: f64::INFINITY,
        });
    }

    // Accessibility wrapper — applied at every exit so disabled/loading buttons are
    // announced too (with their disabled state).
    let a11y = |w: AnyWidget, disabled: bool| {
        crate::widgets::semantics(crate::widgets::SemanticsRole::Button, b.label.clone(), w)
            .disabled(disabled)
            .into_widget()
    };
    if b.disabled {
        return a11y(dimmed(st, &now, container), true);
    }
    if b.loading {
        return a11y(GestureDetector::new(container).cursor(Cursor::Default).into_widget(), true);
    }

    // Register keyboard activation (Enter/Space), focus-change, and autofocus.
    let activation: Rc<dyn Fn()> = match &b.on_pressed {
        Some(Callback::Plain(f)) => f.clone(),
        _ => Rc::new(|| {}),
    };
    node.register(activation, b.on_focus_change.clone(), b.autofocus);

    // onHighlightChanged: fire on pressed transitions.
    let hi_down = b.on_highlight_changed.clone();
    let hi_up = b.on_highlight_changed.clone();
    let hi_exit = b.on_highlight_changed.clone();

    let mut gesture = GestureDetector::new(container)
        .cursor(now.pick(&st.mouse_cursor).unwrap_or_else(crate::design::theme::action_cursor))
        .on_hover_enter(move || hovered.set(true))
        .on_hover_exit(move || {
            if pressed.peek()
                && let Some(h) = &hi_exit
            {
                h(false);
            }
            hovered.set(false);
            pressed.set(false);
        })
        .on_pointer_down(move || {
            pressed.set(true);
            node.request_focus(); // clicking focuses, like Flutter
            if let Some(h) = &hi_down {
                h(true);
            }
        })
        .on_pointer_up(move || {
            pressed.set(false);
            if let Some(h) = &hi_up {
                h(false);
            }
        });

    for (slot, cb) in [
        (0, &b.on_pressed),
        (1, &b.on_long_press),
        (2, &b.on_double_tap),
        (3, &b.on_secondary_tap),
        (4, &b.on_tap_down),
        (5, &b.on_tap_up),
        (6, &b.on_hover_enter),
        (7, &b.on_hover_exit),
    ] {
        if let Some(cb) = cb.clone() {
            gesture = match slot {
                0 => gesture.on_tap(cb),
                1 => gesture.on_long_press(cb),
                2 => gesture.on_double_tap(cb),
                3 => gesture.on_secondary_tap(cb),
                4 => gesture.on_pointer_down(cb),
                5 => gesture.on_pointer_up(cb),
                6 => gesture.on_hover_enter(cb),
                _ => gesture.on_hover_exit(cb),
            };
        }
    }
    // Interactive controls consume right-clicks by default: the global context
    // menu never opens over a button unless the developer attached a handler
    // (`.context_menu(..)` / `.on_secondary_tap(..)`).
    if b.on_secondary_tap.is_none() {
        gesture = gesture.on_secondary_tap(|| {});
    }
    if let Some(cb) = b.on_tap_cancel.clone() {
        gesture = gesture.on_tap_cancel(cb);
    }
    if let Some(cb) = b.on_secondary_tap_down.clone() {
        gesture = gesture.on_secondary_tap_down(cb);
    }
    if let Some(cb) = b.on_secondary_tap_up.clone() {
        gesture = gesture.on_secondary_tap_up(cb);
    }
    if let Some(cb) = b.on_secondary_tap_cancel.clone() {
        gesture = gesture.on_secondary_tap_cancel(cb);
    }
    if let Some(cb) = b.on_long_press_down.clone() {
        gesture = gesture.on_long_press_down(cb);
    }
    if let Some(cb) = b.on_long_press_start.clone() {
        gesture = gesture.on_long_press_start(cb);
    }
    if let Some(cb) = b.on_long_press_move.clone() {
        gesture = gesture.on_long_press_move(cb);
    }
    if let Some(cb) = b.on_long_press_up.clone() {
        gesture = gesture.on_long_press_up(cb);
    }
    if let Some(cb) = b.on_long_press_end.clone() {
        gesture = gesture.on_long_press_end(cb);
    }
    if let Some(cb) = b.on_long_press_cancel.clone() {
        gesture = gesture.on_long_press_cancel(cb);
    }
    if let Some(cb) = b.on_tertiary_tap_down.clone() {
        gesture = gesture.on_tertiary_tap_down(cb);
    }
    if let Some(cb) = b.on_tertiary_tap_up.clone() {
        gesture = gesture.on_tertiary_tap_up(cb);
    }
    if let Some(cb) = b.on_tertiary_tap_cancel.clone() {
        gesture = gesture.on_tertiary_tap_cancel(cb);
    }
    // Accessibility: expose the button (its label + disabled state) to screen readers.
    a11y(gesture.into_widget(), inert)
}

/// A square icon-only button with hover + pressed feedback. At a given
/// [`ControlSize`] it is `height × height` — the same height as a text
/// [`Button`] of that size.
pub struct IconButton {
    kind: IconData,
    size: ControlSize,
    icon_size: Option<f64>,
    padding: Option<f64>,
    variant: ButtonVariant,
    style: ButtonStyle,
    on_pressed: Option<Callback>,
    disabled: bool,
    label: String,
}

/// Create an [`IconButton`] for the given icon.
pub fn icon_button(kind: impl Into<IconData>) -> IconButton {
    IconButton {
        kind: kind.into(),
        size: ControlSize::Md,
        icon_size: None,
        padding: None,
        variant: ButtonVariant::Ghost,
        style: ButtonStyle::new(),
        on_pressed: None,
        disabled: false,
        label: String::new(),
    }
}

impl IconButton {
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }
    /// The look as Flutter's [`ButtonStyle`], over the variant and the size.
    pub fn style(mut self, style: ButtonStyle) -> Self {
        self.style = style;
        self
    }
    /// The control size (same scale as [`Button::size`]); the button is a
    /// `height`-square with the size's icon centered.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }
    /// Override just the glyph size (the box stays the size's square, growing
    /// only if the glyph would not fit).
    pub fn icon_size(mut self, icon_size: f64) -> Self {
        self.icon_size = Some(icon_size);
        self
    }
    /// Shrink-wrap the icon with this inset on every side instead of the size's
    /// square box. Compact hosts (a chip's ✕) use this.
    pub fn padding(mut self, padding: f64) -> Self {
        self.padding = Some(padding);
        self
    }
    pub fn on_pressed(mut self, cb: impl IntoCallback) -> Self {
        self.on_pressed = Some(cb.into_callback());
        self
    }
    pub fn on_click(self, cb: impl IntoCallback) -> Self {
        self.on_pressed(cb)
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// The accessible label announced to screen readers. An icon-only button has no
    /// visible text, so set this to describe the action (e.g. "Delete", "Close").
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
}

impl IntoWidget for IconButton {
    fn into_widget(self) -> AnyWidget {
        Box::new(component_props(render_icon_button, self))
    }
}

fn render_icon_button(b: &IconButton) -> Element {
    let hovered = create_signal(false);
    let pressed = create_signal(false);
    let node = create_focus();
    let th = theme();
    // The icon takes the variant's on-color, like a labelled button's text.
    let (base_bg, fg, border) = match b.variant {
        ButtonVariant::Primary => (Some(th.colors.primary), th.colors.primary_foreground, false),
        ButtonVariant::Secondary => (Some(th.colors.secondary), th.colors.secondary_foreground, false),
        ButtonVariant::Outline => (Some(th.colors.background), th.colors.foreground, true),
        ButtonVariant::Destructive => (Some(th.colors.destructive), th.colors.destructive_foreground, false),
        _ if th.m3() => (None, th.colors.muted_foreground, false),
        _ => (None, th.colors.foreground, false),
    };
    let material = material_style(b.variant, base_bg, fg, false, false);
    let st = &material.map_or_else(|| b.style.clone(), |m| b.style.clone().merge(&m));
    let (hover_secs, press_secs) = st.animation_duration.map_or((0.12, 0.07), |s| (s, s));
    let hv = if b.disabled { 0.0 } else { animated(if hovered.get() { 1.0 } else { 0.0 }, hover_secs) };
    let pr = if b.disabled { 0.0 } else { animated(if pressed.get() { 1.0 } else { 0.0 }, press_secs) };
    let focused = !b.disabled && node.is_focus_visible();
    let now = moment(hv, pr, focused, b.disabled);
    let bg = st.fill(&now, base_bg, interactive_bg(b.variant, base_bg, false, None, hv, pr), |c| {
        interactive_bg(b.variant, Some(c), true, None, hv, pr)
    });
    let fg = now.color(&st.icon_color, now.color(&st.foreground_color, fg));

    let outline = Outline::of(now.pick(&st.shape), BorderRadius::all(th.corner(Part::Control)));
    let mut decoration = outline.on(BoxDecoration::new());
    if let Some(shadows) = st.shadows(&now) {
        decoration.shadows = shadows;
    }
    if let Some(bg) = bg {
        decoration = decoration.color(bg);
    }
    if let Some(side) = side_now(st, &now, border.then(|| BorderSide::new(th.colors.input, 1.0))) {
        decoration = decoration.border(Border::all(side));
    }
    // Focus ring: foreground, so the border's layout space never changes on focus.
    let ring = focused.then(|| outline.on(BoxDecoration::new()).border(Border::new(th.colors.ring, 2.0)));
    let m = b.size.metrics();
    let isz = now.pick(&st.icon_size).or(b.icon_size).unwrap_or(m.icon);
    let glyph = icon(b.kind).size(isz).color(fg);
    let sizes = st.constraints(&now, m.height);
    let mut container = match now.pick(&st.padding).or(b.padding.map(EdgeInsets::all)) {
        Some(pad) => {
            // In a button larger than its icon and padding the icon stays in the middle.
            let glyph = Align::new(st.alignment.unwrap_or(Alignment::CENTER), glyph)
                .width_factor(1.0)
                .height_factor(1.0);
            Container::new().decoration(decoration).padding(pad).child(glyph)
        }
        None if sizes.is_some() => {
            let at = st.alignment.unwrap_or(Alignment::CENTER);
            let glyph = Align::new(at, glyph).width_factor(1.0).height_factor(1.0);
            Container::new().decoration(decoration).child(glyph)
        }
        None => {
            let side = m.height.max(isz);
            Container::new().decoration(decoration).width(side).height(side).child(center(glyph))
        }
    };
    if let Some(c) = sizes {
        container = container.constraints(c);
    }
    if let Some(ring) = ring {
        container = container.foreground_decoration(ring);
    }

    // Accessibility wrapper — applied at every exit so a disabled button is announced
    // too (with its disabled state).
    let a11y = |w: AnyWidget, disabled: bool| {
        crate::widgets::semantics(crate::widgets::SemanticsRole::Button, b.label.clone(), w)
            .disabled(disabled)
            .into_widget()
    };

    if b.disabled {
        return a11y(dimmed(st, &now, container), true);
    }

    // Register keyboard activation (Enter/Space while focused).
    let activation: Rc<dyn Fn()> = match &b.on_pressed {
        Some(Callback::Plain(f)) => f.clone(),
        _ => Rc::new(|| {}),
    };
    node.register(activation, None, false);

    let mut gesture = GestureDetector::new(container)
        .cursor(now.pick(&st.mouse_cursor).unwrap_or_else(crate::design::theme::action_cursor))
        .on_hover_enter(move || hovered.set(true))
        .on_hover_exit(move || {
            hovered.set(false);
            pressed.set(false);
        })
        .on_pointer_down(move || {
            pressed.set(true);
            node.request_focus(); // clicking focuses, like Flutter
        })
        .on_pointer_up(move || pressed.set(false));
    if let Some(cb) = b.on_pressed.clone() {
        gesture = gesture.on_tap(cb);
    }
    // Icon buttons consume right-clicks by default (no global menu over them).
    gesture = gesture.on_secondary_tap(|| {});
    a11y(gesture.into_widget(), false)
}

#[cfg(test)]
mod ghost_fill_tests {
    use super::*;

    #[test]
    fn ghost_state_fill_keeps_its_own_alpha() {
        let (h, p) = (Color::new([0.2, 0.4, 0.6, 0.08]), Color::new([0.2, 0.4, 0.6, 0.14]));
        let a = |hv, pr| {
            interactive_bg(ButtonVariant::Ghost, None, false, Some((h, p)), hv, pr).map(|c| c.components[3])
        };
        assert_eq!(a(0.0, 0.0), None);
        assert!((a(1.0, 0.0).unwrap() - 0.08).abs() < 1e-6, "hover keeps the fill's alpha");
        assert!((a(1.0, 1.0).unwrap() - 0.14).abs() < 1e-6, "pressed uses the pressed fill's alpha");
        assert!((a(0.5, 0.0).unwrap() - 0.04).abs() < 1e-6, "the fade scales the alpha");
        // A translucent theme accent is no longer forced opaque.
        let acc = theme().colors.accent.components[3];
        let g = interactive_bg(ButtonVariant::Ghost, None, false, None, 1.0, 0.0).unwrap().components[3];
        assert!((g - acc).abs() < 1e-6, "accent alpha {acc} kept, got {g}");
    }
}
