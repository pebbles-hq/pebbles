//! [`NumberStepper`] — a number field with Decrease and Increase buttons. Up/Down arrow
//! keys step it, Enter (or the buttons) commits, the bounds are kept, and decimals are
//! rounded to the step's precision so `0.1 + 0.2` never shows as `0.30000000000000004`.
//! Controlled: the number shown comes from `.value`; changes are reported via
//! `.on_changed`.
//!
//! ```ignore
//! number_stepper(qty).label("Quantity").min(0.0).max(10.0).on_changed(move |v| set_qty(v))
//! ```

use std::rc::Rc;

use pebbles_core::keyboard::{KeyInput, Motion};
use pebbles_core::widget::{AnyWidget, IntoWidget};
use pebbles_core::{component_props, create_signal};
use pebbles_foundation::{CrossAxisAlignment, MainAxisSize};
use pebbles_render::{TextStyle, tabler};

use crate::components::{ButtonStyle, ButtonVariant, InputDecoration, InputKind, icon_button, text_field};
use crate::theme::{ControlSize, theme};
use crate::widgets::{column, gap_h, gap_w, row, text};

type ChangeCb = Rc<dyn Fn(f64)>;

/// Build with [`number_stepper`].
pub struct NumberStepper {
    value: f64,
    min: Option<f64>,
    max: Option<f64>,
    step: f64,
    label: String,
    helper: String,
    size: ControlSize,
    disabled: bool,
    decoration: Option<InputDecoration>,
    button_style: Option<ButtonStyle>,
    text_style: Option<TextStyle>,
    label_style: Option<TextStyle>,
    helper_style: Option<TextStyle>,
    field_width: f64,
    on_changed: Option<ChangeCb>,
}

pub fn number_stepper(value: f64) -> NumberStepper {
    NumberStepper {
        value,
        min: None,
        max: None,
        step: 1.0,
        label: String::new(),
        helper: String::new(),
        size: ControlSize::Md,
        disabled: false,
        decoration: None,
        button_style: None,
        text_style: None,
        label_style: None,
        helper_style: None,
        field_width: 84.0,
        on_changed: None,
    }
}

impl NumberStepper {
    pub fn min(mut self, min: f64) -> Self {
        self.min = Some(min);
        self
    }
    pub fn max(mut self, max: f64) -> Self {
        self.max = Some(max);
        self
    }
    /// How much a button or an arrow key adds or takes away (default 1).
    pub fn step(mut self, step: f64) -> Self {
        self.step = if step > 0.0 { step } else { 1.0 };
        self
    }
    /// Shown above, and in the buttons' names ("Decrease quantity").
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
    /// A hint under the field.
    pub fn helper(mut self, helper: impl Into<String>) -> Self {
        self.helper = helper.into();
        self
    }
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }
    /// What surrounds the number, as Flutter's `InputDecoration`.
    pub fn decoration(mut self, value: InputDecoration) -> Self {
        self.decoration = Some(value);
        self
    }
    /// The two buttons, everything per state.
    pub fn button_style(mut self, value: ButtonStyle) -> Self {
        self.button_style = Some(value);
        self
    }
    /// How the number looks; what it does not say stays the theme's.
    pub fn text_style(mut self, value: TextStyle) -> Self {
        self.text_style = Some(value);
        self
    }
    /// How the label looks; what it does not say stays the theme's.
    pub fn label_style(mut self, value: TextStyle) -> Self {
        self.label_style = Some(value);
        self
    }
    /// How the hint looks; what it does not say stays the theme's.
    pub fn helper_style(mut self, value: TextStyle) -> Self {
        self.helper_style = Some(value);
        self
    }
    /// How wide the number's field is (default 84).
    pub fn field_width(mut self, value: f64) -> Self {
        self.field_width = value;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_changed(mut self, f: impl Fn(f64) + 'static) -> Self {
        self.on_changed = Some(Rc::new(f));
        self
    }

    /// `v` clamped to the bounds and rounded to the precision of `step`/`v` (no float drift).
    fn tidy(&self, v: f64) -> f64 {
        let v = v.clamp(self.min.unwrap_or(f64::MIN), self.max.unwrap_or(f64::MAX));
        let places = decimals(self.step).max(decimals(self.min.unwrap_or(0.0))).max(decimals(v)).min(9);
        let k = 10f64.powi(places as i32);
        (v * k).round() / k
    }
}

