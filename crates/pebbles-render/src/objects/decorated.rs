//! [`RenderDecoratedBox`] — paints a [`BoxDecoration`] (shadows, background,
//! border, rounded corners) behind and around its child.

use kurbo::{Affine, BezPath, Cap, Circle, Point, Stroke};
use pebbles_foundation::{Alignment, Axis, Offset, Rect, Size};
use peniko::Fill;

use crate::constraints::BoxConstraints;
use crate::decoration::{BlendMode, BorderSide, BoxDecoration, BoxShape, Gradient, ImageFit};
use crate::object::RenderObject;
use crate::tree::{IntrinsicCx, LayoutCx, PaintCx};

/// Paints a decoration around its (optional) single child.
pub struct RenderDecoratedBox {
    pub decoration: BoxDecoration,
    /// Painted AFTER the child (Flutter's `foregroundDecoration`) — e.g. an inner
    /// border or overlay drawn on top of the content.
    pub foreground: Option<BoxDecoration>,
}

impl RenderDecoratedBox {
    pub fn new(decoration: BoxDecoration) -> Self {
        RenderDecoratedBox { decoration, foreground: None }
    }
}

impl RenderObject for RenderDecoratedBox {
    fn paint_bounds(&self, size: Size) -> Rect {
        // Drop shadows draw OUTSIDE the layout rect — grow the culling bounds by
        // each shadow's worst-case reach (offset + spread + blur falloff), or a
        // just-offscreen card's shadow would pop instead of bleeding into view.
        let mut r = Rect::from_origin_size((0.0, 0.0), size);
        for d in std::iter::once(&self.decoration).chain(self.foreground.as_ref()) {
            for s in &d.shadows {
                let grow = s.spread.max(0.0) + 3.0 * s.blur_sigma();
                r = r.union(Rect::new(
                    s.offset.x - grow,
                    s.offset.y - grow,
                    size.width + s.offset.x + grow,
                    size.height + s.offset.y + grow,
                ));
            }
        }
        r
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        match cx.children().first().copied() {
            Some(child) => {
                let size = cx.layout_child(child, constraints);
                cx.set_child_offset(child, Offset::ZERO);
                size
            }
            None => constraints.constrain(constraints.biggest()),
        }
    }

    fn intrinsic(&self, cx: &mut IntrinsicCx<'_>, axis: Axis, cross_extent: f64) -> Option<f64> {
        // Decoration paints around the child, not beside it — pass through.
        cx.children().first().copied().and_then(|child| cx.child_intrinsic(child, axis, cross_extent))
    }

    fn baseline(&self, cx: &mut LayoutCx<'_>) -> Option<f64> {
        cx.children().first().copied().and_then(|child| cx.child_baseline(child))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        let size = cx.size();
        let rect = Rect::from_origin_size(offset.to_point(), size);
        let d = &self.decoration;

        // A box that hasn't been laid out yet (or collapsed to nothing) has a
        // zero/negative size. Painting a shadow/blur or image for it would allocate a
        // 0-sized GPU texture, which wgpu rejects as an invalid
        // texture — poisoning the device and (with the old blocking present)
        // freezing the window to black. Nothing is visible at this size anyway,
        // so skip the GPU-texture-producing draws entirely.
        if size.width < 0.5 || size.height < 0.5 {
            // Still paint the child (it may size itself); just no bg/border/shadow.
            if let Some(child) = cx.children().first().copied() {
                cx.paint_child(child, offset + cx.child_offset(child));
            }
            return;
        }

        // The outline path, plus an equivalent corner radius for the shadow.
        let (path, shadow_radius) = outline(d, size, rect);

        // 1. Shadows (behind everything). Guard each blurred rect against a
        // degenerate (≤0) size after spread — a negative spread can collapse it.
        for shadow in &d.shadows {
            let shadow_rect = Rect::from_origin_size((offset + shadow.offset).to_point(), size)
                .inflate(shadow.spread, shadow.spread);
            if shadow_rect.width() < 0.5 || shadow_rect.height() < 0.5 {
                continue;
            }
            if pebbles_foundation::log::dev_mode() {
                pebbles_foundation::log::trace(
                    pebbles_foundation::log::Cat::Gpu,
                    format!(
                        "paint shadow blur {:.0}×{:.0} r={:.1}",
                        shadow_rect.width(),
                        shadow_rect.height(),
                        shadow.blur
                    ),
                );
            }
            cx.scene.draw_blurred_rounded_rect(
                Affine::IDENTITY,
                shadow_rect,
                shadow.color,
                shadow.spread_radius(shadow_radius),
                // Flutter: BoxShadow.blurRadius → σ via convertRadiusToSigma (Skia semantics).
                shadow.blur_sigma(),
            );
        }

        // 2. Background fill + image.
        fill_surface(cx, rect, size, path, d);

        // 3. Child, painted on top of the background.
        if let Some(child) = cx.children().first().copied() {
            cx.paint_child(child, offset + cx.child_offset(child));
        }

        // 4. Border. A uniform border strokes the outline crisply; a per-side border
        // strokes each edge as a straight inset line.
        border_surface(cx, rect, path, d);

        // 5. Foreground decoration — painted over the child and border.
        if let Some(fg) = &self.foreground {
            let (fg_path, _) = outline(fg, size, rect);
            fill_surface(cx, rect, size, fg_path, fg);
            border_surface(cx, rect, fg_path, fg);
        }
    }

