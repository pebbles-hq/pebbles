//! [`RenderAnimatedSize`] — a box that takes its child's size over time (Flutter's `RenderAnimatedSize`). The widget drives the
//! time; this object notices the new size and holds the old one until the widget's first step, so nothing jumps in between.

use pebbles_foundation::{Alignment, Offset, Rect, Size};

use kurbo::Affine;
use peniko::{Fill, Mix};

use crate::constraints::BoxConstraints;
use crate::object::RenderObject;
use crate::tree::{LayoutCx, PaintCx};

/// Told the size the box had and the size it now goes to.
pub type SizeChange = std::rc::Rc<dyn Fn(Size, Size)>;

pub struct RenderAnimatedSize {
    /// The size on the way; `None`: the child's own.
    pub shown: Option<Size>,
    /// Where the child sits while the box isn't its size.
    pub alignment: Alignment,
    pub on_change: Option<SizeChange>,
    target: Option<Size>,
    last: Size,
    hold: bool,
}

impl RenderAnimatedSize {
    pub fn new(shown: Option<Size>, alignment: Alignment, on_change: Option<SizeChange>) -> Self {
        Self { shown, alignment, on_change, target: None, last: Size::ZERO, hold: false }
    }

    /// The widget's next step.
    pub fn set_shown(&mut self, shown: Option<Size>) {
        if shown.is_some() {
            self.hold = false;
        }
        self.shown = shown;
    }
}

impl RenderObject for RenderAnimatedSize {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let Some(child) = cx.children().first().copied() else { return constraints.constrain(Size::ZERO) };
        let own = cx.layout_child(child, constraints);
        let moved = |a: Size, b: Size| (a.width - b.width).abs() > 0.5 || (a.height - b.height).abs() > 0.5;
        match self.target {
            Some(target) if moved(target, own) => {
                self.target = Some(own);
                self.hold = true;
                if let Some(f) = &self.on_change {
                    f(self.last, own);
                }
            }
            None => self.target = Some(own),
            _ => {}
        }
        let size = if self.hold { self.last } else { self.shown.unwrap_or(own) };
        let size = constraints.constrain(size);
        let at = |outer: f64, inner: f64, a: f64| (outer - inner) * (a + 1.0) / 2.0;
        cx.set_child_offset(
            child,
            Offset::new(
                at(size.width, own.width, self.alignment.x),
                at(size.height, own.height, self.alignment.y),
            ),
        );
        self.last = size;
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        let Some(child) = cx.children().first().copied() else { return };
        let at = offset + cx.child_offset(child);
        if self.shown.is_none() && !self.hold {
            cx.paint_child(child, at);
            return;
        }
        let bounds = Rect::from_origin_size(offset.to_point(), cx.size());
        cx.scene.push_layer(Fill::NonZero, Mix::Normal, 1.0, Affine::IDENTITY, &bounds);
        cx.paint_child_clipped(child, at, bounds);
        cx.scene.pop_layer();
    }

    fn clips_children(&self) -> bool {
        self.shown.is_some() || self.hold
    }

    fn debug_name(&self) -> &'static str {
        "RenderAnimatedSize"
    }
}
