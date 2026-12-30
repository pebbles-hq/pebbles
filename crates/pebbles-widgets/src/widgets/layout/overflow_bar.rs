//! [`OverflowBar`] — a row that becomes a column when it doesn't fit.

use pebbles_foundation::{CrossAxisAlignment, MainAxisAlignment};
use pebbles_render::{RenderObject, RenderOverflowBar};

use pebbles_core::widget::{AnyWidget, RenderWidget};

/// Children in a row; when the row is wider than the space, in a column (Flutter `OverflowBar`): the buttons of a dialog on a phone.
#[derive(Clone)]
pub struct OverflowBar {
    children: Vec<AnyWidget>,
    spacing: f64,
    overflow_spacing: f64,
    alignment: Option<MainAxisAlignment>,
    overflow_alignment: CrossAxisAlignment,
}

/// See [`OverflowBar`].
///
/// ```ignore
/// overflow_bar(children![button("Cancel"), button("Save changes")]).spacing(8.0).overflow_spacing(4.0)
/// ```
pub fn overflow_bar(children: impl pebbles_core::IntoChildren) -> OverflowBar {
    OverflowBar {
        children: children.into_children(),
        spacing: 0.0,
        overflow_spacing: 0.0,
        alignment: None,
        overflow_alignment: CrossAxisAlignment::Start,
    }
}

impl OverflowBar {
    /// The gap between two children of the row.
    pub fn spacing(mut self, px: f64) -> Self {
        self.spacing = px;
        self
    }
    /// The gap between two children of the column.
    pub fn overflow_spacing(mut self, px: f64) -> Self {
        self.overflow_spacing = px;
        self
    }
    /// Fill the width and spread the row over it (unset: the bar is as wide as its children).
    pub fn alignment(mut self, alignment: MainAxisAlignment) -> Self {
        self.alignment = Some(alignment);
        self
    }
    /// Where the children of the column sit; `Stretch` makes them as wide as the bar.
    pub fn overflow_alignment(mut self, alignment: CrossAxisAlignment) -> Self {
        self.overflow_alignment = alignment;
        self
    }

    fn make(&self) -> RenderOverflowBar {
        RenderOverflowBar {
            spacing: self.spacing,
            overflow_spacing: self.overflow_spacing,
            alignment: self.alignment,
            overflow_alignment: self.overflow_alignment,
        }
    }
}

pebbles_core::render_widget!(OverflowBar);

impl RenderWidget for OverflowBar {
    fn create_render_object(&self) -> Box<dyn RenderObject> {
        Box::new(self.make())
    }
    fn update_render_object(&self, object: &mut dyn RenderObject) {
        if let Some(r) = object.downcast_mut::<RenderOverflowBar>() {
            *r = self.make();
        }
    }
    fn take_children(&mut self) -> Vec<AnyWidget> {
        std::mem::take(&mut self.children)
    }
}