    /// Cards and panels retain their content (Flutter places boundaries by hand; Pebbles
    /// puts one on every decorated container so an update inside a sibling card leaves
    /// this one's fragment untouched).
    fn is_container_repaint_boundary(&self) -> bool {
        true
    }

    fn debug_name(&self) -> &'static str {
        "RenderDecoratedBox"
    }
}

/// A decoration's outline as a shape primitive (R09): the display list keeps the shape's
/// identity, so renderers can draw it analytically and classify its clips exactly.
#[derive(Clone, Copy)]
enum Outline {
    RRect(kurbo::RoundedRect),
    Circle(Circle),
}

/// The outline for a decoration, plus an equivalent corner radius for shadows.
fn outline(d: &BoxDecoration, size: Size, rect: Rect) -> (Outline, f64) {
    match d.shape {
        BoxShape::Circle => {
            let r = size.width.min(size.height) / 2.0;
            let center = Point::new(rect.x0 + size.width / 2.0, rect.y0 + size.height / 2.0);
            (Outline::Circle(Circle::new(center, r)), r)
        }
        BoxShape::Rectangle => (Outline::RRect(rect.to_rounded_rect(d.radius.to_radii())), d.radius.max()),
    }
}

/// Fill `o` with `brush` (kurbo `Shape` is not dyn-compatible, hence the `match`).
fn fill_outline<'b>(cx: &mut PaintCx<'_>, brush: impl Into<peniko::BrushRef<'b>>, o: Outline) {
    match o {
        Outline::RRect(r) => cx.scene.fill(Fill::NonZero, Affine::IDENTITY, brush, None, &r),
        Outline::Circle(c) => cx.scene.fill(Fill::NonZero, Affine::IDENTITY, brush, None, &c),
    }
}

/// `o` moved inward by `d` on every side, corner radii shrunk by `d` (never below 0).
fn deflate(o: Outline, d: f64) -> Outline {
    match o {
        Outline::Circle(c) => Outline::Circle(Circle::new(c.center, (c.radius - d).max(0.0))),
        Outline::RRect(r) => {
            let (b, q) = (r.rect(), r.radii());
            let rect = Rect::new(b.x0 + d, b.y0 + d, (b.x1 - d).max(b.x0 + d), (b.y1 - d).max(b.y0 + d));
            let radii = kurbo::RoundedRectRadii::new(
                (q.top_left - d).max(0.0),
                (q.top_right - d).max(0.0),
                (q.bottom_right - d).max(0.0),
                (q.bottom_left - d).max(0.0),
            );
            Outline::RRect(rect.to_rounded_rect(radii))
        }
    }
}

/// Stroke `o` with `stroke` and `brush`.
fn stroke_outline<'b>(
    cx: &mut PaintCx<'_>,
    stroke: &Stroke,
    brush: impl Into<peniko::BrushRef<'b>>,
    o: Outline,
) {
    match o {
        Outline::RRect(r) => cx.scene.stroke(stroke, Affine::IDENTITY, brush, None, &r),
        Outline::Circle(c) => cx.scene.stroke(stroke, Affine::IDENTITY, brush, None, &c),
    }
}

