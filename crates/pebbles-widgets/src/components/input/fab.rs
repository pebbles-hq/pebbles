//! [`Fab`] — a floating action button (Flutter's `FloatingActionButton`). A circular,
//! elevated action button; `.mini(true)` shrinks it and `.label(..)` turns it into an
//! extended pill (icon + text). The canonical placement is the [`Scaffold`]'s `.fab(..)`
//! slot (bottom-right), but it works standalone in any `Stack`.

use std::rc::Rc;

use pebbles_foundation::{Alignment, Color, EdgeInsets, MainAxisSize, Offset};
use pebbles_render::{Border, BorderRadius, BoxDecoration, BoxShadow, IconData};

use super::button::{Outline, dimmed, moment, side_now};
use super::button_style::{ButtonStyle, OutlinedBorder};
use crate::components::icon;
use crate::design::widget_state::{WidgetState, WidgetStateProperty};
use crate::theme::theme;
use crate::widgets::{Align, Container, GestureDetector, center, gap_w, row, text};
use pebbles_core::animated;
use pebbles_core::component::{Element, component_props};
use pebbles_core::context::Callback;
use pebbles_core::focus::create_focus;
use pebbles_core::reactive::create_signal;
use pebbles_core::widget::{AnyWidget, IntoWidget};

/// A floating action button. Built by [`fab`].
#[derive(Clone)]
pub struct Fab {
    icon: IconData,
    label: Option<String>,
    mini: bool,
    color: Option<Color>,
    style: ButtonStyle,
    disabled: bool,
    on_pressed: Option<Callback>,
}

/// A circular floating action button with `icon`. Add [`Fab::on_pressed`]; use
/// [`Fab::label`] for the extended (pill) form and [`Fab::mini`] for the small form.
pub fn fab(icon: impl Into<IconData>) -> Fab {
    Fab {
        icon: icon.into(),
        label: None,
        mini: false,
        color: None,
        style: ButtonStyle::new(),
        disabled: false,
        on_pressed: None,
    }
}

impl Fab {
    /// A trailing label — turns the FAB into an extended pill (icon + text). It also
    /// serves as the FAB's accessible label for screen readers.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// The smaller 40px form (default is the 56px standard FAB).
    pub fn mini(mut self, mini: bool) -> Self {
        self.mini = mini;
        self
    }
    /// Override the background color (default: the theme's primary).
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
    /// The look as Flutter's [`ButtonStyle`], over the size and the colour.
    pub fn style(mut self, style: ButtonStyle) -> Self {
        self.style = style;
        self
    }
    /// Dim the FAB and stop it responding to taps/keyboard (still announced, disabled).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// The tap handler.
    pub fn on_pressed(mut self, cb: impl Fn() + 'static) -> Self {
        self.on_pressed = Some(pebbles_core::action(cb));
        self
    }
}

impl IntoWidget for Fab {
    fn into_widget(self) -> AnyWidget {
        Box::new(component_props(render_fab, self))
    }
}