/// Digits after the decimal point in the shortest form of `x` (0.25 → 2).
fn decimals(x: f64) -> usize {
    let s = format!("{x}");
    s.split_once('.').map_or(0, |(_, f)| f.len())
}

fn fmt(v: f64) -> String {
    format!("{v}")
}

impl IntoWidget for NumberStepper {
    fn into_widget(self) -> AnyWidget {
        component_props(render, self).into_widget()
    }
}

fn render(p: &NumberStepper) -> AnyWidget {
    let c = theme().colors;
    let draft = create_signal(fmt(p.tidy(p.value)));
    let shown = create_signal(p.value);
    // A value changed from outside replaces what is typed; typing alone never does.
    if shown.peek() != p.value {
        shown.set(p.value);
        draft.set(fmt(p.tidy(p.value)));
    }
    let cur = p.tidy(p.value);
    let at_min = p.min.is_some_and(|m| cur <= m);
    let at_max = p.max.is_some_and(|m| cur >= m);
    let step = p.step;
    let (min, max) = (p.min, p.max);
    let tidy = move |v: f64| NumberStepper { min, max, step, ..number_stepper(v) }.tidy(v);

    // Commit `v` (already a number): tidy it, show it, report it.
    let commit: Rc<dyn Fn(f64)> = {
        let cb = p.on_changed.clone();
        Rc::new(move |v: f64| {
            let t = tidy(v);
            draft.set(fmt(t));
            if let Some(cb) = &cb {
                cb(t);
            }
        })
    };
    // What the field currently says, else the last committed number.
    let typed = move || draft.peek().trim().parse::<f64>().unwrap_or(cur);

    let name = if p.label.is_empty() { String::new() } else { format!(" {}", p.label.to_lowercase()) };
    let (c_dec, c_inc, c_enter, c_nav) = (commit.clone(), commit.clone(), commit.clone(), commit.clone());
    let dressed = |b: crate::components::IconButton| match &p.button_style {
        Some(s) => b.style(s.clone()),
        None => b,
    };
    let dec = icon_button(tabler::MINUS)
        .variant(ButtonVariant::Outline)
        .size(p.size)
        .label(format!("Decrease{name}"))
        .disabled(p.disabled || at_min)
        .on_pressed(move || c_dec(typed() - step));
    let inc = icon_button(tabler::PLUS)
        .variant(ButtonVariant::Outline)
        .size(p.size)
        .label(format!("Increase{name}"))
        .disabled(p.disabled || at_max)
        .on_pressed(move || c_inc(typed() + step));
    let field = text_field()
        .kind(InputKind::Number)
        .size(p.size)
        .width(p.field_width)
        .bind(draft)
        .placeholder(if p.label.is_empty() { "Number".to_string() } else { p.label.clone() })
        .disabled(p.disabled)
        .on_editing_complete(move || c_enter(typed()))
        // Up/Down step while the field has focus; every other key edits as usual.
        .on_nav(move |k| match k {
            KeyInput::Move { motion: Motion::Up, .. } => {
                c_nav(typed() + step);
                true
            }
            KeyInput::Move { motion: Motion::Down, .. } => {
                c_nav(typed() - step);
                true
            }
            _ => false,
        });

    let field = match &p.decoration {
        Some(d) => field.decoration(d.clone()),
        None => field,
    };
    let field = match &p.text_style {
        Some(t) => field.text_style(t.clone()),
        None => field,
    };

    let mut col: Vec<AnyWidget> = Vec::new();
    if !p.label.is_empty() {
        col.push(
            text(p.label.clone())
                .size(13.5)
                .weight(500.0)
                .color(c.foreground)
                .styled_as(&p.label_style)
                .into_widget(),
        );
        col.push(gap_h(7.0).into_widget());
    }
    col.push(
        row(vec![
            dressed(dec).into_widget(),
            gap_w(6.0).into_widget(),
            field.into_widget(),
            gap_w(6.0).into_widget(),
            dressed(inc).into_widget(),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .main_axis_size(MainAxisSize::Min)
        .into_widget(),
    );
    if !p.helper.is_empty() {
        col.push(gap_h(6.0).into_widget());
        col.push(
            text(p.helper.clone())
                .size(12.5)
                .color(c.muted_foreground)
                .styled_as(&p.helper_style)
                .into_widget(),
        );
    }
    column(col)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .main_axis_size(MainAxisSize::Min)
        .into_widget()
}