/// Push a layer clipped to `o`.
fn push_layer_outline(cx: &mut PaintCx<'_>, blend: impl Into<peniko::BlendMode>, o: Outline) {
    match o {
        Outline::RRect(r) => cx.scene.push_layer(Fill::NonZero, blend, 1.0, Affine::IDENTITY, &r),
        Outline::Circle(c) => cx.scene.push_layer(Fill::NonZero, blend, 1.0, Affine::IDENTITY, &c),
    }
}

/// Paint a decoration's background fill + image (no shadow, no border).
fn fill_surface(cx: &mut PaintCx<'_>, rect: Rect, size: Size, path: Outline, d: &BoxDecoration) {
    let has_fill = d.gradient.is_some() || d.color.is_some();
    if has_fill {
        let layered = d.blend.is_some();
        if let Some(blend) = d.blend {
            push_layer_outline(cx, blend, path);
        }
        if let Some(gradient) = &d.gradient {
            if pebbles_foundation::log::dev_mode() {
                pebbles_foundation::log::trace(
                    pebbles_foundation::log::Cat::Gpu,
                    format!(
                        "paint gradient fill {:.0}×{:.0} @ {:.0},{:.0}",
                        size.width, size.height, rect.x0, rect.y0
                    ),
                );
            }
            let brush = gradient_brush(gradient, rect);
            fill_outline(cx, &brush, path);
        } else if let Some(color) = d.color {
            fill_outline(cx, color, path);
        }
        if layered {
            cx.scene.pop_layer();
        }
    }
    if let Some(image) = &d.image {
        let iw = image.image.width as f64;
        let ih = image.image.height as f64;
        if iw > 0.0 && ih > 0.0 {
            let (sx, sy) = match d.image_fit {
                ImageFit::Cover => {
                    let s = (size.width / iw).max(size.height / ih);
                    (s, s)
                }
                ImageFit::Contain => {
                    let s = (size.width / iw).min(size.height / ih);
                    (s, s)
                }
                ImageFit::Fill => (size.width / iw, size.height / ih),
                ImageFit::None => (1.0, 1.0),
            };
            let (dw, dh) = (iw * sx, ih * sy);
            let tx = rect.x0 + (size.width - dw) / 2.0;
            let ty = rect.y0 + (size.height - dh) / 2.0;
            let placement = Affine::translate((tx, ty)) * Affine::scale_non_uniform(sx, sy);
            if pebbles_foundation::log::dev_mode() {
                pebbles_foundation::log::trace(
                    pebbles_foundation::log::Cat::Gpu,
                    format!("paint image {}×{} (src)", image.image.width, image.image.height),
                );
            }
            push_layer_outline(cx, BlendMode::Normal, path);
            cx.scene.draw_image(image, placement);
            cx.scene.pop_layer();
        }
    }
}

/// Stroke a decoration's border (uniform strokes the outline; per-side strokes insets).
fn border_surface(cx: &mut PaintCx<'_>, rect: Rect, path: Outline, d: &BoxDecoration) {
    if let Some(border) = d.border {
        if border.is_uniform() {
            let side = border.top;
            if side.width > 0.0 {
                // Inside the box (CSS border-box, Flutter's `StrokeAlign.inside`): the stroke's outer
                // edge is the box edge, so the outline moves in by w/2 and each corner radius shrinks by w/2.
                stroke_outline(cx, &Stroke::new(side.width), side.color, deflate(path, side.width / 2.0));
            }
        } else {
            paint_side(
                cx,
                border.top,
                (rect.x0, rect.y0 + border.top.width / 2.0),
                (rect.x1, rect.y0 + border.top.width / 2.0),
            );
            paint_side(
                cx,
                border.bottom,
                (rect.x0, rect.y1 - border.bottom.width / 2.0),
                (rect.x1, rect.y1 - border.bottom.width / 2.0),
            );
            paint_side(
                cx,
                border.left,
                (rect.x0 + border.left.width / 2.0, rect.y0),
                (rect.x0 + border.left.width / 2.0, rect.y1),
            );
            paint_side(
                cx,
                border.right,
                (rect.x1 - border.right.width / 2.0, rect.y0),
                (rect.x1 - border.right.width / 2.0, rect.y1),
            );
        }
    }
}