fn render_fab(f: &Fab) -> Element {
    let node = create_focus();
    let th = theme();
    let c = th.colors;
    let own_shadow = BoxShadow::new(Color::from_rgba8(0, 0, 0, 55), Offset::new(0.0, 5.0), 16.0, -3.0);
    let extended = f.label.is_some();
    let focused = !f.disabled && node.is_focus_visible();
    let material = th.m3().then(|| {
        let veil = |a: f32| c.primary_foreground.with_alpha(a);
        ButtonStyle::new()
            .shape(OutlinedBorder::rounded(if f.mini { 12.0 } else { 16.0 }))
            .elevation(
                WidgetStateProperty::all(6.0).when(WidgetState::Hovered, 8.0).when(WidgetState::Pressed, 6.0),
            )
            .overlay_color(
                WidgetStateProperty::new()
                    .when(WidgetState::Focused, veil(0.1))
                    .when(WidgetState::Hovered, veil(0.08))
                    .when(WidgetState::Pressed, veil(0.1)),
            )
    });
    let st = &material.map_or_else(|| f.style.clone(), |m| f.style.clone().merge(&m));
    let hovered = create_signal(false);
    let pressed = create_signal(false);
    let (hover_secs, press_secs) = st.animation_duration.map_or((0.12, 0.07), |s| (s, s));
    let hv = animated(if hovered.get() && !f.disabled { 1.0 } else { 0.0 }, hover_secs);
    let pr = animated(if pressed.get() && !f.disabled { 1.0 } else { 0.0 }, press_secs);
    let now = moment(hv, pr, focused, f.disabled);
    let own = f.color.unwrap_or(c.primary);
    let bg = st.fill(&now, Some(own), Some(own), Some).unwrap_or(Color::TRANSPARENT);
    let fg = now.color(&st.foreground_color, c.primary_foreground);
    let icon_fg = now.color(&st.icon_color, fg);
    let icon_size = now.pick(&st.icon_size).unwrap_or(if f.mini { 18.0 } else { 22.0 });

    let inner: AnyWidget = match f.label.clone() {
        Some(lbl) => row(vec![
            icon(f.icon).size(icon_size).color(icon_fg).into_widget(),
            gap_w(10.0).into_widget(),
            text(lbl)
                .size(14.0)
                .semibold()
                .text_style(&now.pick(&st.text_style).unwrap_or_default())
                .color(fg)
                .into_widget(),
        ])
        .main_axis_size(MainAxisSize::Min)
        .into_widget(),
        None => icon(f.icon).size(icon_size).color(icon_fg).into_widget(),
    };

    let own_corners = BorderRadius::all(if extended { 16.0 } else { 999.0 });
    let outline = Outline::of(now.pick(&st.shape), own_corners);
    let mut deco = outline.on(BoxDecoration::new()).color(bg);
    deco.shadows = st.shadows(&now).unwrap_or_else(|| vec![own_shadow]);
    if let Some(side) = side_now(st, &now, None) {
        deco = deco.border(Border::all(side));
    }
    // Focus ring: a foreground decoration, so focus never moves the content (PB2).
    let ring = focused.then(|| outline.on(BoxDecoration::new()).border(Border::new(c.ring, 2.0)));
    let own_height = match (f.mini, th.m3()) {
        (true, _) => 40.0,
        (false, true) => 56.0,
        (false, false) => 48.0,
    };
    let sizes = st.constraints(&now, if extended { own_height } else { 0.0 });
    let pad = now.pick(&st.padding);
    let pill = Container::new().decoration(deco);
    let pill = match (sizes, extended) {
        (Some(c), _) => {
            let at = st.alignment.unwrap_or(Alignment::CENTER);
            let inner = Align::new(at, inner).width_factor(1.0).height_factor(1.0);
            let own = if extended { theme().pad(20.0, 0.0) } else { EdgeInsets::all(0.0) };
            pill.constraints(c).padding(pad.unwrap_or(own)).child(inner)
        }
        (None, true) => pill
            .height(own_height)
            .padding(pad.unwrap_or_else(|| theme().pad(20.0, 0.0)))
            .child(center(inner)),
        (None, false) => {
            let d = if f.mini { 40.0 } else { 56.0 };
            pill.width(d).height(d).child(center(inner))
        }
    };
    let pill = match ring {
        Some(r) => pill.foreground_decoration(r),
        None => pill,
    };

    // Accessibility wrapper — applied at every exit so a disabled FAB is announced too
    // (with its disabled state). The visible pill label doubles as the a11y label.
    let label = f.label.clone().unwrap_or_default();
    let a11y = |w: AnyWidget, disabled: bool| {
        crate::widgets::semantics(crate::widgets::SemanticsRole::Button, label.clone(), w)
            .disabled(disabled)
            .into_widget()
    };

    if f.disabled {
        return a11y(dimmed(st, &now, pill), true);
    }

    // Register keyboard activation (Enter/Space while focused).
    let activation: Rc<dyn Fn()> = match &f.on_pressed {
        Some(Callback::Plain(cb)) => cb.clone(),
        _ => Rc::new(|| {}),
    };
    node.register(activation, None, false);

    let mut gesture = GestureDetector::new(pill)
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
    if let Some(cb) = f.on_pressed.clone() {
        gesture = gesture.on_tap(cb);
    }
    a11y(gesture.into_widget(), false)
}
