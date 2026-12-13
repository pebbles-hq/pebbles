//! Extra layout render objects backing the long-tail Flutter layout widgets:
//! [`RenderOffstage`], [`RenderBaseline`], [`RenderRotatedBox`],
//! [`RenderSizedOverflowBox`], and [`RenderFractionalTranslation`].
//!
//! Each takes a single child (the first entry in its child list) and pass-through
//! paints it; they differ only in how they size, position, or transform it.

use std::f64::consts::FRAC_PI_2;

use kurbo::Affine;
use pebbles_foundation::{Alignment, Color, Offset, Rect, Size};
use peniko::{Brush, Fill};

use crate::RenderId;
use crate::constraints::BoxConstraints;
use crate::object::RenderObject;
use crate::tree::{LayoutCx, PaintCx};

fn first_child(cx: &LayoutCx<'_>) -> Option<RenderId> {
    cx.children().first().copied()
}

/// Replace a NaN/±inf scalar with `0.0` (mirrors the `is_finite`/`max(0.0)` guard
/// used for factors in `fractional.rs`).
fn finite_or_zero(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}
/// Sanitize a delegate-supplied SIZE before it feeds layout: each axis finite and
/// non-negative (a NaN or negative extent would poison the constraint math).
fn sanitize_size(s: Size) -> Size {
    Size::new(finite_or_zero(s.width).max(0.0), finite_or_zero(s.height).max(0.0))
}
/// Sanitize a delegate-supplied OFFSET before it positions a child: finite on each
/// axis (offsets may be negative, so no clamp).
fn sanitize_offset(o: Offset) -> Offset {
    Offset::new(finite_or_zero(o.x), finite_or_zero(o.y))
}
fn first_child_paint(cx: &PaintCx<'_>) -> Option<RenderId> {
    cx.children().first().copied()
}

// ===========================================================================
// Offstage — lay nothing out, take zero space, don't paint or hit (state kept)
// ===========================================================================

/// When `offstage`, the object reports zero size and skips painting/hit-testing its
/// child entirely — but the child element stays mounted, so its state persists.
pub struct RenderOffstage {
    pub offstage: bool,
}

impl RenderOffstage {
    pub fn new(offstage: bool) -> Self {
        RenderOffstage { offstage }
    }
}

impl RenderObject for RenderOffstage {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        if self.offstage {
            // Don't lay the child out; a zero-size node is neither painted nor hit
            // (the hit-test rect is empty), and the element stays mounted.
            return constraints.constrain(Size::ZERO);
        }
        match first_child(cx) {
            Some(child) => {
                let size = cx.layout_child(child, constraints);
                cx.set_child_offset(child, Offset::ZERO);
                size
            }
            None => constraints.constrain(Size::ZERO),
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        if self.offstage {
            return;
        }
        if let Some(child) = first_child_paint(cx) {
            cx.paint_child(child, offset + cx.child_offset(child));
        }
    }

    fn debug_name(&self) -> &'static str {
        "RenderOffstage"
    }
}

// ===========================================================================
// Baseline — position the child so its text baseline sits at a fixed distance
// ===========================================================================

/// Positions the child so its first-text baseline sits `baseline` logical pixels
/// below the top of this box.
pub struct RenderBaseline {
    pub baseline: f64,
}

impl RenderBaseline {
    pub fn new(baseline: f64) -> Self {
        RenderBaseline { baseline }
    }
}

impl RenderObject for RenderBaseline {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let Some(child) = first_child(cx) else {
            return constraints.constrain(Size::ZERO);
        };
        let child_size = cx.layout_child(child, constraints.loosen());
        let child_baseline = cx.child_own_baseline(child).unwrap_or(child_size.height);
        let top = self.baseline - child_baseline;
        cx.set_child_offset(child, Offset::new(0.0, top));
        constraints.constrain(Size::new(child_size.width, top + child_size.height))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        if let Some(child) = first_child_paint(cx) {
            cx.paint_child(child, offset + cx.child_offset(child));
        }
    }

    fn debug_name(&self) -> &'static str {
        "RenderBaseline"
    }
}

// ===========================================================================
// RotatedBox — rotate by quarter turns AND swap the layout box for odd turns
// ===========================================================================

