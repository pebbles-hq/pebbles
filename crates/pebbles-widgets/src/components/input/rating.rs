//! [`Rating`] — stars. Without `.on_changed` it is a read-only display (half stars
//! allowed, announced as "4.5 out of 5"); with it, an input: click a star, or focus it
//! and use the arrow keys (Left/Down −1, Right/Up +1, Home 0, End max). Controlled:
//! the shown value always comes from `.value`.
//!
//! ```ignore
//! rating(score).max(5).on_changed(move |n| set_score(n))
//! ```

use std::rc::Rc;

use pebbles_foundation::Color;
use pebbles_render::{Border, BorderRadius, BoxDecoration, Cursor, IconData, SemanticsRole, tabler};

use crate::components::icon;
use crate::theme::{ControlSize, theme};
use crate::widgets::{Container, GestureDetector, row, stack};
use pebbles_core::focus::create_focus;
use pebbles_core::keyboard::{KeyInput, Motion};
use pebbles_core::widget::{AnyWidget, IntoWidget};
use pebbles_core::{component_props, create_signal};

/// Stars of a rating. Build with [`rating`].
pub struct Rating {
    value: f64,
    max: usize,
    allow_half: bool,
    size: ControlSize,
    label: String,
    disabled: bool,
    color: Option<Color>,
    empty_color: Option<Color>,
    icon_size: Option<f64>,
    icons: Option<(IconData, IconData)>,
    on_changed: Option<Rc<dyn Fn(usize)>>,
}

/// A [`Rating`] showing `value` (0..=max) out of 5 stars by default.
pub fn rating(value: f64) -> Rating {
    Rating {
        value,
        max: 5,
        allow_half: false,
        size: ControlSize::Md,
        label: String::new(),
        disabled: false,
        color: None,
        empty_color: None,
        icon_size: None,
        icons: None,
        on_changed: None,
    }
}

impl Rating {
    /// How many stars there are (default 5).
    pub fn max(mut self, max: usize) -> Self {
        self.max = max.max(1);
        self
    }
    /// Display only: draw half stars (4.5 lights four and a half).
    pub fn allow_half(mut self, on: bool) -> Self {
        self.allow_half = on;
        self
    }
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }
    /// The accessible name ("Average rating"); an input without one is called "Rating".
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
    /// The lit stars (default: the theme's warning yellow).
    pub fn color(mut self, value: Color) -> Self {
        self.color = Some(value);
        self
    }
    /// The stars that are not lit.
    pub fn empty_color(mut self, value: Color) -> Self {
        self.empty_color = Some(value);
        self
    }
    /// A star's size in px, instead of a control size.
    pub fn icon_size(mut self, value: f64) -> Self {
        self.icon_size = Some(value);
        self
    }
    /// Other signs than stars: the empty one and the lit one (hearts). A half shows a whole one then.
    pub fn icons(mut self, empty: impl Into<IconData>, lit: impl Into<IconData>) -> Self {
        self.icons = Some((empty.into(), lit.into()));
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Makes the rating an input: reports the chosen star count (0 = cleared).
    pub fn on_changed(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_changed = Some(Rc::new(f));
        self
    }
}

impl IntoWidget for Rating {
    fn into_widget(self) -> AnyWidget {
        component_props(render, self).into_widget()
    }
}

fn render(p: &Rating) -> AnyWidget {
    let c = theme().colors;
    let hovered = create_signal(None::<usize>);
    let node = create_focus();
    let input = p.on_changed.is_some() && !p.disabled;
    let max = p.max;
    let px = match p.size {
        ControlSize::Xs => 14.0,
        ControlSize::Sm => 16.0,
        ControlSize::Md => 20.0,
        ControlSize::Lg => 28.0,
        ControlSize::Custom(m) => m.icon,
    };
    let px = p.icon_size.unwrap_or(px);
    let (lit, unlit) = (p.color.unwrap_or(c.warning), p.empty_color.unwrap_or(c.muted_foreground));
    let (outline, filled) = p.icons.unwrap_or((tabler::STAR.into(), tabler::filled::STAR.into()));
    let value = p.value.clamp(0.0, max as f64);

    if input {
        let cb = p.on_changed.clone().unwrap();
        let cur = value.round() as usize;
        node.register(Rc::new(|| {}), None, false);
        node.register_editor(Rc::new(move |k: KeyInput| {
            if let KeyInput::Move { motion, .. } = k {
                let next = match motion {
                    Motion::Left | Motion::Down => Some(cur.saturating_sub(1)),
                    Motion::Right | Motion::Up => Some((cur + 1).min(max)),
                    Motion::LineStart | Motion::DocStart => Some(0),
                    Motion::LineEnd | Motion::DocEnd => Some(max),
                    _ => None,
                };
                if let Some(n) = next.filter(|&n| n != cur) {
                    cb(n);
                }
            }
        }));
    }

    // Hover previews the star under the pointer; the keyboard ring sits on the whole row.
    let shown = if input { hovered.get().map_or(value, |i| (i + 1) as f64) } else { value };
    let half: IconData = if p.icons.is_some() { filled } else { tabler::filled::STAR_HALF.into() };
    let mut stars: Vec<AnyWidget> = Vec::with_capacity(max);
    for i in 0..max {
        let fill = (shown - i as f64).clamp(0.0, 1.0);
        let mut layers: Vec<AnyWidget> = vec![icon(outline).size(px).color(unlit).into_widget()];
        if fill >= 0.75 || (!p.allow_half && fill >= 0.5) {
            layers.push(icon(filled).size(px).color(lit).into_widget());
        } else if p.allow_half && fill >= 0.25 {
            layers.push(icon(half).size(px).color(lit).into_widget());
        }
        let star = stack(layers).into_widget();
        stars.push(if input {
            let (cb, node) = (p.on_changed.clone().unwrap(), node);
            GestureDetector::new(star)
                .cursor(crate::design::theme::action_cursor())
                .on_hover_enter(move || hovered.set(Some(i)))
                .on_hover_exit(move || hovered.set(None))
                .on_tap(move || {
                    node.request_focus();
                    cb(i + 1)
                })
                .into_widget()
        } else {
            star
        });
    }
    // A 2px frame that only shows its ring colour while keyboard focus is on the row.
    let ring =
        if input && node.is_focus_visible() { c.ring } else { pebbles_foundation::palette::TRANSPARENT };
    let mut body = Container::new()
        .padding(pebbles_foundation::EdgeInsets::all(2.0))
        .decoration(BoxDecoration::new().border(Border::new(ring, 2.0)).radius(BorderRadius::all(4.0)))
        .child(row(stars))
        .into_widget();
    if p.disabled {
        body = GestureDetector::new(crate::widgets::Opacity::new(0.55, body))
            .cursor(Cursor::NotAllowed)
            .into_widget();
    }
    let name = if p.label.is_empty() { "Rating".to_string() } else { p.label.clone() };
    let text = if p.allow_half {
        format!("{value} out of {max}")
    } else {
        format!("{} out of {max}", value.round())
    };
    let role = if input { SemanticsRole::Slider } else { SemanticsRole::Image };
    crate::widgets::semantics(role, name, body).value(text).disabled(p.disabled).into_widget()
}
