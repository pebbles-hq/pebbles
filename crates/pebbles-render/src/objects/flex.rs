//! [`RenderFlex`] — the workhorse behind `Row` and `Column`. Implements Flutter's
//! two-pass flex layout: lay out inflexible children first, distribute the leftover
//! main-axis space to flexible children by their flex factor, then position
//! everything per the main- and cross-axis alignment.

use pebbles_foundation::{
    Axis, CrossAxisAlignment, FlexFit, MainAxisAlignment, MainAxisSize, Offset, Size, TextBaseline,
    TextDirection, VerticalDirection,
};

use crate::RenderId;
use crate::constraints::BoxConstraints;
use crate::object::RenderObject;
use crate::tree::{IntrinsicCx, LayoutCx, PaintCx};

/// Dev-mode overflow-log throttle: emit each unique overflow signature at most
/// once per ~3 seconds so a persistent overflow doesn't flood the log every frame.
fn overflow_should_log(sig: (&'static str, i64, usize)) -> bool {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::time::Duration;

    use web_time::Instant; // std::time::Instant panics on wasm
    thread_local! {
        static SEEN: RefCell<HashMap<(&'static str, i64, usize), Instant>> =
            RefCell::new(HashMap::new());
    }
    SEEN.with(|seen| {
        let mut seen = seen.borrow_mut();
        let now = Instant::now();
        match seen.get(&sig) {
            Some(&last) if now.duration_since(last) < Duration::from_secs(3) => false,
            _ => {
                seen.insert(sig, now);
                true
            }
        }
    })
}

/// Layout data attached to a flex child by an `Expanded`/`Flexible` widget.
#[derive(Clone, Copy, Debug)]
pub struct FlexParentData {
    /// Flex factor; `0` means the child is inflexible (sizes to its content).
    pub flex: f64,
    /// Whether the child must fill (`Tight`) or may under-fill (`Loose`) its share.
    pub fit: FlexFit,
    /// CSS `flex-shrink` for an inflexible child: `0` (the default) never shrinks, so it overflows;
    /// above `0` it gives up main-axis room in proportion to `shrink x natural size` (CSS section 9.7).
    pub shrink: f64,
    /// CSS `min-width: 0` (`min-height: 0` in a column) on a flexible child: it takes its share even when its
    /// content's min-content is wider (that content then wraps, clips or overflows inside it). `false` (the
    /// default) keeps CSS `min-width: auto`: the share never goes below the min-content.
    pub min_zero: bool,
}

impl Default for FlexParentData {
    fn default() -> Self {
        FlexParentData { flex: 0.0, fit: FlexFit::Tight, shrink: 0.0, min_zero: false }
    }
}

/// A flexible box that lays children along a main [`Axis`].
pub struct RenderFlex {
    pub axis: Axis,
    pub main_axis_alignment: MainAxisAlignment,
    pub cross_axis_alignment: CrossAxisAlignment,
    pub main_axis_size: MainAxisSize,
    /// Fixed gap inserted between adjacent children (Flutter's `Flex.spacing`).
    pub spacing: f64,
    /// Which vertical direction is "start" (`Down` = top-down, `Up` = bottom-up).
    /// Affects a Column's main axis and a Row's cross axis.
    pub vertical_direction: VerticalDirection,
    /// The baseline to align on when `cross_axis_alignment == Baseline`
    /// (alphabetic vs ideographic — the layout's alphabetic baseline serves both today).
    pub text_baseline: TextBaseline,
}

impl RenderFlex {
    pub fn new(
        axis: Axis,
        main_axis_alignment: MainAxisAlignment,
        cross_axis_alignment: CrossAxisAlignment,
        main_axis_size: MainAxisSize,
        spacing: f64,
        vertical_direction: VerticalDirection,
        text_baseline: TextBaseline,
    ) -> Self {
        RenderFlex {
            axis,
            main_axis_alignment,
            cross_axis_alignment,
            main_axis_size,
            spacing,
            vertical_direction,
            text_baseline,
        }
    }

    /// Whether the main axis runs in reverse: a `Column` with `Up`, or (D2) a `Row`
    /// under a right-to-left ambient [`TextDirection`] — RTL reverses a Row's child
    /// order and mirrors its Start/End alignment.
    fn main_reversed(&self) -> bool {
        match self.axis {
            Axis::Vertical => self.vertical_direction == VerticalDirection::Up,
            Axis::Horizontal => crate::direction::text_direction() == TextDirection::Rtl,
        }
    }

    /// Whether the cross axis runs in reverse: a `Row` with `Up`, or a `Column` under a
    /// right-to-left ambient [`TextDirection`] (Flutter: a Column's cross Start/End
    /// resolve through the text direction).
    fn cross_reversed(&self) -> bool {
        match self.axis {
            Axis::Horizontal => self.vertical_direction == VerticalDirection::Up,
            Axis::Vertical => crate::direction::text_direction() == TextDirection::Rtl,
        }
    }

    fn main_of(&self, size: Size) -> f64 {
        match self.axis {
            Axis::Horizontal => size.width,
            Axis::Vertical => size.height,
        }
    }

    fn cross_of(&self, size: Size) -> f64 {
        match self.axis {
            Axis::Horizontal => size.height,
            Axis::Vertical => size.width,
        }
    }

    fn make_size(&self, main: f64, cross: f64) -> Size {
        match self.axis {
            Axis::Horizontal => Size::new(main, cross),
            Axis::Vertical => Size::new(cross, main),
        }
    }

    fn make_offset(&self, main: f64, cross: f64) -> Offset {
        match self.axis {
            Axis::Horizontal => Offset::new(main, cross),
            Axis::Vertical => Offset::new(cross, main),
        }
    }

    /// Build child constraints from main/cross bounds, mapped onto width/height.
    fn child_constraints(
        &self,
        main_min: f64,
        main_max: f64,
        cross_min: f64,
        cross_max: f64,
    ) -> BoxConstraints {
        match self.axis {
            Axis::Horizontal => BoxConstraints {
                min_width: main_min,
                max_width: main_max,
                min_height: cross_min,
                max_height: cross_max,
            },
            Axis::Vertical => BoxConstraints {
                min_width: cross_min,
                max_width: cross_max,
                min_height: main_min,
                max_height: main_max,
            },
        }
    }
}

impl RenderObject for RenderFlex {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let main_max = self.main_of(constraints.biggest());
        let cross_max = self.cross_of(constraints.biggest());
        let cross_bounded = cross_max.is_finite();
        let stretch = self.cross_axis_alignment == CrossAxisAlignment::Stretch;

        // Snapshot children + their flex data before any mutable layout call.
        let children: Vec<(RenderId, FlexParentData)> = cx
            .children()
            .into_iter()
            .map(|c| (c, cx.child_parent_data::<FlexParentData>(c).copied().unwrap_or_default()))
            .collect();

        // Fixed inter-child spacing (Flutter's Flex.spacing): reserved before flex
        // distribution and inserted between adjacent children when positioning.
        let n = children.len();
        let total_gap = if n > 1 { self.spacing * (n - 1) as f64 } else { 0.0 };

        let (cross_min_child, cross_max_child) =
            if stretch && cross_bounded { (cross_max, cross_max) } else { (0.0, cross_max) };

        // Pass 1: inflexible children take their natural main size.
        let mut allocated_main = 0.0_f64;
        let mut max_cross = 0.0_f64;
        let mut total_flex = 0.0_f64;
        let mut basis: Vec<(RenderId, f64, f64)> = Vec::new(); // (child, natural main size, shrink)
        for &(child, data) in &children {
            if data.flex > 0.0 {
                total_flex += data.flex;
                continue;
            }
            let c = self.child_constraints(0.0, f64::INFINITY, cross_min_child, cross_max_child);
            let size = cx.layout_child(child, c);
            allocated_main += self.main_of(size);
            max_cross = max_cross.max(self.cross_of(size));
            basis.push((child, self.main_of(size), data.shrink));
        }

        // CSS 4.5 `min-width: auto` for flexible children too: each keeps at least its min-content
        // size (text: its widest word; ellipsis text and empty boxes: 0), and that room is reserved
        // before the inflexible shrinkers give up space.
        let mut flex_floor: Vec<f64> = vec![0.0; children.len()];
        if total_flex > 0.0 && main_max.is_finite() {
            for (i, &(child, data)) in children.iter().enumerate() {
                if data.flex > 0.0 && !data.min_zero {
                    let f = cx.child_min_content(child, self.axis, cross_max_child);
                    flex_floor[i] = f.filter(|f| f.is_finite()).unwrap_or(0.0).max(0.0);
                }
            }
        }
        let flex_floor_sum: f64 = flex_floor.iter().sum();

        // CSS 9.7 shrink: when the inflexible children overflow, those with `shrink > 0` give up the
        // overflow in proportion to `shrink x basis`; one that would go below 0 freezes at 0 and the
        // rest are redistributed. They are re-laid-out loose at their target, so text wraps.
        if main_max.is_finite()
            && allocated_main + flex_floor_sum + total_gap > main_max + 1e-6
            && basis.iter().any(|b| b.2 > 0.0)
        {
            // CSS 4.5 `min-width: auto`: a shrinkable item stops at its min-content size (text: its
            // widest unbreakable word); an object without an intrinsic extent, or one that clips
            // (ellipsis text), reports none/0 and may go to 0.
            let floor: Vec<f64> = basis
                .iter()
                .map(|&(child, natural, shrink)| {
                    if shrink <= 0.0 {
                        return natural;
                    }
                    let cross = if cross_max_child.is_finite() { cross_max_child } else { f64::INFINITY };
                    let f = cx.child_min_content(child, self.axis, cross).filter(|f| f.is_finite());
                    f.unwrap_or(0.0).clamp(0.0, natural)
                })
                .collect();
            let mut target: Vec<f64> = basis.iter().map(|b| b.1).collect();
            let mut frozen: Vec<bool> = basis.iter().map(|b| b.2 <= 0.0).collect();
            loop {
                let used: f64 =
                    (0..basis.len()).map(|i| if frozen[i] { target[i] } else { basis[i].1 }).sum();
                let over = used + flex_floor_sum + total_gap - main_max;
                let scaled: f64 =
                    (0..basis.len()).filter(|&i| !frozen[i]).map(|i| basis[i].2 * basis[i].1).sum();
                if over <= 1e-6 || scaled <= 0.0 {
                    break;
                }
                let mut violated = false;
                for i in 0..basis.len() {
                    if frozen[i] {
                        continue;
                    }
                    target[i] = basis[i].1 - over * basis[i].2 * basis[i].1 / scaled;
                    if target[i] < floor[i] {
                        target[i] = floor[i];
                        frozen[i] = true;
                        violated = true;
                    }
                }
                if !violated {
                    break;
                }
            }
            for (i, &(child, natural, shrink)) in basis.iter().enumerate() {
                if shrink <= 0.0 || target[i] >= natural {
                    continue;
                }
                let c = self.child_constraints(0.0, target[i], cross_min_child, cross_max_child);
                let size = cx.layout_child(child, c);
                allocated_main += self.main_of(size) - natural;
                max_cross = max_cross.max(self.cross_of(size));
            }
        }

        // No bounded main axis to share (a content-sized parent): a flexible child has no share to
        // claim, so it takes its natural size like CSS `flex: 1 1 auto`; skipping it drew it as 0 wide.
        if total_flex > 0.0 && !main_max.is_finite() {
            for &(child, data) in &children {
                if data.flex <= 0.0 {
                    continue;
                }
                let c = self.child_constraints(0.0, f64::INFINITY, cross_min_child, cross_max_child);
                let size = cx.layout_child(child, c);
                allocated_main += self.main_of(size);
                max_cross = max_cross.max(self.cross_of(size));
            }
        }

        // Pass 2: flexible children share the remaining main-axis space (after the
        // fixed gaps are reserved).
        if total_flex > 0.0 && main_max.is_finite() {
            let free = (main_max - allocated_main - total_gap).max(0.0);
            // CSS 9.7 with min violations: a child whose share is below its floor freezes at the floor
            // and the rest split what is left.
            let mut extent: Vec<f64> = vec![0.0; children.len()];
            let mut frozen: Vec<bool> = children.iter().map(|c| c.1.flex <= 0.0).collect();
            loop {
                let fixed: f64 = (0..children.len()).filter(|&i| frozen[i]).map(|i| extent[i]).sum();
                let flex_left: f64 =
                    (0..children.len()).filter(|&i| !frozen[i]).map(|i| children[i].1.flex).sum();
                if flex_left <= 0.0 {
                    break;
                }
                let per_flex = (free - fixed).max(0.0) / flex_left;
                let mut violated = false;
                for i in 0..children.len() {
                    if !frozen[i] {
                        extent[i] = per_flex * children[i].1.flex;
                        if extent[i] < flex_floor[i] {
                            extent[i] = flex_floor[i];
                            frozen[i] = true;
                            violated = true;
                        }
                    }
                }
                if !violated {
                    break;
                }
            }
            for (i, &(child, data)) in children.iter().enumerate() {
                if data.flex <= 0.0 {
                    continue;
                }
                let extent = extent[i];
                let (main_min, main_max_c) = match data.fit {
                    FlexFit::Tight => (extent, extent),
                    FlexFit::Loose => (0.0, extent),
                };
                let c = self.child_constraints(main_min, main_max_c, cross_min_child, cross_max_child);
                let size = cx.layout_child(child, c);
                allocated_main += self.main_of(size);
                max_cross = max_cross.max(self.cross_of(size));
            }
        }

        // Baseline alignment: children sit on the tallest baseline among them, and the row is the
        // tallest ascent plus the deepest descent high, so no baseline-shifted child hangs out (PB6).
        let baseline =
            self.axis == Axis::Horizontal && self.cross_axis_alignment == CrossAxisAlignment::Baseline;
        let mut max_baseline = 0.0_f64;
        if baseline {
            let mut max_descent = 0.0_f64;
            for &(c, _) in &children {
                if let Some(b) = cx.child_own_baseline(c) {
                    max_baseline = max_baseline.max(b);
                    max_descent = max_descent.max(cx.child_size(c).height - b);
                }
            }
            max_cross = max_cross.max(max_baseline + max_descent);
        }

        // Resolve our own size — the content is the children plus the fixed gaps.
        let content_main = allocated_main + total_gap;
        let main_size = match self.main_axis_size {
            MainAxisSize::Max if main_max.is_finite() => main_max,
            _ => content_main,
        };
        let cross_size = if stretch && cross_bounded { cross_max } else { max_cross };
        let size = constraints.constrain(self.make_size(main_size, cross_size));
        let final_main = self.main_of(size);
        let final_cross = self.cross_of(size);

        // Flutter-style overflow detection (dev mode only): the children want more
        // main-axis room than we were given. This is the classic "A RenderFlex
        // overflowed by N pixels" — the content is clipped/painted out of bounds.
        // Only meaningful when our main axis is actually bounded (a scroll view
        // hands down an infinite main extent on purpose — that's not overflow).
        if pebbles_foundation::log::dev_mode() && main_max.is_finite() {
            let overflow = content_main - final_main;
            if overflow > 0.5 {
                let axis = if self.axis == Axis::Horizontal { "horizontal" } else { "vertical" };
                let widget = if self.axis == Axis::Horizontal { "Row" } else { "Column" };
                // Throttle: the same overflow re-fires every frame during layout.
                // Key by (widget, rounded overflow, child count) and emit at most
                // once per ~3s per unique signature — enough to notice, not flood.
                let sig = (widget, overflow.round() as i64, n);
                if overflow_should_log(sig) {
                    pebbles_foundation::log::warn(
                        pebbles_foundation::log::Cat::Layout,
                        format!(
                            "{widget} overflowed by {overflow:.1}px on the {axis} axis \
                             (children need {content_main:.1}px, only {final_main:.1}px available; \
                             {n} children). Wrap it in a scroll view, use Expanded/Flexible, or shrink a child.",
                        ),
                    );
                }
            }
        }

        // Position children along the main axis per the alignment. A reversed main
        // axis (`Column` with `Up`) swaps Start↔End and lays children bottom-up.
        let free = (final_main - content_main).max(0.0);
        let eff_align = if self.main_reversed() {
            match self.main_axis_alignment {
                MainAxisAlignment::Start => MainAxisAlignment::End,
                MainAxisAlignment::End => MainAxisAlignment::Start,
                other => other,
            }
        } else {
            self.main_axis_alignment
        };
        let (leading, between) = match eff_align {
            MainAxisAlignment::Start => (0.0, 0.0),
            MainAxisAlignment::End => (free, 0.0),
            MainAxisAlignment::Center => (free / 2.0, 0.0),
            MainAxisAlignment::SpaceBetween => {
                if n > 1 {
                    (0.0, free / (n - 1) as f64)
                } else {
                    (0.0, 0.0)
                }
            }
            MainAxisAlignment::SpaceAround => {
                let b = if n > 0 { free / n as f64 } else { 0.0 };
                (b / 2.0, b)
            }
            MainAxisAlignment::SpaceEvenly => {
                let b = free / (n as f64 + 1.0);
                (b, b)
            }
        };

        let mut pos = leading;
        let placed: Box<dyn Iterator<Item = (RenderId, FlexParentData)>> = if self.main_reversed() {
            Box::new(children.iter().rev().copied())
        } else {
            Box::new(children.iter().copied())
        };
        for (child, _) in placed {
            let child_size = cx.child_size(child);
            let child_main = self.main_of(child_size);
            let child_cross = self.cross_of(child_size);
            let cross_pos = if baseline {
                max_baseline - cx.child_own_baseline(child).unwrap_or(0.0)
            } else {
                match self.cross_axis_alignment {
                    CrossAxisAlignment::Start | CrossAxisAlignment::Stretch => {
                        if self.cross_reversed() {
                            final_cross - child_cross
                        } else {
                            0.0
                        }
                    }
                    CrossAxisAlignment::End => {
                        if self.cross_reversed() {
                            0.0
                        } else {
                            final_cross - child_cross
                        }
                    }
                    CrossAxisAlignment::Center | CrossAxisAlignment::Baseline => {
                        (final_cross - child_cross) / 2.0
                    }
                }
            };
            cx.set_child_offset(child, self.make_offset(pos, cross_pos));
            pos += child_main + between + self.spacing;
        }

        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        for child in cx.children() {
            cx.paint_child(child, offset + cx.child_offset(child));
        }
    }

    /// Flutter's `RenderFlex` (and a CSS flex container's first baseline): a row's highest child baseline, a column's
    /// first child that has one. Without it a row nested in a baseline-aligned row sat with its top on the baseline.
    fn baseline(&self, cx: &mut LayoutCx<'_>) -> Option<f64> {
        let mut best: Option<f64> = None;
        for child in cx.children() {
            if let Some(b) = cx.child_baseline(child) {
                if self.axis == Axis::Vertical {
                    return Some(b);
                }
                best = Some(best.map_or(b, |m: f64| m.min(b)));
            }
        }
        best
    }

    fn intrinsic(&self, cx: &mut IntrinsicCx<'_>, axis: Axis, cross_extent: f64) -> Option<f64> {
        // On the main axis a flex is the sum of its children's intrinsic extents
        // plus the gaps between them; on the cross axis it's the largest child's.
        let children = cx.children();
        let main = self.axis == axis;
        let count = children.len() as f64;
        let gaps = if main && count > 1.0 { (count - 1.0) * self.spacing.max(0.0) } else { 0.0 };
        // The cross extent of a flex with room to share (a row's height, given its width): each flexible child is
        // asked at ITS share of the main extent, not at the whole of it (Flutter's RenderFlex._getIntrinsicSize),
        // so a row of Expanded wrapping texts reports the height they take at their own width.
        if !main
            && cross_extent.is_finite()
            && children
                .iter()
                .any(|&c| cx.child_parent_data::<FlexParentData>(c).is_some_and(|d| d.flex > 0.0))
        {
            let (mut inflexible, mut total_flex, mut acc) =
                ((count - 1.0).max(0.0) * self.spacing.max(0.0), 0.0_f64, 0.0_f64);
            for &child in children.iter() {
                let data = cx.child_parent_data::<FlexParentData>(child).copied().unwrap_or_default();
                if data.flex > 0.0 {
                    total_flex += data.flex;
                } else {
                    let m = cx.child_intrinsic_nested(child, self.axis, f64::INFINITY)?;
                    inflexible += m;
                    acc = acc.max(cx.child_intrinsic(child, axis, m)?);
                }
            }
            let per_flex = ((cross_extent - inflexible) / total_flex).max(0.0);
            for &child in children.iter() {
                let data = cx.child_parent_data::<FlexParentData>(child).copied().unwrap_or_default();
                if data.flex > 0.0 {
                    acc = acc.max(cx.child_intrinsic(child, axis, per_flex * data.flex)?);
                }
            }
            return Some(acc);
        }
        let mut acc = 0.0_f64;
        for child in children {
            // An item that can give up main-axis room (Expanded/Flexible/shrinkable) may itself clip
            // ellipsis text, so it keeps `clips`; a fixed item contributes its whole nowrap line.
            let data = cx.child_parent_data::<FlexParentData>(child).copied().unwrap_or_default();
            // On the cross axis (a column's width) the children are stacked, not summed: an ellipsis line there is
            // still clipped by the column's own slot, so it keeps `clips` (CSS `min-width: 0` on the item) and a
            // column of ellipsis text under an Expanded can shrink instead of forcing its longest line.
            let v = if (main && (data.flex > 0.0 || data.shrink > 0.0)) || !main {
                cx.child_intrinsic(child, axis, cross_extent)?
            } else {
                cx.child_intrinsic_nested(child, axis, cross_extent)?
            };
            if main {
                acc += v;
            } else {
                acc = acc.max(v);
            }
        }
        Some(acc + gaps)
    }

    fn debug_name(&self) -> &'static str {
        "RenderFlex"
    }
}