/// Rotates the child by `quarter_turns` × 90° and, unlike a paint-only `Transform`,
/// swaps width and height in layout for odd turns so siblings see the rotated extent.
pub struct RenderRotatedBox {
    pub quarter_turns: i32,
    child_size: Size,
}

impl RenderRotatedBox {
    pub fn new(quarter_turns: i32) -> Self {
        RenderRotatedBox { quarter_turns, child_size: Size::ZERO }
    }
    fn is_odd(&self) -> bool {
        self.quarter_turns.rem_euclid(2) == 1
    }
}

impl RenderObject for RenderRotatedBox {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let Some(child) = first_child(cx) else {
            return constraints.constrain(Size::ZERO);
        };
        // Odd turns swap the axes the child is measured against.
        let child_constraints = if self.is_odd() {
            BoxConstraints {
                min_width: constraints.min_height,
                max_width: constraints.max_height,
                min_height: constraints.min_width,
                max_height: constraints.max_width,
            }
        } else {
            constraints
        };
        let child_size = cx.layout_child(child, child_constraints);
        self.child_size = child_size;
        cx.set_child_offset(child, Offset::ZERO);
        if self.is_odd() { Size::new(child_size.height, child_size.width) } else { child_size }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        if let Some(child) = first_child_paint(cx) {
            cx.paint_child(child, offset);
        }
    }

    fn transform(&self, size: Size) -> Option<Affine> {
        let turns = self.quarter_turns.rem_euclid(4);
        if turns == 0 {
            return None;
        }
        // Rotate about the box center, then step back by the child's own center so the
        // (unrotated) child paints centered within the rotated box.
        Some(
            Affine::translate((size.width / 2.0, size.height / 2.0))
                * Affine::rotate(turns as f64 * FRAC_PI_2)
                * Affine::translate((-self.child_size.width / 2.0, -self.child_size.height / 2.0)),
        )
    }

    fn debug_name(&self) -> &'static str {
        "RenderRotatedBox"
    }
}

// ===========================================================================
// SizedOverflowBox — report a fixed size; let the child overflow it
// ===========================================================================

/// Reports a fixed size (clamped to the incoming constraints) but lays the child out
/// loosely, so the child may be larger and overflow — aligned within the box.
pub struct RenderSizedOverflowBox {
    pub size: Size,
    pub alignment: Alignment,
    position: Offset,
}

impl RenderSizedOverflowBox {
    pub fn new(size: Size, alignment: Alignment) -> Self {
        RenderSizedOverflowBox { size, alignment, position: Offset::ZERO }
    }
}

impl RenderObject for RenderSizedOverflowBox {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let size = constraints.constrain(self.size);
        if let Some(child) = first_child(cx) {
            let child_size = cx.layout_child(child, constraints.loosen());
            let dw = size.width - child_size.width;
            let dh = size.height - child_size.height;
            self.position =
                Offset::new(dw * (self.alignment.x + 1.0) / 2.0, dh * (self.alignment.y + 1.0) / 2.0);
            cx.set_child_offset(child, Offset::ZERO);
        }
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        if let Some(child) = first_child_paint(cx) {
            cx.paint_child(child, offset);
        }
    }

    fn transform(&self, _size: Size) -> Option<Affine> {
        if self.position == Offset::ZERO {
            None
        } else {
            Some(Affine::translate((self.position.x, self.position.y)))
        }
    }

    fn debug_name(&self) -> &'static str {
        "RenderSizedOverflowBox"
    }
}

// ===========================================================================
// FractionalTranslation — offset the child by a fraction of its own size
// ===========================================================================

/// Translates the child by (`dx`, `dy`) expressed as a fraction of the child's own
/// size — paint/hit only; layout is unaffected (the box takes the child's size).
pub struct RenderFractionalTranslation {
    pub dx: f64,
    pub dy: f64,
}

impl RenderFractionalTranslation {
    pub fn new(dx: f64, dy: f64) -> Self {
        RenderFractionalTranslation { dx, dy }
    }
}

impl RenderObject for RenderFractionalTranslation {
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
        match first_child(cx) {
            Some(child) => {
                let size = cx.layout_child(child, constraints);
                cx.set_child_offset(child, Offset::ZERO);
                size
            }
            None => constraints.constrain(Size::ZERO),
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        if let Some(child) = first_child_paint(cx) {
            cx.paint_child(child, offset);
        }
    }