/// Map an alignment (`-1..1` in each axis) to an absolute point within `rect`.
fn point_in(rect: Rect, a: Alignment) -> Point {
    Point::new(rect.x0 + (a.x + 1.0) / 2.0 * rect.width(), rect.y0 + (a.y + 1.0) / 2.0 * rect.height())
}

/// Build a peniko gradient positioned within `rect` from a [`Gradient`] spec.
pub(crate) fn gradient_brush(g: &Gradient, rect: Rect) -> peniko::Gradient {
    use peniko::Gradient as PGrad;
    match g {
        Gradient::Linear { begin, end, colors } => {
            PGrad::new_linear(point_in(rect, *begin), point_in(rect, *end)).with_stops(&colors[..])
        }
        Gradient::CssLinear { angle_deg, stops } => {
            let a = angle_deg.to_radians();
            let dir = (a.sin(), -a.cos());
            // The gradient line passes through the centre; its length makes the corners land on 0 % and 100 %.
            let half = (rect.width() * a.sin().abs() + rect.height() * a.cos().abs()) / 2.0;
            let c = rect.center();
            PGrad::new_linear(
                (c.x - dir.0 * half, c.y - dir.1 * half),
                (c.x + dir.0 * half, c.y + dir.1 * half),
            )
            .with_stops(&stops[..])
        }
        Gradient::Radial { center, radius, colors } => {
            let r = (rect.width().min(rect.height()) * radius) as f32;
            PGrad::new_radial(point_in(rect, *center), r).with_stops(&colors[..])
        }
        Gradient::Sweep { center, start_angle, end_angle, colors } => {
            // `center` offsets the pivot within the box (`-1..1` per axis); angles
            // are radians clockwise from the positive X axis.
            let pivot = point_in(rect, *center);
            PGrad::new_sweep(pivot, *start_angle as f32, *end_angle as f32).with_stops(&colors[..])
        }
    }
}

/// Stroke a single border edge as a straight line from `p0` to `p1`. Butt caps: the edge ends
/// exactly at the box (kurbo's `Stroke::new` defaults to round caps, which bled `width / 2`
/// past each corner and anti-aliased about a pixel outside a 1 px border).
fn paint_side(cx: &mut PaintCx<'_>, side: BorderSide, p0: (f64, f64), p1: (f64, f64)) {
    if side.width <= 0.0 {
        return;
    }
    let mut line = BezPath::new();
    line.move_to(p0);
    line.line_to(p1);
    cx.scene.stroke(&Stroke::new(side.width).with_caps(Cap::Butt), Affine::IDENTITY, side.color, None, &line);
}

#[cfg(test)]
mod tests {
    use kurbo::Shape as _;

    fn deco(shape: BoxShape) -> BoxDecoration {
        BoxDecoration { shape, radius: BorderRadius::all(6.0), ..BoxDecoration::new() }
    }

    fn outline_shape(o: Outline) -> (Option<Circle>, Option<kurbo::RoundedRect>, BezPath) {
        match o {
            Outline::Circle(c) => (Some(c), None, c.to_path(0.1)),
            Outline::RRect(r) => (None, Some(r), r.to_path(0.1)),
        }
    }

    #[test]
    fn pb3_css_shadow_sigma_is_half_the_blur_and_the_culling_reach_covers_three_sigma() {
        use crate::decoration::BoxShadow;
        let c = Color::from_rgba8(0, 0, 0, 80);
        let sh = BoxShadow::css(c, Offset::new(0.0, 4.0), 10.0, 2.0);
        assert_eq!(sh.blur_sigma(), 5.0);
        assert_eq!(BoxShadow::css(c, Offset::ZERO, 0.4, 0.0).blur_sigma(), 0.2, "blur under 1 px is exact");
        // Flutter's constructor keeps its own sigma.
        assert!((BoxShadow::new(c, Offset::ZERO, 10.0, 0.0).blur_sigma() - 6.2735).abs() < 1e-3);
        let b = RenderDecoratedBox::new(BoxDecoration { shadows: vec![sh], ..BoxDecoration::new() })
            .paint_bounds(Size::new(100.0, 50.0));
        // spread 2 + 3 sigma (15) past every edge, the box then moved by the offset (0, 4).
        assert!(b.x0 <= -17.0 && b.x1 >= 117.0 && b.y0 <= 4.0 - 17.0 && b.y1 >= 50.0 + 4.0 + 17.0, "{b:?}");
    }

