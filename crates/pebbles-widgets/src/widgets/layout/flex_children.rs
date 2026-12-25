//! [`Expanded`] and [`Flexible`] — `ParentDataWidget`s that give a `Row`/`Column`
//! child a flex factor, plus [`spacer`], a flexible empty gap.

use crate::widgets::gap_h;
use std::any::Any;

use pebbles_foundation::FlexFit;
use pebbles_render::FlexParentData;

use pebbles_core::widget::{AnyWidget, ParentDataWidget};

/// A flex factor is a non-negative ratio; `0` (and NaN or negative) means inflexible.
fn sanitize_flex(f: f64) -> f64 {
    if f.is_finite() && f > 0.0 { f } else { 0.0 }
}

/// A flex child that fills its share of the main axis (`FlexFit::Tight`).
#[derive(Clone)]
pub struct Expanded {
    flex: f64,
    min_zero: bool,
    child: Option<AnyWidget>,
}

impl Expanded {
    pub fn new(child: impl pebbles_core::IntoWidget) -> Self {
        Expanded { flex: 1.0, min_zero: false, child: Some(child.into_widget()) }
    }
    /// Set the flex factor (default 1; `0` makes the child inflexible, fractions are ratios).
    pub fn flex(mut self, flex: impl Into<f64>) -> Self {
        self.flex = sanitize_flex(flex.into());
        self
    }
    /// CSS `min-width: 0` on the item: it takes exactly its share, even when its content's min-content is wider.
    /// By default (CSS `min-width: auto`) the share never goes below the content's min-content.
    pub fn min_zero(mut self) -> Self {
        self.min_zero = true;
        self
    }
}

pebbles_core::parent_data_widget!(Expanded);

impl ParentDataWidget for Expanded {
    fn take_child(&mut self) -> Option<AnyWidget> {
        self.child.take()
    }
    fn parent_data(&self) -> Box<dyn Any> {
        Box::new(FlexParentData {
            flex: self.flex,
            fit: FlexFit::Tight,
            min_zero: self.min_zero,
            ..Default::default()
        })
    }
}

/// A flex child that may take *up to* its share of the main axis (`FlexFit::Loose`).
#[derive(Clone)]
pub struct Flexible {
    flex: f64,
    fit: FlexFit,
    child: Option<AnyWidget>,
}

impl Flexible {
    pub fn new(child: impl pebbles_core::IntoWidget) -> Self {
        Flexible { flex: 1.0, fit: FlexFit::Loose, child: Some(child.into_widget()) }
    }
    pub fn flex(mut self, flex: impl Into<f64>) -> Self {
        self.flex = sanitize_flex(flex.into());
        self
    }
    /// How the child is sized within its share of the main axis
    /// (`FlexFit::Loose` = up to its share; `FlexFit::Tight` = exactly — the
    /// `Expanded` idiom). Default `Loose`.
    pub fn fit(mut self, fit: FlexFit) -> Self {
        self.fit = fit;
        self
    }
}

pebbles_core::parent_data_widget!(Flexible);

impl ParentDataWidget for Flexible {
    fn take_child(&mut self) -> Option<AnyWidget> {
        self.child.take()
    }
    fn parent_data(&self) -> Box<dyn Any> {
        Box::new(FlexParentData { flex: self.flex, fit: self.fit, ..Default::default() })
    }
}

/// An inflexible `Row`/`Column` child that shrinks like CSS `flex-shrink` when the siblings overflow the
/// main axis (default factor 1): it gives up room in proportion to `factor x its natural size`.
#[derive(Clone)]
pub struct Shrinkable {
    factor: f64,
    child: Option<AnyWidget>,
}

impl Shrinkable {
    pub fn new(child: impl pebbles_core::IntoWidget) -> Self {
        Shrinkable { factor: 1.0, child: Some(child.into_widget()) }
    }
    /// The CSS `flex-shrink` factor (`0` = never shrinks).
    pub fn factor(mut self, factor: f64) -> Self {
        self.factor = factor.max(0.0);
        self
    }
}

pebbles_core::parent_data_widget!(Shrinkable);

impl ParentDataWidget for Shrinkable {
    fn take_child(&mut self) -> Option<AnyWidget> {
        self.child.take()
    }
    fn parent_data(&self) -> Box<dyn Any> {
        Box::new(FlexParentData { shrink: self.factor, ..Default::default() })
    }
}

/// Let `child` shrink (CSS `flex-shrink: 1`) when its row/column overflows.
pub fn shrinkable(child: impl pebbles_core::IntoWidget) -> Shrinkable {
    Shrinkable::new(child)
}

/// A flexible empty gap that pushes siblings apart in a `Row`/`Column`.
pub fn spacer() -> Expanded {
    Expanded::new(gap_h(0.0))
}

// ---------------------------------------------------------------------------
// Lowercase constructor fns (D10)
// ---------------------------------------------------------------------------

/// Make `child` fill the remaining main-axis space of its row/column.
pub fn expanded(child: impl pebbles_core::IntoWidget) -> Expanded {
    Expanded::new(child)
}

/// Let `child` share remaining space by its `.flex(..)` factor without forcing
/// it to fill.
pub fn flexible(child: impl pebbles_core::IntoWidget) -> Flexible {
    Flexible::new(child)
}
