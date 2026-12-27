//! Compositing effects: [`RenderOpacity`] and [`RenderClipRRect`]. Both wrap a
//! single child and push a layer around it.

use kurbo::Affine;
use pebbles_foundation::{Offset, Rect, Size};
use peniko::{Fill, Mix};

use crate::constraints::BoxConstraints;
use crate::corner::{CornerShape, ShapedRect};
use crate::decoration::BorderRadius;
use crate::object::RenderObject;
use crate::tree::{LayoutCx, PaintCx};

fn layout_single_child(cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
    match cx.children().first().copied() {
        Some(child) => {
            let size = cx.layout_child(child, constraints);
            cx.set_child_offset(child, Offset::ZERO);
            size
        }
        None => constraints.constrain(Size::ZERO),
    }
}

// ---------------------------------------------------------------------------
// RenderOpacity
// ---------------------------------------------------------------------------

/// Applies a uniform alpha to its child subtree via a compositing layer.
pub struct RenderOpacity {
    pub opacity: f32,
}

impl RenderOpacity {
    pub fn new(opacity: f32) -> Self {
        RenderOpacity { opacity }
    }
}

impl RenderObject for RenderOpacity {
    /// A single-child wrapper: its intrinsic extent is its child's (so IntrinsicHeight and
    /// stretched rows can measure through it).
    fn intrinsic(
        &self,
        cx: &mut crate::tree::IntrinsicCx<'_>,
        axis: pebbles_foundation::Axis,
        cross_extent: f64,
    ) -> Option<f64> {
        cx.children().first().copied().and_then(|c| cx.child_intrinsic(c, axis, cross_extent))
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        layout_single_child(cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        let Some(child) = cx.children().first().copied() else { return };
        // The layer covers the child's whole ink (a shadow reaches past the box), never just the box (PB4).
        let at = offset + cx.child_offset(child);
        let ink = cx.child_paint_rect(child);
        let bounds = Rect::new(at.x + ink.x0, at.y + ink.y0, at.x + ink.x1, at.y + ink.y1)
            .union(Rect::from_origin_size(offset.to_point(), cx.size()));
        cx.scene.push_layer(Fill::NonZero, Mix::Normal, self.opacity, Affine::IDENTITY, &bounds);
        cx.paint_child_clipped(child, at, bounds);
        cx.scene.pop_layer();
    }

    fn baseline(&self, cx: &mut LayoutCx<'_>) -> Option<f64> {
        cx.children().first().copied().and_then(|c| cx.child_baseline(c))
    }

    fn debug_name(&self) -> &'static str {
        "RenderOpacity"
    }
}

// ---------------------------------------------------------------------------
// RenderClipRRect
// ---------------------------------------------------------------------------

/// Clips its child to a rounded rectangle, or one with other corners.
pub struct RenderClipRRect {
    pub radius: BorderRadius,
    pub corner_shape: CornerShape,
}

impl RenderClipRRect {
    pub fn new(radius: BorderRadius) -> Self {
        RenderClipRRect { radius, corner_shape: CornerShape::Round }
    }
}

impl RenderObject for RenderClipRRect {
    /// A single-child wrapper: its intrinsic extent is its child's (so IntrinsicHeight and
    /// stretched rows can measure through it).
    fn intrinsic(
        &self,
        cx: &mut crate::tree::IntrinsicCx<'_>,
        axis: pebbles_foundation::Axis,
        cross_extent: f64,
    ) -> Option<f64> {
        cx.children().first().copied().and_then(|c| cx.child_intrinsic(c, axis, cross_extent))
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        layout_single_child(cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        let Some(child) = cx.children().first().copied() else { return };
        let bounds = Rect::from_origin_size(offset.to_point(), cx.size());
        let rounded = bounds.to_rounded_rect(self.radius.to_radii());
        if self.corner_shape == CornerShape::Round {
            cx.scene.push_layer(Fill::NonZero, Mix::Normal, 1.0, Affine::IDENTITY, &rounded);
        } else {
            let shaped =
                ShapedRect { rect: bounds, radii: rounded.radii(), shape: self.corner_shape, offset: 0.0 };
            cx.scene.push_layer(Fill::NonZero, Mix::Normal, 1.0, Affine::IDENTITY, &shaped.path());
        }
        cx.paint_child_clipped(child, offset + cx.child_offset(child), bounds);
        cx.scene.pop_layer();
    }

    fn clips_children(&self) -> bool {
        true
    }

    fn baseline(&self, cx: &mut LayoutCx<'_>) -> Option<f64> {
        cx.children().first().copied().and_then(|c| cx.child_baseline(c))
    }

    fn debug_name(&self) -> &'static str {
        "RenderClipRRect"
    }
}