    fn line(g: &Gradient, rect: Rect) -> (Point, Point) {
        match gradient_brush(g, rect).kind {
            peniko::GradientKind::Linear(l) => (l.start, l.end),
            k => panic!("not linear: {k:?}"),
        }
    }

    #[test]
    fn pb5_css_90_degrees_runs_left_to_right_across_the_box() {
        let g = Gradient::css_linear(90.0, [(None, Color::BLACK), (None, Color::WHITE)]);
        let (a, b) = line(&g, Rect::new(0.0, 0.0, 200.0, 50.0));
        assert!((a.x - 0.0).abs() < 1e-6 && (a.y - 25.0).abs() < 1e-6, "{a:?}");
        assert!((b.x - 200.0).abs() < 1e-6 && (b.y - 25.0).abs() < 1e-6, "{b:?}");
    }

    #[test]
    fn pb5_css_45_degrees_puts_the_ends_on_the_magic_corners() {
        let g = Gradient::css_linear(45.0, [(None, Color::BLACK), (None, Color::WHITE)]);
        // 200 x 100: half length (200 + 100) * sin45 / 2 = 106.066, centre (100, 50).
        let (a, b) = line(&g, Rect::new(0.0, 0.0, 200.0, 100.0));
        assert!((a.x - 25.0).abs() < 1e-6 && (a.y - 125.0).abs() < 1e-6, "{a:?}");
        assert!((b.x - 175.0).abs() < 1e-6 && (b.y + 25.0).abs() < 1e-6, "{b:?}");
        // The rect's own origin is honoured.
        let (a, _) = line(&g, Rect::new(10.0, 20.0, 210.0, 120.0));
        assert!((a.x - 35.0).abs() < 1e-6 && (a.y - 145.0).abs() < 1e-6, "{a:?}");
    }

    #[test]
    fn pb5_stop_offsets_pass_through_and_missing_ones_fill_in() {
        let offsets = |g: Gradient| {
            gradient_brush(&g, Rect::new(0.0, 0.0, 10.0, 10.0))
                .stops
                .iter()
                .map(|s| s.offset)
                .collect::<Vec<_>>()
        };
        let c = Color::BLACK;
        assert_eq!(
            offsets(Gradient::css_linear(0.0, [(Some(0.0), c), (Some(0.2), c), (Some(1.0), c)])),
            vec![0.0, 0.2, 1.0]
        );
        assert_eq!(
            offsets(Gradient::css_linear(0.0, [(None, c), (None, c), (None, c), (None, c)])),
            vec![0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0]
        );
        assert_eq!(
            offsets(Gradient::css_linear(0.0, [(Some(0.5), c), (Some(0.2), c), (None, c)])),
            vec![0.5, 0.5, 1.0],
            "never goes backwards"
        );
    }

    #[test]
    fn pb3_spread_follows_the_css_corner_rule() {
        use crate::decoration::BoxShadow;
        let sh = |spread| BoxShadow::css(Color::BLACK, Offset::ZERO, 0.0, spread);
        assert_eq!(sh(4.0).spread_radius(8.0), 12.0, "radius 8 + spread 4");
        assert_eq!(sh(4.0).spread_radius(0.0), 0.0, "a square corner stays square");
        assert_eq!(sh(-4.0).spread_radius(2.0), 0.0, "never below 0");
        // r < s: r + s(1 + (r/s - 1)^3) = 2 + 4 (1 - 0.125) = 5.5
        assert!((sh(4.0).spread_radius(2.0) - 5.5).abs() < 1e-9);
    }

    #[test]
    fn outline_keeps_circle_primitive() {
        let rect = Rect::new(0.0, 0.0, 40.0, 40.0);
        let (c, _, _) = outline_shape(outline(&deco(BoxShape::Circle), Size::new(40.0, 40.0), rect).0);
        assert_eq!(c, Some(Circle::new((20.0, 20.0), 20.0)));
    }

    #[test]
    fn outline_keeps_rounded_rect_primitive() {
        let rect = Rect::new(0.0, 0.0, 60.0, 30.0);
        let (_, r, _) = outline_shape(outline(&deco(BoxShape::Rectangle), Size::new(60.0, 30.0), rect).0);
        assert_eq!(r, Some(rect.to_rounded_rect(6.0)));
    }

