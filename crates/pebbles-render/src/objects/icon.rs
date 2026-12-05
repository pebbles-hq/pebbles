//! [`RenderIcon`] — paints an [`IconData`] glyph inside its box. The glyph's
//! primitives are authored in a `view`-unit square (24 for Tabler) and scaled to
//! the requested pixel size. The icon **model** (and the bundled Tabler set)
//! lives in `pebbles-icons`; this is only the painter.

pub use pebbles_icons::{IconData, IconKind, IconPrim, set_icon_override, tabler};

use kurbo::{Affine, BezPath, Cap, Circle, Ellipse, Join, RoundedRect, Shape, Stroke};
use pebbles_foundation::{Color, Offset, Size};
use peniko::Fill;

use crate::constraints::BoxConstraints;
use crate::object::RenderObject;
use crate::tree::{LayoutCx, PaintCx};

/// A leaf render object that paints an [`IconData`].
pub struct RenderIcon {
    pub data: IconData,
    pub size: f64,
    pub color: Color,
}

impl RenderIcon {
    pub fn new(data: impl Into<IconData>, size: f64, color: Color) -> Self {
        RenderIcon { data: data.into(), size, color }
    }
}

/// Parsed SVG path strings keyed by the address and length of the `'static` text: an icon is painted
/// every frame it is visible and parsing its path each time showed up as UI-thread time (wave 3 A2/D1).
/// Bounded: past the cap the cache is reset. `hits`/`misses` let tests prove a repaint does not parse.
const PATH_CACHE_CAP: usize = 4096;

#[derive(Default)]
struct PathCache {
    map: std::collections::HashMap<usize, (usize, std::rc::Rc<BezPath>)>,
    hits: u64,
    misses: u64,
}

thread_local! {
    static PATH_CACHE: std::cell::RefCell<PathCache> = Default::default();
}

fn parsed(d: &'static str) -> std::rc::Rc<BezPath> {
    PATH_CACHE.with(|c| {
        let c = &mut *c.borrow_mut();
        let key = d.as_ptr() as usize;
        if let Some((len, p)) = c.map.get(&key) {
            if *len == d.len() {
                c.hits += 1;
                return p.clone();
            }
        }
        c.misses += 1;
        if c.map.len() >= PATH_CACHE_CAP {
            c.map.clear();
        }
        let p = std::rc::Rc::new(BezPath::from_svg(d).unwrap_or_default());
        c.map.insert(key, (d.len(), p.clone()));
        p
    })
}

/// `(entries, hits, misses)` of this thread's parsed-path cache (for tests and `PEBBLES_MEM_TRACE`).
pub fn path_cache_stats() -> (usize, u64, u64) {
    PATH_CACHE.with(|c| {
        let c = c.borrow();
        (c.map.len(), c.hits, c.misses)
    })
}

/// Turn one primitive into a `kurbo` path in viewbox space.
fn prim_path(prim: &IconPrim) -> std::rc::Rc<BezPath> {
    if let IconPrim::Path(d) = *prim {
        return parsed(d);
    }
    std::rc::Rc::new(prim_shape(prim))
}

fn prim_shape(prim: &IconPrim) -> BezPath {
    match *prim {
        IconPrim::Path(_) => unreachable!("cached in prim_path"),
        IconPrim::Line(x1, y1, x2, y2) => {
            let mut p = BezPath::new();
            p.move_to((x1, y1));
            p.line_to((x2, y2));
            p
        }
        IconPrim::Polyline(pts) => points_path(pts, false),
        IconPrim::Polygon(pts) => points_path(pts, true),
        IconPrim::Circle(cx, cy, r) => Circle::new((cx, cy), r).to_path(0.1),
        IconPrim::Ellipse(cx, cy, rx, ry) => Ellipse::new((cx, cy), (rx, ry), 0.0).to_path(0.1),
        IconPrim::Rect(x, y, w, h, rx, _ry) => {
            // kurbo rounds corners circularly; Tabler rects are effectively circular.
            RoundedRect::new(x, y, x + w, y + h, rx).to_path(0.1)
        }
    }
}

fn points_path(pts: &[(f64, f64)], close: bool) -> BezPath {
    let mut p = BezPath::new();
    for (i, &(x, y)) in pts.iter().enumerate() {
        if i == 0 {
            p.move_to((x, y));
        } else {
            p.line_to((x, y));
        }
    }
    if close && !pts.is_empty() {
        p.close_path();
    }
    p
}

impl RenderObject for RenderIcon {
    /// Its size on both axes (it never stretches).
    fn intrinsic(
        &self,
        _cx: &mut crate::tree::IntrinsicCx<'_>,
        _axis: pebbles_foundation::Axis,
        _cross_extent: f64,
    ) -> Option<f64> {
        Some(self.size)
    }

    fn layout(&mut self, _cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        constraints.constrain(Size::new(self.size, self.size))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        let scale = self.size / self.data.view;
        let t = Affine::translate((offset.x, offset.y)) * Affine::scale(scale);
        let stroke = Stroke::new(self.data.stroke_width).with_caps(Cap::Round).with_join(Join::Round);

        for prim in self.data.prims {
            let path = prim_path(prim);
            if self.data.fill {
                cx.scene.fill(Fill::NonZero, t, self.color, None, &*path);
            } else {
                cx.scene.stroke(&stroke, t, self.color, None, &*path);
            }
        }
    }

    fn debug_name(&self) -> &'static str {
        "RenderIcon"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_paint_hits_the_cache_and_the_cache_is_bounded() {
        let d: &'static str = "M2 2 L10 10";
        let (_, h0, m0) = path_cache_stats();
        let a = prim_path(&IconPrim::Path(d));
        let b = prim_path(&IconPrim::Path(d));
        let (_, h1, m1) = path_cache_stats();
        assert_eq!((m1 - m0, h1 - h0), (1, 1), "parsed once, second paint is a hit");
        assert!(std::rc::Rc::ptr_eq(&a, &b));
        for i in 0..1000 {
            let s: &'static str = String::leak(format!("M0 0 L{i} 5"));
            prim_path(&IconPrim::Path(s));
        }
        assert!(path_cache_stats().0 <= PATH_CACHE_CAP);
        for i in 0..PATH_CACHE_CAP + 10 {
            let s: &'static str = String::leak(format!("M0 0 L{i} 6"));
            prim_path(&IconPrim::Path(s));
        }
        assert!(path_cache_stats().0 <= PATH_CACHE_CAP, "reset keeps it within the cap");
    }
}