    fn transform(&self, size: Size) -> Option<Affine> {
        if self.dx == 0.0 && self.dy == 0.0 {
            None
        } else {
            Some(Affine::translate((self.dx * size.width, self.dy * size.height)))
        }
    }

    fn debug_name(&self) -> &'static str {
        "RenderFractionalTranslation"
    }
}

// ===========================================================================
// Table — a column-negotiating grid (the LAYOUT table, not the data table)
// ===========================================================================

/// How a table column's width is decided. Resolved left-to-right against the table's
/// available width; `Flex` columns share whatever is left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TableColumnWidth {
    /// Exactly `px` logical pixels.
    Fixed(f64),
    /// A fraction (`0..1`) of the table's available width.
    Fraction(f64),
    /// The widest natural (unconstrained) content in the column. Grows to help fill
    /// the table when [`RenderTable::fill_width`] is set.
    Intrinsic,
    /// The widest natural content, but never wider than `px`. Rigid — it is **not**
    /// grown by `fill_width` (a capped column keeps its cap).
    IntrinsicMax(f64),
    /// A weighted share of the width left after fixed/fraction/intrinsic columns.
    Flex(f64),
}

/// A grid whose columns size by [`TableColumnWidth`] and whose rows take the height of
/// their tallest cell. Cells are the children, in row-major order.
pub struct RenderTable {
    pub columns: Vec<TableColumnWidth>,
    pub column_count: usize,
    /// Stretch every cell to fill its full row height (tight height = row height)
    /// instead of leaving it at its natural height top-aligned. Lets a cell's own
    /// background fill the whole row — used by the data `Table` for striping. Default
    /// `false` (Flutter-`Table` behavior).
    pub stretch_rows: bool,
    /// Optional horizontal hairline painted above every row **except the first** —
    /// i.e. under the header and between rows (`(color, thickness)`). Used by the data
    /// `Table` for row separators. Default `None`.
    pub divider: Option<(Color, f64)>,
    /// When there's no flex column, distribute any leftover width across the Intrinsic
    /// columns so the grid fills 100% of the available width (like `table-layout:auto;
    /// width:100%`). Default `false`.
    pub fill_width: bool,
    /// Layout cache for painting dividers: each row's top y, and the grid width.
    row_tops: Vec<f64>,
    content_width: f64,
}

impl RenderTable {
    pub fn new(columns: Vec<TableColumnWidth>, column_count: usize) -> Self {
        RenderTable {
            columns,
            column_count,
            stretch_rows: false,
            divider: None,
            fill_width: false,
            row_tops: Vec::new(),
            content_width: 0.0,
        }
    }

    fn column_spec(&self, col: usize) -> TableColumnWidth {
        self.columns.get(col).copied().unwrap_or(TableColumnWidth::Flex(1.0))
    }
}

impl RenderObject for RenderTable {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let cols = self.column_count.max(1);
        let children: Vec<RenderId> = cx.children().to_vec();
        if children.is_empty() {
            return constraints.constrain(Size::ZERO);
        }
        let rows = children.len().div_ceil(cols);
        let available =
            if constraints.has_bounded_width() { constraints.max_width } else { constraints.min_width };

