//! [`RenderOverflowBar`] — its children in a row; when they don't fit, in a column (Flutter's `OverflowBar`: the buttons of a dialog).

use pebbles_foundation::{CrossAxisAlignment, MainAxisAlignment, Offset, Size};

use crate::RenderId;
use crate::constraints::BoxConstraints;
use crate::object::RenderObject;
use crate::tree::{LayoutCx, PaintCx};

pub struct RenderOverflowBar {
    /// The gap between two children of the row.
    pub spacing: f64,
    /// The gap between two children of the column.
    pub overflow_spacing: f64,
    /// How the row spreads over a width it is given; `None`: the bar is as wide as its children.
    pub alignment: Option<MainAxisAlignment>,
    /// Where the children of the column sit.
    pub overflow_alignment: CrossAxisAlignment,
}

impl RenderObject for RenderOverflowBar {
    fn intrinsic(
        &self,
        cx: &mut crate::tree::IntrinsicCx<'_>,
        axis: pebbles_foundation::Axis,
        cross_extent: f64,
    ) -> Option<f64> {
        use pebbles_foundation::Axis;
        let children: Vec<RenderId> = cx.children().to_vec();
        let gaps = |gap: f64| gap * children.len().saturating_sub(1) as f64;
        let mut widths = 0.0;
        for c in &children {
            widths += cx.child_intrinsic(*c, Axis::Horizontal, f64::INFINITY)?;
        }
        if axis == Axis::Horizontal {
            return Some(widths + gaps(self.spacing));
        }
        let row = widths + gaps(self.spacing) <= cross_extent + 0.01;
        let (mut tallest, mut sum) = (0.0_f64, 0.0);
        for c in &children {
            let h = cx.child_intrinsic(*c, Axis::Vertical, cross_extent)?;
            tallest = tallest.max(h);
            sum += h;
        }
        Some(if row { tallest } else { sum + gaps(self.overflow_spacing) })
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let children: Vec<RenderId> = cx.children().to_vec();
        if children.is_empty() {
            return constraints.constrain(Size::ZERO);
        }
        let loose = BoxConstraints { min_width: 0.0, min_height: 0.0, ..constraints };
        let sizes: Vec<Size> = children.iter().map(|c| cx.layout_child(*c, loose)).collect();
        let n = children.len();
        let widths: f64 = sizes.iter().map(|s| s.width).sum();
        let row_width = widths + self.spacing * (n - 1) as f64;
        if row_width <= constraints.max_width + 0.01 {
            let height = sizes.iter().map(|s| s.height).fold(0.0, f64::max);
            let wide = if self.alignment.is_some() && constraints.max_width.is_finite() {
                constraints.max_width
            } else {
                row_width
            };
            let size = constraints.constrain(Size::new(wide, height));
            let free = (size.width - row_width).max(0.0);
            let (mut x, more) = match self.alignment.unwrap_or(MainAxisAlignment::Start) {
                MainAxisAlignment::Start => (0.0, 0.0),
                MainAxisAlignment::End => (free, 0.0),
                MainAxisAlignment::Center => (free / 2.0, 0.0),
                MainAxisAlignment::SpaceBetween => (0.0, if n > 1 { free / (n - 1) as f64 } else { 0.0 }),
                MainAxisAlignment::SpaceAround => (free / n as f64 / 2.0, free / n as f64),
                MainAxisAlignment::SpaceEvenly => (free / (n + 1) as f64, free / (n + 1) as f64),
            };
            for (c, s) in children.iter().zip(&sizes) {
                cx.set_child_offset(*c, Offset::new(x, (size.height - s.height) / 2.0));
                x += s.width + self.spacing + more;
            }
            return size;
        }
        // The column is as wide as the bar may be, so "end" is the end of the dialog and not of the widest button.
        let widest = sizes.iter().map(|s| s.width).fold(0.0, f64::max);
        let wide = if constraints.max_width.is_finite() { constraints.max_width } else { widest };
        let height = sizes.iter().map(|s| s.height).sum::<f64>() + self.overflow_spacing * (n - 1) as f64;
        let size = constraints.constrain(Size::new(wide, height));
        let mut y = 0.0;
        for (c, s) in children.iter().zip(&sizes) {
            let s = if self.overflow_alignment == CrossAxisAlignment::Stretch {
                cx.layout_child(*c, BoxConstraints { min_width: size.width, max_width: size.width, ..loose })
            } else {
                *s
            };
            let x = match self.overflow_alignment {
                CrossAxisAlignment::End => size.width - s.width,
                CrossAxisAlignment::Center => (size.width - s.width) / 2.0,
                _ => 0.0,
            };
            cx.set_child_offset(*c, Offset::new(x, y));
            y += s.height + self.overflow_spacing;
        }
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        for child in cx.children() {
            cx.paint_child(child, offset + cx.child_offset(child));
        }
    }

    fn debug_name(&self) -> &'static str {
        "RenderOverflowBar"
    }
}
