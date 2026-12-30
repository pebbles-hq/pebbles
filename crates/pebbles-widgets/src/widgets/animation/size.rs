//! Sizes that change over time: [`AnimatedSize`] (the box follows its child's size), [`AnimatedFractionallySizedBox`] and
//! [`TweenAnimationBuilder`] (any number, on its way to a new value).

use std::rc::Rc;

use pebbles_foundation::{Alignment, Size};
use pebbles_render::{RenderAnimatedSize, RenderObject, SizeChange};

use crate::widgets::fractionally_sized_box;
use pebbles_core::widget::{AnyWidget, IntoWidget, RenderWidget};
use pebbles_core::{Curve, animate_to_with, animated_with, component_props, create_signal};

/// A box that goes to its child's new size over time instead of jumping (Flutter `AnimatedSize`): a panel whose text gets longer, a
/// card that opens. The child is laid out at its new size at once and cut at the box's edge on the way.
#[derive(Clone)]
pub struct AnimatedSize {
    child: AnyWidget,
    duration: f64,
    curve: Curve,
    alignment: Alignment,
}

/// See [`AnimatedSize`].
///
/// ```ignore
/// animated_size(column(rows)).duration(0.2)
/// ```
pub fn animated_size(child: impl IntoWidget) -> AnimatedSize {
    AnimatedSize {
        child: child.into_widget(),
        duration: 0.25,
        curve: Curve::EaseOutCubic,
        alignment: Alignment::TOP_LEFT,
    }
}

impl AnimatedSize {
    /// Transition duration in seconds (default `0.25`).
    pub fn duration(mut self, secs: f64) -> Self {
        self.duration = secs.max(0.0);
        self
    }
    /// Easing curve.
    pub fn curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }
    /// Which part of the child shows while the box is on its way (default the top left).
    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }
}

impl IntoWidget for AnimatedSize {
    fn into_widget(self) -> AnyWidget {
        component_props(render_animated_size, self).into_widget()
    }
}

#[derive(Clone)]
struct AnimatedSizeView {
    shown: Option<Size>,
    alignment: Alignment,
    on_change: SizeChange,
    child: Option<AnyWidget>,
}

pebbles_core::render_widget!(AnimatedSizeView);

impl RenderWidget for AnimatedSizeView {
    fn create_render_object(&self) -> Box<dyn RenderObject> {
        Box::new(RenderAnimatedSize::new(self.shown, self.alignment, Some(self.on_change.clone())))
    }
    fn update_render_object(&self, object: &mut dyn RenderObject) {
        if let Some(r) = object.downcast_mut::<RenderAnimatedSize>() {
            r.set_shown(self.shown);
            r.alignment = self.alignment;
            r.on_change = Some(self.on_change.clone());
        }
    }
    fn take_children(&mut self) -> Vec<AnyWidget> {
        self.child.take().into_iter().collect()
    }
}

fn render_animated_size(b: &AnimatedSize) -> AnyWidget {
    let from_to = create_signal((Size::ZERO, Size::ZERO));
    let progress = create_signal(1.0_f64);
    let (duration, curve) = (b.duration, b.curve);
    let t = progress.get();
    let (from, to) = from_to.get();
    let mid = |a: f64, b: f64| a + (b - a) * t;
    AnimatedSizeView {
        shown: (t < 1.0).then(|| Size::new(mid(from.width, to.width), mid(from.height, to.height))),
        alignment: b.alignment,
        on_change: Rc::new(move |from, to| {
            from_to.set((from, to));
            progress.set(0.0);
            animate_to_with(progress, 1.0, duration, curve);
        }),
        child: Some(b.child.clone()),
    }
    .into_widget()
}

/// A child that is a share of the space it has, going to a new share over time (Flutter `AnimatedFractionallySizedBox`).
#[derive(Clone)]
pub struct AnimatedFractionallySizedBox {
    width_factor: Option<f64>,
    height_factor: Option<f64>,
    duration: f64,
    curve: Curve,
    child: AnyWidget,
}

/// See [`AnimatedFractionallySizedBox`]; set a factor with `.width_factor(0.5)`, `.height_factor(1.0)`.
pub fn animated_fractionally_sized_box(child: impl IntoWidget) -> AnimatedFractionallySizedBox {
    AnimatedFractionallySizedBox {
        width_factor: None,
        height_factor: None,
        duration: 0.25,
        curve: Curve::EaseOutCubic,
        child: child.into_widget(),
    }
}

impl AnimatedFractionallySizedBox {
    /// The share of the width (`0.5`: half); unset: the child's own.
    pub fn width_factor(mut self, factor: f64) -> Self {
        self.width_factor = Some(factor);
        self
    }
    /// The share of the height.
    pub fn height_factor(mut self, factor: f64) -> Self {
        self.height_factor = Some(factor);
        self
    }
    /// Transition duration in seconds.
    pub fn duration(mut self, secs: f64) -> Self {
        self.duration = secs.max(0.0);
        self
    }
    /// Easing curve.
    pub fn curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }
}

impl IntoWidget for AnimatedFractionallySizedBox {
    fn into_widget(self) -> AnyWidget {
        component_props(render_fraction, self).into_widget()
    }
}

fn render_fraction(b: &AnimatedFractionallySizedBox) -> AnyWidget {
    let width = animated_with(b.width_factor.unwrap_or(1.0), b.duration, b.curve);
    let height = animated_with(b.height_factor.unwrap_or(1.0), b.duration, b.curve);
    let mut out = fractionally_sized_box(b.child.clone());
    if b.width_factor.is_some() {
        out = out.width_factor(width);
    }
    if b.height_factor.is_some() {
        out = out.height_factor(height);
    }
    out.into_widget()
}

/// Builds its content from a number that goes to its new value over time (Flutter `TweenAnimationBuilder`): a counter that counts up, a
/// ring that fills.
pub struct TweenAnimationBuilder {
    target: f64,
    begin: Option<f64>,
    duration: f64,
    curve: Curve,
    builder: Rc<dyn Fn(f64) -> AnyWidget>,
}

/// See [`TweenAnimationBuilder`].
///
/// ```ignore
/// tween_animation_builder(total, |v| text(format!("{v:.0}")))
/// ```
pub fn tween_animation_builder<W: IntoWidget>(
    target: f64,
    builder: impl Fn(f64) -> W + 'static,
) -> TweenAnimationBuilder {
    TweenAnimationBuilder {
        target,
        begin: None,
        duration: 0.25,
        curve: Curve::EaseOutCubic,
        builder: Rc::new(move |v| builder(v).into_widget()),
    }
}

impl TweenAnimationBuilder {
    /// Where the first run starts (default: at the target, so nothing moves at first).
    pub fn begin(mut self, value: f64) -> Self {
        self.begin = Some(value);
        self
    }
    /// Transition duration in seconds.
    pub fn duration(mut self, secs: f64) -> Self {
        self.duration = secs.max(0.0);
        self
    }
    /// Easing curve.
    pub fn curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }
}

impl IntoWidget for TweenAnimationBuilder {
    fn into_widget(self) -> AnyWidget {
        component_props(render_tween, self).into_widget()
    }
}

fn render_tween(b: &TweenAnimationBuilder) -> AnyWidget {
    let value = create_signal(b.begin.unwrap_or(b.target));
    let going_to = create_signal(b.begin.unwrap_or(b.target));
    if going_to.peek() != b.target {
        going_to.set(b.target);
        animate_to_with(value, b.target, b.duration, b.curve);
    }
    (b.builder)(value.get())
}