        // --- Resolve column widths -----------------------------------------
        let mut widths = vec![0.0_f64; cols];
        let mut flex_total = 0.0_f64;
        let mut used = 0.0_f64;
        for (c, w) in widths.iter_mut().enumerate() {
            match self.column_spec(c) {
                TableColumnWidth::Fixed(px) => {
                    *w = px.max(0.0);
                    used += *w;
                }
                TableColumnWidth::Fraction(f) => {
                    *w = (available * f).max(0.0);
                    used += *w;
                }
                TableColumnWidth::Intrinsic => {
                    // Widest natural cell in this column (measured unconstrained).
                    let mut max_w = 0.0_f64;
                    for r in 0..rows {
                        if let Some(&cell) = children.get(r * cols + c) {
                            max_w = max_w.max(cx.layout_child(cell, BoxConstraints::UNBOUNDED).width);
                        }
                    }
                    *w = max_w;
                    used += *w;
                }
                TableColumnWidth::IntrinsicMax(max) => {
                    // Widest natural cell, clamped to the cap (content wraps past it).
                    let mut max_w = 0.0_f64;
                    for r in 0..rows {
                        if let Some(&cell) = children.get(r * cols + c) {
                            max_w = max_w.max(cx.layout_child(cell, BoxConstraints::UNBOUNDED).width);
                        }
                    }
                    *w = max_w.min(max.max(0.0));
                    used += *w;
                }
                TableColumnWidth::Flex(weight) => flex_total += weight.max(0.0),
            }
        }
        let leftover = (available - used).max(0.0);
        if flex_total > 0.0 {
            for (c, w) in widths.iter_mut().enumerate() {
                if let TableColumnWidth::Flex(weight) = self.column_spec(c) {
                    *w = leftover * (weight.max(0.0) / flex_total);
                }
            }
        } else if self.fill_width && leftover > 0.0 && available.is_finite() {
            // No flex column, but asked to fill: spread the leftover width across the
            // plain Intrinsic columns proportionally, so the grid reaches 100% of the
            // available width. Fixed / Fraction / IntrinsicMax columns are rigid and
            // never grow, so if there are no plain Intrinsic columns nothing fills.
            let intrinsic_total: f64 = (0..cols)
                .filter(|&c| matches!(self.column_spec(c), TableColumnWidth::Intrinsic))
                .map(|c| widths[c])
                .sum();
            if intrinsic_total > 0.0 {
                #[allow(clippy::needless_range_loop)] // `c` indexes widths + checks the column spec
                for c in 0..cols {
                    if matches!(self.column_spec(c), TableColumnWidth::Intrinsic) {
                        widths[c] += leftover * (widths[c] / intrinsic_total);
                    }
                }
            }
        }

        // --- Row heights = tallest cell, then place ------------------------
        // Tight width (the column), but a LOOSE height so cells report their natural
        // height (a tight INF height would force flexible content — text, Align — to
        // collapse). The stretch pass below then fills each cell to the row height.
        let mut row_heights = vec![0.0_f64; rows];
        for (i, &cell) in children.iter().enumerate() {
            let (r, c) = (i / cols, i % cols);
            let cc = BoxConstraints {
                min_width: widths[c],
                max_width: widths[c],
                min_height: 0.0,
                max_height: f64::INFINITY,
            };
            let size = cx.layout_child(cell, cc);
            row_heights[r] = row_heights[r].max(size.height);
        }
        let col_x: Vec<f64> = (0..cols)
            .scan(0.0, |x, c| {
                let cur = *x;
                *x += widths[c];
                Some(cur)
            })
            .collect();
        let row_y: Vec<f64> = (0..rows)
            .scan(0.0, |y, r| {
                let cur = *y;
                *y += row_heights[r];
                Some(cur)
            })
            .collect();
        for (i, &cell) in children.iter().enumerate() {
            let (r, c) = (i / cols, i % cols);
            // Optionally re-layout the cell tight to its full slot so its own
            // background fills the row (striping); otherwise keep the natural height.
            if self.stretch_rows {
                cx.layout_child(cell, BoxConstraints::tight_for(widths[c], row_heights[r]));
            }
            cx.set_child_offset(cell, Offset::new(col_x[c], row_y[r]));
        }

        let total_w: f64 = widths.iter().sum();
        let total_h: f64 = row_heights.iter().sum();
        self.row_tops = row_y;
        self.content_width = total_w;
        constraints.constrain(Size::new(total_w, total_h))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        // Row separators: a hairline above every row but the first (→ under the header
        // and between rows).
        if let Some((color, thickness)) = self.divider {
            for &top in self.row_tops.iter().skip(1) {
                let origin = Offset::new(offset.x, offset.y + top).to_point();
                let rect = Rect::from_origin_size(origin, Size::new(self.content_width, thickness));
                cx.scene.fill(Fill::NonZero, Affine::IDENTITY, &Brush::Solid(color), None, &rect);
            }
        }
        for child in cx.children() {
            cx.paint_child(child, offset + cx.child_offset(child));
        }
    }

    fn debug_name(&self) -> &'static str {
        "RenderTable"
    }
}

// ===========================================================================
// Custom layout delegates — offset-based (compatible with hit-testing)
// ===========================================================================

