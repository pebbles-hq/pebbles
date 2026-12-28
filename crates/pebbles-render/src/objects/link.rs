//! [`LayerLink`]: one widget that follows another wherever it is in the tree (Flutter's `CompositedTransformTarget` and
//! `CompositedTransformFollower`). The [`RenderTree`](crate::RenderTree) places the followers at the end of each layout, so a menu stands
//! beside its button in the same frame, however the button got there: by layout, by a scroll or by a zoomed parent.

use std::cell::Cell;
use std::rc::Rc;

use kurbo::Affine;
use pebbles_foundation::{Alignment, Axis, Offset, Size};

use crate::constraints::BoxConstraints;
use crate::object::{HitBehavior, RenderObject};
use crate::tree::{IntrinsicCx, LayoutCx, PaintCx, RenderId};

/// Ties a follower to its target. Make one, give a clone of it to each; two clones are the same link.
#[derive(Clone, Default)]
pub struct LayerLink(Rc<Cell<Option<RenderId>>>);

impl LayerLink {
    pub fn new() -> Self {
        Self::default()
    }
    /// The node of the target, if one was laid out.
    pub(crate) fn target(&self) -> Option<RenderId> {
        self.0.get()
    }
}

impl PartialEq for LayerLink {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for LayerLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LayerLink({:p}, {:?})", Rc::as_ptr(&self.0), self.0.get())
    }
}

/// What followers of its link stand beside. Looks and behaves as its child alone.
pub struct RenderLinkTarget {
    pub link: LayerLink,
}

impl RenderObject for RenderLinkTarget {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.link.0.set(Some(cx.id()));
        only_child(cx, constraints)
    }
    fn intrinsic(&self, cx: &mut IntrinsicCx<'_>, axis: Axis, cross_extent: f64) -> Option<f64> {
        cx.children().first().copied().and_then(|child| cx.child_intrinsic(child, axis, cross_extent))
    }
    fn baseline(&self, cx: &mut LayoutCx<'_>) -> Option<f64> {
        cx.children().first().copied().and_then(|child| cx.child_baseline(child))
    }
    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        if let Some(child) = cx.children().first().copied() {
            cx.paint_child(child, offset + cx.child_offset(child));
        }
    }
    fn debug_name(&self) -> &'static str {
        "RenderLinkTarget"
    }
}

/// Painted and hit beside the target of its link, wherever the layout put it.
pub struct RenderLinkFollower {
    pub link: LayerLink,
    /// The point of the target...
    pub target_anchor: Alignment,
    /// ...this point of the follower comes to lie on,
    pub follower_anchor: Alignment,
    /// moved by so much, in the target's pixels.
    pub offset: Offset,
    /// Without a target: shown where the layout put it, or not at all.
    pub show_when_unlinked: bool,
    /// Kept this far from the edges of the nearest box around it that is larger than it, and on the other side of the target when it doesn't fit on this one.
    pub keep_inside: Option<f64>,
    /// Where it is beside its target, from where the layout put it. `None`: there is no target.
    pub(crate) placed: Option<Affine>,
}

impl RenderLinkFollower {
    pub fn new(link: LayerLink) -> Self {
        RenderLinkFollower {
            link,
            target_anchor: Alignment::TOP_LEFT,
            follower_anchor: Alignment::TOP_LEFT,
            offset: Offset::ZERO,
            show_when_unlinked: true,
            keep_inside: None,
            placed: None,
        }
    }
    fn hidden(&self) -> bool {
        self.placed.is_none() && !self.show_when_unlinked
    }

    /// The follower's transform, from the frames of the target and of the place the layout gave the follower (the frame of the
    /// room around it and `at`, its place in there).
    pub(crate) fn place(
        &self,
        (target, target_size): (Affine, Size),
        (parent, room): (Affine, Size),
        at: Affine,
        size: Size,
    ) -> Option<Affine> {
        let base = parent * at;
        let invertible = |m: Affine| m.is_finite() && m.determinant().abs() > 1e-12;
        if !invertible(base) || !target.is_finite() {
            return None;
        }
        let point =
            |a: Alignment, s: Size| Offset::new((a.x + 1.0) / 2.0 * s.width, (a.y + 1.0) / 2.0 * s.height);
        let beside = |to: Alignment, from: Alignment, by: Offset| {
            let (p, q) = (point(to, target_size), point(from, size));
            base.inverse() * target * Affine::translate((p.x - q.x + by.x, p.y - q.y + by.y))
        };
        let (mut to, mut from, mut by) = (self.target_anchor, self.follower_anchor, self.offset);
        let mut place = beside(to, from, by);
        let Some(margin) = self.keep_inside else { return Some(place) };
        let seen = |m: Affine| (at * m).transform_rect_bbox(kurbo::Rect::from_origin_size((0.0, 0.0), size));
        // On the other side when only that one has the room.
        if to.y * from.y < 0.0 {
            let fits = |m: Affine| seen(m).y0 >= 0.0 && seen(m).y1 <= room.height;
            let (t, f, b) =
                (Alignment::new(to.x, -to.y), Alignment::new(from.x, -from.y), Offset::new(by.x, -by.y));
            if !fits(place) && fits(beside(t, f, b)) {
                (to, from, by) = (t, f, b);
                place = beside(to, from, by);
            }
        }
        if to.x * from.x < 0.0 {
            let fits = |m: Affine| seen(m).x0 >= 0.0 && seen(m).x1 <= room.width;
            let (t, f, b) =
                (Alignment::new(-to.x, to.y), Alignment::new(-from.x, from.y), Offset::new(-by.x, by.y));
            if !fits(place) && fits(beside(t, f, b)) {
                place = beside(t, f, b);
            }
        }
        // Then pushed inside; what is larger than the room begins at its start.
        let r = seen(place);
        let into = |from: f64, long: f64, room: f64| from.min(room - long - margin).max(margin) - from;
        let push =
            Affine::translate((into(r.x0, r.width(), room.width), into(r.y0, r.height(), room.height)));
        Some(if invertible(at) { at.inverse() * push * at * place } else { place })
    }
}

impl RenderObject for RenderLinkFollower {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        cx.follow();
        only_child(cx, constraints)
    }
    fn intrinsic(&self, cx: &mut IntrinsicCx<'_>, axis: Axis, cross_extent: f64) -> Option<f64> {
        cx.children().first().copied().and_then(|child| cx.child_intrinsic(child, axis, cross_extent))
    }
    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        if self.hidden() {
            return;
        }
        if let Some(child) = cx.children().first().copied() {
            cx.paint_child(child, offset + cx.child_offset(child));
        }
    }
    fn transform(&self, _size: Size) -> Option<Affine> {
        self.placed
    }
    fn hit_behavior(&self) -> HitBehavior {
        if self.hidden() { HitBehavior::Ignore } else { HitBehavior::Normal }
    }
    fn debug_name(&self) -> &'static str {
        "RenderLinkFollower"
    }
}

/// Lays the child out as if this box weren't there.
fn only_child(cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
    match cx.children().first().copied() {
        Some(child) => {
            let size = cx.layout_child(child, constraints);
            cx.set_child_offset(child, Offset::ZERO);
            size
        }
        None => constraints.constrain(Size::ZERO),
    }
}