    #[test]
    fn outline_path_matches_previous_bezpath() {
        let rect = Rect::new(0.0, 0.0, 40.0, 40.0);
        let (_, _, circle) = outline_shape(outline(&deco(BoxShape::Circle), Size::new(40.0, 40.0), rect).0);
        assert_eq!(circle, Circle::new((20.0, 20.0), 20.0).to_path(0.1));
        let (_, _, rr) = outline_shape(outline(&deco(BoxShape::Rectangle), Size::new(40.0, 40.0), rect).0);
        assert_eq!(rr, rect.to_rounded_rect(6.0).to_path(0.1));
    }

    use super::*;
    use crate::decoration::{Border, BorderRadius, image_from_rgba8};
    use crate::paint::Scene;
    use crate::paint::display_list::{Geometry, Op};
    use crate::text::TextEnv;
    use crate::tree::RenderTree;
    use pebbles_foundation::Color;

    /// Paint one 100×50 `RenderDecoratedBox` and return its ops.
    fn ops_of(d: BoxDecoration) -> Vec<Op> {
        let mut tree = RenderTree::new();
        let id = tree.insert(Box::new(RenderDecoratedBox::new(d)));
        tree.root = Some(id);
        let mut text = TextEnv::new();
        tree.layout(&mut text, BoxConstraints::tight(Size::new(100.0, 50.0)));
        let mut scene = Scene::new();
        tree.paint(&mut text, &mut scene);
        scene.ops().to_vec()
    }

    fn decoration(shape: BoxShape) -> BoxDecoration {
        BoxDecoration::new()
            .color(Color::from_rgba8(200, 0, 0, 255))
            .radius(BorderRadius::all(8.0))
            .border(Border::all(BorderSide::new(Color::from_rgba8(0, 0, 0, 255), 2.0)))
            .image(image_from_rgba8(2, 2, vec![255; 16]))
            .shape(shape)
    }

    fn geometries(ops: &[Op]) -> Vec<(&'static str, &Geometry)> {
        ops.iter()
            .filter_map(|op| match op {
                Op::Fill { shape, .. } => Some(("fill", shape)),
                Op::Stroke { shape, .. } => Some(("stroke", shape)),
                Op::PushLayer { clip, .. } => Some(("layer", clip)),
                _ => None,
            })
            .collect()
    }

    /// A per-side border edge ends at the box: butt caps (Skia / CSS), not kurbo's default
    /// round caps, whose half-width overhang anti-aliased about a pixel past each corner.
    #[test]
    fn per_side_border_edges_are_butt_capped_within_the_box() {
        let black = Color::from_rgba8(0, 0, 0, 255);
        let side = BorderSide::new(black, 1.0);
        let ops =
            ops_of(BoxDecoration::new().border(Border::only(side, BorderSide::NONE, side, BorderSide::NONE)));
        let strokes: Vec<_> = ops
            .iter()
            .filter_map(|op| match op {
                Op::Stroke { style, shape, .. } => Some((style, shape)),
                _ => None,
            })
            .collect();
        assert_eq!(strokes.len(), 2, "top and bottom edges: {ops:?}");
        for (style, shape) in strokes {
            assert_eq!((style.start_cap, style.end_cap), (Cap::Butt, Cap::Butt));
            let b = shape.bounding_box();
            assert!(b.x0 >= 0.0 && b.x1 <= 100.0, "edge stays within the box: {b:?}");
        }
    }

    #[test]
    fn decoration_records_shape_primitives() {
        let ops = ops_of(decoration(BoxShape::Rectangle));
        let g = geometries(&ops);
        for kind in ["fill", "stroke", "layer"] {
            assert!(
                g.iter().any(|(k, s)| *k == kind && matches!(s, Geometry::RoundedRect(_))),
                "rectangle {kind} is not a RoundedRect: {g:?}"
            );
        }
        let ops = ops_of(decoration(BoxShape::Circle));
        let g = geometries(&ops);
        for kind in ["fill", "stroke", "layer"] {
            assert!(
                g.iter().any(|(k, s)| *k == kind && matches!(s, Geometry::Circle(_))),
                "circle {kind} is not a Circle: {g:?}"
            );
        }
    }
}
