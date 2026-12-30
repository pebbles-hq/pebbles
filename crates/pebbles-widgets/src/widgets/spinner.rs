//! [`Spinner`] — a circular indeterminate loading indicator. A function component
//! that spins a [`pebbles_render::RenderSpinner`] arc via a looping animation
//! (`create_loop`), so it runs on its own until unmounted. Used by loading buttons,
//! but generally useful anywhere.

use std::f64::consts::TAU;

use pebbles_foundation::Color;
use pebbles_render::{RenderObject, RenderSpinner};

use crate::theme::theme;
use pebbles_core::widget::{AnyWidget, IntoWidget, RenderWidget};
use pebbles_core::{component_props, create_loop_while};

// ---------------------------------------------------------------------------
// Low-level render widget.
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct SpinnerView {
    angle: f64,
    color: Color,
    track: Option<Color>,
    stroke_width: Option<f64>,
    diameter: f64,
    value: Option<f64>,
}

impl SpinnerView {
    fn make(&self) -> RenderSpinner {
        let mut r = RenderSpinner::new(self.diameter, self.color);
        r.angle = self.angle;
        r.track = self.track;
        r.value = self.value;
        if let Some(w) = self.stroke_width {
            r.stroke_width = w;
        }
        r
    }
}

pebbles_core::render_widget!(SpinnerView);

impl RenderWidget for SpinnerView {
    fn create_render_object(&self) -> Box<dyn RenderObject> {
        Box::new(self.make())
    }
    fn update_render_object(&self, object: &mut dyn RenderObject) {
        if let Some(r) = object.downcast_mut::<RenderSpinner>() {
            *r = self.make();
        }
    }
}

// ---------------------------------------------------------------------------
// Public component.
// ---------------------------------------------------------------------------

/// A circular loading spinner.
pub struct Spinner {
    diameter: f64,
    color: Option<Color>,
    track: Option<Color>,
    stroke_width: Option<f64>,
    period: f64,
    value: Option<f64>,
}

/// Create a [`Spinner`] of the given diameter.
pub fn spinner(diameter: f64) -> Spinner {
    Spinner { diameter, color: None, track: None, stroke_width: None, period: 0.9, value: None }
}

impl Spinner {
    /// The arc color (defaults to the theme's primary).
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
    /// The full circle behind the arc (Flutter `CircularProgressIndicator.backgroundColor`); none by default.
    pub fn background_color(mut self, color: Color) -> Self {
        self.track = Some(color);
        self
    }
    /// The arc's thickness (default: an eighth of the diameter).
    pub fn stroke_width(mut self, width: f64) -> Self {
        self.stroke_width = Some(width);
        self
    }
    /// A known part instead of turning: the arc from the top covers this share of the circle, `0..=1` (Flutter
    /// `CircularProgressIndicator.value`).
    pub fn value(mut self, value: f64) -> Self {
        self.value = Some(value.clamp(0.0, 1.0));
        self
    }
    /// Seconds per rotation (default `0.9`).
    pub fn period(mut self, period: f64) -> Self {
        self.period = period;
        self
    }
}

struct Props {
    diameter: f64,
    color: Option<Color>,
    track: Option<Color>,
    stroke_width: Option<f64>,
    period: f64,
    value: Option<f64>,
}

impl IntoWidget for Spinner {
    fn into_widget(self) -> AnyWidget {
        component_props(
            render_spinner,
            Props {
                diameter: self.diameter,
                color: self.color,
                track: self.track,
                stroke_width: self.stroke_width,
                period: self.period,
                value: self.value,
            },
        )
        .into_widget()
    }
}

fn render_spinner(p: &Props) -> AnyWidget {
    // A known part doesn't turn: no frames while nothing changes.
    let phase = create_loop_while(p.value.is_none(), p.period);
    let color = p.color.unwrap_or_else(|| theme().colors.primary);
    let view = SpinnerView {
        angle: if p.value.is_none() { phase.get() * TAU } else { 0.0 },
        color,
        track: p.track,
        stroke_width: p.stroke_width,
        diameter: p.diameter,
        value: p.value,
    };
    match p.value {
        Some(v) => crate::widgets::semantics(pebbles_render::SemanticsRole::ProgressBar, "", view)
            .value(format!("{:.0}%", v * 100.0))
            .into_widget(),
        None => view.into_widget(),
    }
}