/// Picks this box's own size from the incoming constraints.
pub type SizeFn = std::rc::Rc<dyn Fn(BoxConstraints) -> Size>;

/// A delegate that lays out and positions a SINGLE child (Flutter's
/// `CustomSingleChildLayout`). All positions are offsets, so hit-testing is exact.
pub struct RenderCustomSingleChild {
    pub size_fn: SizeFn,
    pub child_constraints_fn: std::rc::Rc<dyn Fn(BoxConstraints) -> BoxConstraints>,
    pub position_fn: std::rc::Rc<dyn Fn(Size, Size) -> Offset>,
}

impl RenderObject for RenderCustomSingleChild {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let size = constraints.constrain(sanitize_size((self.size_fn)(constraints)));
        if let Some(child) = first_child(cx) {
            let cc = (self.child_constraints_fn)(constraints);
            let child_size = cx.layout_child(child, cc);
            cx.set_child_offset(child, sanitize_offset((self.position_fn)(size, child_size)));
        }
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        if let Some(child) = first_child_paint(cx) {
            cx.paint_child(child, offset + cx.child_offset(child));
        }
    }

    fn debug_name(&self) -> &'static str {
        "RenderCustomSingleChild"
    }
}

/// A delegate that lays out and positions MANY children by index (Flutter's
/// `CustomMultiChildLayout`). Positions are offsets, so hit-testing is exact.
pub struct RenderCustomMultiChild {
    pub size_fn: SizeFn,
    pub child_constraints_fn: std::rc::Rc<dyn Fn(usize, BoxConstraints) -> BoxConstraints>,
    pub position_fn: std::rc::Rc<dyn Fn(usize, Size, Size) -> Offset>,
}

impl RenderObject for RenderCustomMultiChild {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let size = constraints.constrain(sanitize_size((self.size_fn)(constraints)));
        let children: Vec<RenderId> = cx.children().to_vec();
        for (i, &child) in children.iter().enumerate() {
            let cc = (self.child_constraints_fn)(i, constraints);
            let child_size = cx.layout_child(child, cc);
            cx.set_child_offset(child, sanitize_offset((self.position_fn)(i, size, child_size)));
        }
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        for child in cx.children() {
            cx.paint_child(child, offset + cx.child_offset(child));
        }
    }

    fn debug_name(&self) -> &'static str {
        "RenderCustomMultiChild"
    }
}

// ===========================================================================
// Flow — delegate-driven per-child affine transforms (paint + hit-test)
// ===========================================================================

/// A container that positions each child by an arbitrary affine **transform** from a
/// delegate (Flutter's `Flow`). Unlike the offset-based custom layouts, each child's
/// transform is set with [`LayoutCx::set_child_transform`], so rotation/scale flows
/// paint AND hit-test correctly.
pub struct RenderFlow {
    pub size_fn: SizeFn,
    pub child_constraints_fn: std::rc::Rc<dyn Fn(usize, BoxConstraints) -> BoxConstraints>,
    pub transform_fn: std::rc::Rc<dyn Fn(usize, Size, Size) -> Affine>,
}

impl RenderObject for RenderFlow {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let size = constraints.constrain(sanitize_size((self.size_fn)(constraints)));
        let children: Vec<RenderId> = cx.children().to_vec();
        for (i, &child) in children.iter().enumerate() {
            let cc = (self.child_constraints_fn)(i, constraints);
            let child_size = cx.layout_child(child, cc);
            cx.set_child_offset(child, Offset::ZERO);
            cx.set_child_transform(child, (self.transform_fn)(i, size, child_size));
        }
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        // Each child's transform is carried on its node, so painting at the child's (zero)
        // offset applies it. Clipped to the box like Flutter's `Flow` (`Clip.hardEdge`).
        let bounds = Rect::from_origin_size(offset.to_point(), cx.size());
        cx.scene.push_layer(Fill::NonZero, peniko::Mix::Normal, 1.0, Affine::IDENTITY, &bounds);
        for child in cx.children() {
            cx.paint_child_clipped(child, offset + cx.child_offset(child), bounds);
        }
        cx.scene.pop_layer();
    }

    fn clips_children(&self) -> bool {
        true
    }

    fn debug_name(&self) -> &'static str {
        "RenderFlow"
    }
}
