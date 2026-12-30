//! [`RenderDecoratedBox`] — paints a [`BoxDecoration`] (shadows, background,
//! border, rounded corners) behind and around its child.

use kurbo::{Affine, BezPath, Cap, Circle, Point, Shape, Stroke};
use pebbles_foundation::{Alignment, Axis, Color, Offset, Rect, Size};
use peniko::{Extend, Fill};

use crate::constraints::BoxConstraints;
use crate::corner::{CornerShape, ShapedRect};
use crate::decoration::{
    BackgroundPaint, BlendMode, Border, BorderSide, BorderStyle, BoxDecoration, BoxShape, DecorationImage,
    Gradient, GradientPaint, ImageRepeat, TileMode,
};
use crate::object::RenderObject;
use crate::paint::display_list::BlurStyle;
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
        // Drop shadows (and outlines, and borders aligned outside) draw OUTSIDE the layout rect — grow the culling bounds by
        // each shadow's worst-case reach (offset + spread + blur falloff), or a
        // just-offscreen card's shadow would pop instead of bleeding into view.
        let mut r = Rect::from_origin_size((0.0, 0.0), size);
        for d in std::iter::once(&self.decoration).chain(self.foreground.as_ref()) {
            if let Some(b) = &d.border {
                r = r.union(Rect::new(
                    -b.left.outset(),
                    -b.top.outset(),
                    size.width + b.right.outset(),
                    size.height + b.bottom.outset(),
                ));
            }
            let ring = d.outline_reach();
            r = r.union(Rect::new(-ring, -ring, size.width + ring, size.height + ring));
            for s in d.shadows.iter().filter(|s| !s.inset) {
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
        // CSS never draws a shadow inside its box: where the fill lets one see it, it is cut out there.
        let hollow = d.shadows.iter().any(|s| !s.inset && s.sigma.is_some()) && !covers(d);
        if hollow {
            let reach = |s: &crate::decoration::BoxShadow| {
                3.0 * s.blur_sigma() + s.spread.max(0.0) + s.offset.x.abs().max(s.offset.y.abs())
            };
            let far = d.shadows.iter().filter(|s| !s.inset).map(reach).fold(0.0, f64::max);
            cx.scene.push_layer(
                Fill::NonZero,
                BlendMode::Normal,
                1.0,
                Affine::IDENTITY,
                &rect.inflate(far + 1.0, far + 1.0),
            );
        }
        for shadow in d.shadows.iter().filter(|s| !s.inset) {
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
            if let Outline::Shaped(s) = path {
                let at = Affine::translate((shadow.offset.x, shadow.offset.y));
                shaped_shadow(
                    cx,
                    at,
                    shadow.color,
                    ShapedRect { offset: -shadow.spread, ..s },
                    shadow.blur_sigma(),
                );
                continue;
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

        if hollow {
            push_layer_outline(
                cx,
                peniko::BlendMode::new(peniko::Mix::Normal, peniko::Compose::DestOut),
                path,
            );
            fill_outline(cx, Color::BLACK, None, path);
            cx.scene.pop_layer();
            cx.scene.pop_layer();
        }

        // 2. Background fill + image.
        fill_surface(cx, rect, size, path, d);
        inner_shadows(cx, path, d);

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
            inner_shadows(cx, fg_path, fg);
            border_surface(cx, rect, fg_path, fg);
        }

        // 6. The outlines, over all of it.
        for d in std::iter::once(d).chain(self.foreground.as_ref()) {
            ring_around(cx, outline(d, size, rect).0, d);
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
    /// Corners other than round ones: no primitive of the renderer, so a path.
    Shaped(ShapedRect),
}

/// The outline for a decoration, plus an equivalent corner radius for shadows.
fn outline(d: &BoxDecoration, size: Size, rect: Rect) -> (Outline, f64) {
    match d.shape {
        BoxShape::Circle => {
            let r = size.width.min(size.height) / 2.0;
            let center = Point::new(rect.x0 + size.width / 2.0, rect.y0 + size.height / 2.0);
            (Outline::Circle(Circle::new(center, r)), r)
        }
        BoxShape::Rectangle => {
            let round = rect.to_rounded_rect(d.radius.to_radii());
            let square = round.radii().as_single_radius() == Some(0.0);
            let path = if d.corner_shape == CornerShape::Round || square {
                Outline::RRect(round)
            } else {
                Outline::Shaped(ShapedRect { rect, radii: round.radii(), shape: d.corner_shape, offset: 0.0 })
            };
            (path, d.radius.max())
        }
    }
}

/// Fill `o` with `brush` (kurbo `Shape` is not dyn-compatible, hence the `match`).
fn fill_outline<'b>(
    cx: &mut PaintCx<'_>,
    brush: impl Into<peniko::BrushRef<'b>>,
    turn: Option<Affine>,
    o: Outline,
) {
    match o {
        Outline::RRect(r) => cx.scene.fill(Fill::NonZero, Affine::IDENTITY, brush, turn, &r),
        Outline::Circle(c) => cx.scene.fill(Fill::NonZero, Affine::IDENTITY, brush, turn, &c),
        Outline::Shaped(s) => cx.scene.fill(Fill::NonZero, Affine::IDENTITY, brush, turn, &s.path()),
    }
}

/// `o` moved inward by `d` on every side (outward when negative), corner radii changed with it: never below 0,
/// and a square corner stays square.
fn deflate(o: Outline, d: f64) -> Outline {
    match o {
        Outline::Circle(c) => Outline::Circle(Circle::new(c.center, (c.radius - d).max(0.0))),
        Outline::Shaped(s) => Outline::Shaped(ShapedRect { offset: s.offset + d, ..s }),
        Outline::RRect(r) => {
            let (b, q) = (r.rect(), r.radii());
            let rect = Rect::new(b.x0 + d, b.y0 + d, (b.x1 - d).max(b.x0 + d), (b.y1 - d).max(b.y0 + d));
            let corner = |r: f64| if r > 0.0 { (r - d).max(0.0) } else { 0.0 };
            let radii = kurbo::RoundedRectRadii::new(
                corner(q.top_left),
                corner(q.top_right),
                corner(q.bottom_right),
                corner(q.bottom_left),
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
    // A square corner stays square, as in CSS and Flutter (kurbo's strokes round it off).
    let stroke = &stroke.clone().with_join(kurbo::Join::Miter);
    match o {
        Outline::RRect(r) => cx.scene.stroke(stroke, Affine::IDENTITY, brush, None, &r),
        Outline::Circle(c) => cx.scene.stroke(stroke, Affine::IDENTITY, brush, None, &c),
        // The room between its two edges: they keep their distance, which the edges of a stroked corner do not.
        Outline::Shaped(s) => {
            let edge = |by: f64| ShapedRect { offset: s.offset + by, ..s };
            let (outer, inner) = (edge(-stroke.width / 2.0), edge(stroke.width / 2.0));
            let mut ring = outer.path();
            let hole = inner.bounds();
            if hole.width() > 0.0 && hole.height() > 0.0 {
                ring.extend(inner.path());
            }
            cx.scene.fill(Fill::EvenOdd, Affine::IDENTITY, brush, None, &ring);
        }
    }
}

/// The blurred area of a box with shaped corners.
fn shaped_shadow(cx: &mut PaintCx<'_>, at: Affine, color: Color, s: ShapedRect, sigma: f64) {
    let path = s.path();
    if sigma > 0.0 {
        cx.scene.fill_blurred(Fill::NonZero, at, color, &path, sigma as f32, BlurStyle::Normal);
    } else {
        cx.scene.fill(Fill::NonZero, at, color, None, &path);
    }
}

/// Push a layer clipped to `o`.
fn push_layer_outline(cx: &mut PaintCx<'_>, blend: impl Into<peniko::BlendMode>, o: Outline) {
    match o {
        Outline::RRect(r) => cx.scene.push_layer(Fill::NonZero, blend, 1.0, Affine::IDENTITY, &r),
        Outline::Circle(c) => cx.scene.push_layer(Fill::NonZero, blend, 1.0, Affine::IDENTITY, &c),
        Outline::Shaped(s) => cx.scene.push_layer(Fill::NonZero, blend, 1.0, Affine::IDENTITY, &s.path()),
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
            let (brush, turn) = gradient_brush(gradient, rect);
            fill_outline(cx, &brush, turn, path);
        } else if let Some(color) = d.color {
            fill_outline(cx, color, None, path);
        }
        if layered {
            cx.scene.pop_layer();
        }
    }
    if let Some(image) = &d.image {
        paint_image(cx, rect, path, d, image);
    }
    for b in &d.backgrounds {
        if let Some(blend) = b.blend {
            push_layer_outline(cx, blend, path);
        }
        match &b.paint {
            BackgroundPaint::Color(color) => fill_outline(cx, *color, None, path),
            BackgroundPaint::Gradient(gradient) => {
                let (brush, turn) = gradient_brush(gradient, rect);
                fill_outline(cx, &brush, turn, path);
            }
            BackgroundPaint::Image(image) => paint_image(cx, rect, path, d, image),
        }
        if b.blend.is_some() {
            cx.scene.pop_layer();
        }
    }
}

/// The path of `o`, from the left end of its top side clockwise.
fn line_of(o: Outline) -> BezPath {
    match o {
        Outline::RRect(r) => from_the_top(r),
        Outline::Circle(c) => c.to_path(0.1),
        Outline::Shaped(s) => s.path(),
    }
}

/// The decoration's `outline`, its distance away from the box.
fn ring_around(cx: &mut PaintCx<'_>, path: Outline, d: &BoxDecoration) {
    let Some(side) = d.outline.filter(|o| o.drawn() > 0.0) else { return };
    let side = cx.line_scale().map_or(side, |k| side.zoomed(k));
    let (from, w) = (d.outline_offset, side.width);
    // Far inside a small box there is no room for it.
    let hole = match deflate(path, -from) {
        Outline::RRect(r) => r.rect(),
        Outline::Circle(c) => c.bounding_box(),
        Outline::Shaped(s) => s.bounds(),
    };
    if from < 0.0 && (hole.width() <= 0.0 || hole.height() <= 0.0) {
        return;
    }
    let ring = |cx: &mut PaintCx<'_>, a: f64, b: f64| {
        let mut area = line_of(deflate(path, -(from + b)));
        area.extend(line_of(deflate(path, -(from + a))));
        cx.scene.fill(Fill::EvenOdd, Affine::IDENTITY, side.color, None, &area);
    };
    if let Some(line) = side.double_line() {
        ring(cx, w - line, w);
        ring(cx, 0.0, line);
    } else if matches!(side.style, BorderStyle::Dashed | BorderStyle::Dotted) {
        let at = deflate(path, -(from + w / 2.0));
        if let Outline::RRect(r) = at
            && r.radii().as_single_radius() == Some(0.0)
        {
            let side = BorderSide { stroke_align: BorderSide::CENTER, ..side };
            border_lines(cx, r.rect(), at, Border::all(side));
            return;
        }
        let line = line_of(at);
        let stroke = dashes(&side, line.perimeter(0.1), true);
        cx.scene.stroke(&stroke, Affine::IDENTITY, side.color, None, &line);
    } else {
        ring(cx, 0.0, w);
    }
}

/// Whether nothing under the box shows through its fill.
fn covers(d: &BoxDecoration) -> bool {
    d.color.is_some_and(|c| c.components[3] >= 1.0) && d.blend.is_none()
}

/// The shadows that fall into the box: over its fill, under its border and its child (CSS `inset`). The last in the
/// list lies on top, as with the shadows around it.
fn inner_shadows(cx: &mut PaintCx<'_>, path: Outline, d: &BoxDecoration) {
    if d.shadows.iter().all(|s| !s.inset) {
        return;
    }
    // Inside the border, whose corners are that much smaller.
    let room = d.border.map_or(0.0, |b| if b.is_uniform() { b.top.inset() } else { 0.0 });
    let inside = deflate(path, room);
    let (area, corner) = match inside {
        Outline::RRect(r) => {
            let c = r.radii();
            (r.rect(), c.top_left.max(c.top_right).max(c.bottom_right).max(c.bottom_left))
        }
        Outline::Circle(c) => (c.bounding_box(), c.radius),
        Outline::Shaped(s) => (s.bounds(), 0.0),
    };
    if area.width() <= 0.0 || area.height() <= 0.0 {
        return;
    }
    for s in d.shadows.iter().filter(|s| s.inset) {
        // Everything but the lit part, whose edge is blurred.
        let lit = area.inflate(-s.spread, -s.spread) + s.offset;
        push_layer_outline(cx, BlendMode::Normal, inside);
        fill_outline(cx, s.color, None, inside);
        if lit.width() > 0.0 && lit.height() > 0.0 {
            let cut = peniko::BlendMode::new(peniko::Mix::Normal, peniko::Compose::DestOut);
            push_layer_outline(cx, cut, inside);
            if let Outline::Shaped(edge) = inside {
                let at = Affine::translate((s.offset.x, s.offset.y));
                let lit = ShapedRect { offset: edge.offset + s.spread, ..edge };
                shaped_shadow(cx, at, Color::BLACK, lit, s.blur_sigma());
            } else {
                let corner = (corner - s.spread).max(0.0);
                cx.scene.draw_blurred_rounded_rect(
                    Affine::IDENTITY,
                    lit,
                    Color::BLACK,
                    corner,
                    s.blur_sigma(),
                );
            }
            cx.scene.pop_layer();
        }
        cx.scene.pop_layer();
    }
}

/// Paint a decoration's picture, clipped to the box (Flutter `paintImage`).
fn paint_image(cx: &mut PaintCx<'_>, rect: Rect, path: Outline, d: &BoxDecoration, p: &DecorationImage) {
    let natural = (f64::from(p.image.image.width), f64::from(p.image.image.height));
    let opacity = p.opacity.clamp(0.0, 1.0) as f32;
    if natural.0 <= 0.0 || natural.1 <= 0.0 || opacity.is_nan() || opacity <= 0.0 {
        return;
    }
    if pebbles_foundation::log::dev_mode() {
        pebbles_foundation::log::trace(
            pebbles_foundation::log::Cat::Gpu,
            format!("paint image {}×{} (src)", natural.0, natural.1),
        );
    }
    let faded;
    let image = if opacity < 1.0 {
        faded = p.image.clone().multiply_alpha(opacity);
        &faded
    } else {
        &p.image
    };
    push_layer_outline(cx, BlendMode::Normal, path);
    // What of the box the picture covers.
    let area = if let Some(slice) = p.center_slice {
        cx.scene.draw_image_nine(image, slice, rect, Affine::IDENTITY);
        rect
    } else {
        // The picture's size in logical pixels, which `None` and `ScaleDown` start from.
        let per = if p.scale.is_finite() && p.scale > 0.0 { p.scale } else { 1.0 };
        let own = (natural.0 / per, natural.1 / per);
        let (kx, ky) = p.fit.unwrap_or(d.image_fit).scale(own, (rect.width(), rect.height()));
        let (sx, sy) = (kx / per, ky / per);
        let (dw, dh) = (natural.0 * sx, natural.1 * sy);
        let tx = rect.x0 + (rect.width() - dw) * (p.alignment.x + 1.0) / 2.0 + p.offset.x;
        let ty = rect.y0 + (rect.height() - dh) * (p.alignment.y + 1.0) / 2.0 + p.offset.y;
        let placement = Affine::translate((tx, ty)) * Affine::scale_non_uniform(sx, sy);
        let (x, y) = match p.repeat {
            ImageRepeat::NoRepeat => (false, false),
            ImageRepeat::RepeatX => (true, false),
            ImageRepeat::RepeatY => (false, true),
            ImageRepeat::Repeat => (true, true),
        };
        let area = Rect::new(
            if x { rect.x0 } else { tx },
            if y { rect.y0 } else { ty },
            if x { rect.x1 } else { tx + dw },
            if y { rect.y1 } else { ty + dh },
        );
        if p.repeat == ImageRepeat::NoRepeat {
            cx.scene.draw_image(image, placement);
        } else {
            // One fill whose brush repeats, so a small tile costs no more than a large one.
            let extend = |on| if on { Extend::Repeat } else { Extend::Pad };
            let tiled = image.clone().with_x_extend(extend(x)).with_y_extend(extend(y));
            cx.scene.fill(Fill::NonZero, Affine::IDENTITY, &tiled, Some(placement), &area);
        }
        area
    };
    if let Some((color, blend)) = p.color_filter {
        cx.scene.push_layer(Fill::NonZero, blend, 1.0, Affine::IDENTITY, &area);
        // Fades with the picture.
        cx.scene.fill(Fill::NonZero, Affine::IDENTITY, color.multiply_alpha(opacity), None, &area);
        cx.scene.pop_layer();
    }
    cx.scene.pop_layer();
}

/// Stroke a decoration's border (uniform strokes the outline; per-side strokes insets).
fn border_surface(cx: &mut PaintCx<'_>, rect: Rect, path: Outline, d: &BoxDecoration) {
    let Some(mut border) = d.border else { return };
    if let Some(k) = cx.line_scale() {
        border = Border::only(
            border.top.zoomed(k),
            border.right.zoomed(k),
            border.bottom.zoomed(k),
            border.left.zoomed(k),
        );
    }
    let Some(gradient) = &d.border_gradient else {
        border_lines(cx, rect, path, border);
        return;
    };
    // The lines as a stencil, then the gradient where they are.
    let whole = |s: BorderSide| BorderSide { color: Color::BLACK, ..s };
    let stencil =
        Border::only(whole(border.top), whole(border.right), whole(border.bottom), whole(border.left));
    let out = [border.top, border.right, border.bottom, border.left]
        .map(|s| s.outset())
        .into_iter()
        .fold(0.0, f64::max);
    let reach = Outline::RRect(rect.inflate(out, out).to_rounded_rect(0.0));
    push_layer_outline(cx, BlendMode::Normal, reach);
    border_lines(cx, rect, path, stencil);
    let within = peniko::BlendMode::new(peniko::Mix::Normal, peniko::Compose::SrcIn);
    push_layer_outline(cx, within, reach);
    let (brush, turn) = gradient_brush(gradient, rect);
    fill_outline(cx, &brush, turn, reach);
    cx.scene.pop_layer();
    cx.scene.pop_layer();
}

/// The lines of `border`, each in its side's colour.
fn border_lines(cx: &mut PaintCx<'_>, rect: Rect, path: Outline, border: Border) {
    {
        let side = border.top;
        // Dashes run on around round corners. Straight sides are dashed one by one: a corner holds a dash of both.
        let square = matches!(path, Outline::RRect(r) if r.radii().as_single_radius() == Some(0.0));
        let broken = matches!(side.style, BorderStyle::Dashed | BorderStyle::Dotted);
        if border.is_uniform() && !(square && broken) {
            // By default inside the box (CSS border-box, Flutter's `strokeAlignInside`): the outline
            // moves in by w/2 and each corner radius shrinks by w/2; an outside line moves out.
            let outer = side.inset() - side.width;
            if side.drawn() <= 0.0 {
            } else if let Some(line) = side.double_line() {
                for at in [outer + line / 2.0, outer + side.width - line / 2.0] {
                    stroke_outline(cx, &Stroke::new(line), side.color, deflate(path, at));
                }
            } else if broken {
                let line = line_of(deflate(path, outer + side.width / 2.0));
                let stroke = dashes(&side, line.perimeter(0.1), true);
                cx.scene.stroke(&stroke, Affine::IDENTITY, side.color, None, &line);
            } else {
                let at = outer + side.width / 2.0;
                stroke_outline(cx, &Stroke::new(side.width), side.color, deflate(path, at));
            }
        } else if !square || sides_meet_in_two_colors(&border) {
            sides_around_corners(cx, path, border);
        } else {
            // The middle of each line, from the box's edge inwards; the lines reach over what lies outside.
            let mid = |side: BorderSide| side.inset() - side.drawn() / 2.0;
            let (top, right, bottom, left) =
                (border.top.outset(), border.right.outset(), border.bottom.outset(), border.left.outset());
            let (x0, x1, y0, y1) = (rect.x0 - left, rect.x1 + right, rect.y0 - top, rect.y1 + bottom);
            // The inner line of a double side stops at the inner lines beside it.
            let trim = |side: BorderSide| side.double_line().map_or(0.0, |line| side.width - line);
            let (tt, tr, tb, tl) =
                (trim(border.top), trim(border.right), trim(border.bottom), trim(border.left));
            let y = rect.y0 + mid(border.top);
            paint_side(cx, border.top, (x0, y), (x1, y), 1.0, (tl, tr));
            let y = rect.y1 - mid(border.bottom);
            paint_side(cx, border.bottom, (x0, y), (x1, y), -1.0, (tl, tr));
            let x = rect.x0 + mid(border.left);
            paint_side(cx, border.left, (x, y0), (x, y1), 1.0, (tt, tb));
            let x = rect.x1 - mid(border.right);
            paint_side(cx, border.right, (x, y0), (x, y1), -1.0, (tt, tb));
        }
    }
}

/// A box whose border has sides of its own (a width, a colour, a line) and corners that aren't square: the sides follow the corners and
/// meet on the line from the border's outer corner to its inner one, as in CSS. (Flutter paints no such border at all.)
struct Corners {
    rect: Rect,
    radii: [f64; 4],
    shape: CornerShape,
    /// Top, right, bottom, left.
    sides: [BorderSide; 4],
}

impl Corners {
    fn new(o: Outline, border: Border) -> Self {
        let list = |q: kurbo::RoundedRectRadii| [q.top_left, q.top_right, q.bottom_right, q.bottom_left];
        let (rect, radii, shape) = match o {
            Outline::RRect(r) => (r.rect(), list(r.radii()), CornerShape::Round),
            Outline::Circle(c) => (c.bounding_box(), [c.radius; 4], CornerShape::Round),
            Outline::Shaped(s) => (s.rect, list(s.radii), s.shape),
        };
        Corners { rect, radii, shape, sides: [border.top, border.right, border.bottom, border.left] }
    }

    /// How far in from the box's edge the border is at `part` of its width (0 its outer edge, 1 its inner one), on each side.
    fn depth(&self, part: f64) -> [f64; 4] {
        self.sides.map(|s| s.inset() - s.drawn() * (1.0 - part))
    }

    /// The corners of the box, and for each the way along its first side and along its second (clockwise), and which sides they are.
    fn corners(rect: Rect) -> [(Point, kurbo::Vec2, kurbo::Vec2, usize, usize); 4] {
        let v = kurbo::Vec2::new;
        [
            (Point::new(rect.x0, rect.y0), v(0.0, 1.0), v(1.0, 0.0), 3, 0),
            (Point::new(rect.x1, rect.y0), v(-1.0, 0.0), v(0.0, 1.0), 0, 1),
            (Point::new(rect.x1, rect.y1), v(0.0, -1.0), v(-1.0, 0.0), 1, 2),
            (Point::new(rect.x0, rect.y1), v(1.0, 0.0), v(0.0, -1.0), 2, 3),
        ]
    }

    /// The outline of the border at `part` of its width. Between sides of different widths a round corner is a piece of an ellipse.
    fn contour(&self, part: f64) -> BezPath {
        let d = self.depth(part);
        let r = self.rect;
        let inner = Rect::new(
            r.x0 + d[3],
            r.y0 + d[0],
            (r.x1 - d[1]).max(r.x0 + d[3]),
            (r.y1 - d[2]).max(r.y0 + d[0]),
        );
        if self.shape != CornerShape::Round {
            let q: Vec<f64> = Self::corners(r)
                .iter()
                .zip(self.radii)
                .map(|(c, r)| if r > 0.0 { (r - (d[c.3] + d[c.4]) / 2.0).max(0.0) } else { 0.0 })
                .collect();
            if d.iter().all(|x| *x == d[0]) {
                let radii =
                    kurbo::RoundedRectRadii::new(self.radii[0], self.radii[1], self.radii[2], self.radii[3]);
                return ShapedRect { rect: r, radii, shape: self.shape, offset: d[0] }.path();
            }
            let radii = kurbo::RoundedRectRadii::new(q[0], q[1], q[2], q[3]);
            return ShapedRect { rect: inner, radii, shape: self.shape, offset: 0.0 }.path();
        }
        const K: f64 = 0.552_284_749_830_793_4;
        let corners: Vec<_> = Self::corners(inner)
            .into_iter()
            .zip(self.radii)
            .map(|((at, back, on, first, second), radius)| {
                // Along the first side the corner is less the second side's width, and the other way round.
                let (a, b) = (radius - d[second], radius - d[first]);
                if radius <= 0.0 || a <= 0.0 || b <= 0.0 {
                    return (at, None);
                }
                (at + on * b, Some((at + back * a, at + back * a * (1.0 - K), at + on * b * (1.0 - K))))
            })
            .collect();
        // From the left end of the top side, where the first dash is.
        let mut path = BezPath::new();
        path.move_to(corners[0].0);
        for (end, bend) in [corners[1], corners[2], corners[3], corners[0]] {
            match bend {
                Some((from, p, q)) => {
                    path.line_to(from);
                    path.curve_to(p, q, end);
                }
                None => path.line_to(end),
            }
        }
        path.close_path();
        path
    }

    /// The part of the border that is `side`'s: up to the lines through the corners, which end past the inner edge's corners. `more`: how
    /// far it reaches over the lines at its two ends.
    fn part(&self, side: usize, more: (f64, f64)) -> BezPath {
        let (out, inn) = (self.depth(0.0), self.depth(1.0));
        let c = Self::corners(self.rect);
        let end = |i: usize| {
            let (at, back, on, first, second) = c[i];
            // From the corner of the outer edge to the one of the inner edge.
            let place = |d: &[f64; 4]| at + back * d[second] + on * d[first];
            let (from, to) = (place(&out), place(&inn));
            let way = to - from;
            // The inner corner takes this much of each side; the line goes on until it is past it.
            let (a, b) = ((self.radii[i] - inn[second]).max(0.0), (self.radii[i] - inn[first]).max(0.0));
            let (along, across) = (way.dot(back), way.dot(on));
            let past = if self.shape == CornerShape::Round {
                // Where it meets the chord of the corner.
                let k = along * b + across * a;
                if k > 0.0 { a * b / k } else { 0.0 }
            } else {
                let k = |room: f64, step: f64| if step > 0.0 { room / step } else { f64::INFINITY };
                let k = k(a, along).min(k(b, across));
                if k.is_finite() { k } else { 0.0 }
            };
            (from, to + way * past)
        };
        let (start, stop) = (end(side), end((side + 1) % 4));
        let on = c[side].2;
        let mut path = BezPath::new();
        path.move_to(start.0 - on * more.0);
        path.line_to(stop.0 + on * more.1);
        path.line_to(stop.1 + on * more.1);
        path.line_to(start.1 - on * more.0);
        path.close_path();
        path
    }

    /// `side` of a box with square corners, its ends on a slant, or straight where the next side covers them.
    fn bar(&self, side: usize, before: bool, after: bool) -> BezPath {
        let (out, inn) = (self.depth(0.0), self.depth(1.0));
        let c = Self::corners(self.rect);
        let place = |i: usize, d: &[f64; 4]| {
            let (at, back, on, first, second) = c[i];
            at + back * d[second] + on * d[first]
        };
        let next = (side + 1) % 4;
        let (a, b) = (place(side, &out), place(next, &out));
        let deep = c[side].1 * (inn[side] - out[side]);
        let mut path = BezPath::new();
        path.move_to(a);
        path.line_to(b);
        path.line_to(if after { b + deep } else { place(next, &inn) });
        path.line_to(if before { a + deep } else { place(side, &inn) });
        path.close_path();
        path
    }
}

/// Whether two unbroken sides of different colours share a corner, where they meet on a slant.
fn sides_meet_in_two_colors(b: &Border) -> bool {
    let sides = [b.top, b.right, b.bottom, b.left];
    let plain = |s: &BorderSide| matches!(s.style, BorderStyle::Solid | BorderStyle::None);
    let shown = |s: &BorderSide| s.drawn() > 0.0;
    sides.iter().all(plain)
        && (0..4).any(|i| {
            let (a, b) = (sides[i], sides[(i + 1) % 4]);
            shown(&a) && shown(&b) && a.color != b.color
        })
}

/// The lines of a border whose sides differ: around the corners, and meeting on a slant.
fn sides_around_corners(cx: &mut PaintCx<'_>, path: Outline, border: Border) {
    let b = Corners::new(path, border);
    let ring = |from: f64, to: f64| {
        let mut ring = b.contour(from);
        ring.extend(b.contour(to));
        ring
    };
    let shown = |s: &BorderSide| s.drawn() > 0.0;
    let solid = |s: &BorderSide| {
        s.style == BorderStyle::Solid || s.double_line().is_none() && s.style == BorderStyle::Double
    };
    let first = b.sides.iter().find(|s| shown(s));
    let Some(first) = first else { return };
    // One colour: one ring, however wide each side is.
    if b.sides.iter().filter(|s| shown(s)).all(|s| s.color == first.color && solid(s)) {
        cx.scene.fill(Fill::EvenOdd, Affine::IDENTITY, first.color, None, &ring(0.0, 1.0));
        return;
    }
    // Two edges that meet let the background through. So a side reaches a little under the next one, which covers it again; not if one
    // could see that.
    let opaque = |i: usize| b.sides[i].color.components[3] >= 1.0 && solid(&b.sides[i]);
    for i in 0..4 {
        let side = b.sides[i];
        if !shown(&side) {
            continue;
        }
        let over = |next: usize| {
            if next > i && shown(&b.sides[next]) && opaque(next) && opaque(i) { SEAM } else { 0.0 }
        };
        let (before, after) = (over((i + 3) % 4), over((i + 1) % 4));
        if b.radii == [0.0; 4] && solid(&side) {
            cx.scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                side.color,
                None,
                &b.bar(i, before > 0.0, after > 0.0),
            );
            continue;
        }
        let part = b.part(i, (before, after));
        cx.scene.push_layer(Fill::NonZero, BlendMode::Normal, 1.0, Affine::IDENTITY, &part);
        if side.double_line().is_some() {
            for (from, to) in [(0.0, 1.0 / 3.0), (2.0 / 3.0, 1.0)] {
                cx.scene.fill(Fill::EvenOdd, Affine::IDENTITY, side.color, None, &ring(from, to));
            }
        } else if solid(&side) {
            cx.scene.fill(Fill::EvenOdd, Affine::IDENTITY, side.color, None, &ring(0.0, 1.0));
        } else {
            let line = b.contour(0.5);
            let stroke = dashes(&side, line.perimeter(0.1), true);
            cx.scene.stroke(&stroke, Affine::IDENTITY, side.color, None, &line);
        }
        cx.scene.pop_layer();
    }
}

/// How far a side of a border reaches under its neighbour, in pixels.
const SEAM: f64 = 0.75;

/// Map an alignment (`-1..1` in each axis) to an absolute point within `rect`.
fn point_in(rect: Rect, a: Alignment) -> Point {
    Point::new(rect.x0 + (a.x + 1.0) / 2.0 * rect.width(), rect.y0 + (a.y + 1.0) / 2.0 * rect.height())
}

/// Build a peniko gradient positioned within `rect` from a [`Gradient`] spec, and how it is turned.
pub(crate) fn gradient_brush(g: &Gradient, rect: Rect) -> (peniko::Gradient, Option<Affine>) {
    use peniko::Gradient as PGrad;
    let side = rect.width().min(rect.height());
    match g {
        Gradient::Linear { begin, end, colors, paint } => {
            painted(PGrad::new_linear(point_in(rect, *begin), point_in(rect, *end)), colors, paint, rect)
        }
        Gradient::CssLinear { angle_deg, stops } => {
            let a = angle_deg.to_radians();
            let dir = (a.sin(), -a.cos());
            // The gradient line passes through the centre; its length makes the corners land on 0 % and 100 %.
            let half = (rect.width() * a.sin().abs() + rect.height() * a.cos().abs()) / 2.0;
            let c = rect.center();
            let line = PGrad::new_linear(
                (c.x - dir.0 * half, c.y - dir.1 * half),
                (c.x + dir.0 * half, c.y + dir.1 * half),
            );
            (line.with_stops(&stops[..]), None)
        }
        Gradient::CssRadial { center, radii, stops } => {
            // A circle as wide as the ellipse, pressed to its height around the centre.
            let at = Point::new(rect.x0 + center.0 * rect.width(), rect.y0 + center.1 * rect.height());
            let (rx, ry) = ((radii.0 * rect.width()).max(1e-3), (radii.1 * rect.height()).max(1e-3));
            let to = at.to_vec2();
            let press =
                Affine::translate(to) * Affine::scale_non_uniform(1.0, ry / rx) * Affine::translate(-to);
            (PGrad::new_radial(at, rx as f32).with_stops(&stops[..]), Some(press))
        }
        Gradient::CssConic { angle_deg, center, stops } => {
            let at = Point::new(rect.x0 + center.0 * rect.width(), rect.y0 + center.1 * rect.height());
            let turn = Affine::rotate_about((angle_deg - 90.0).to_radians(), at);
            (PGrad::new_sweep(at, 0.0, std::f32::consts::TAU).with_stops(&stops[..]), Some(turn))
        }
        Gradient::Radial { center, radius, colors, focal, paint } => {
            let (at, r) = (point_in(rect, *center), (side * radius) as f32);
            let base = match focal {
                Some((from, r0)) => {
                    PGrad::new_two_point_radial(point_in(rect, *from), (side * r0) as f32, at, r)
                }
                None => PGrad::new_radial(at, r),
            };
            painted(base, colors, paint, rect)
        }
        Gradient::Sweep { center, start_angle, end_angle, colors, paint } => {
            // `center` offsets the pivot within the box (`-1..1` per axis); angles
            // are radians clockwise from the positive X axis.
            let pivot = point_in(rect, *center);
            painted(PGrad::new_sweep(pivot, *start_angle as f32, *end_angle as f32), colors, paint, rect)
        }
    }
}

/// `base` with its colours, their places, what lies past them, and its turn around the box's centre.
fn painted(
    base: peniko::Gradient,
    colors: &[Color],
    paint: &GradientPaint,
    rect: Rect,
) -> (peniko::Gradient, Option<Affine>) {
    let last = colors.len().saturating_sub(1).max(1) as f32;
    // Without a place for every colour they are spread evenly.
    let places = paint.stops.as_deref().filter(|s| s.len() == colors.len());
    let mut at = 0.0f32;
    let mut stops: Vec<(f32, Color)> = colors
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let place = places.map_or(i as f32 / last, |s| s[i]);
            at = if place.is_finite() { place.clamp(at, 1.0) } else { at };
            (at, *c)
        })
        .collect();
    if paint.tile_mode == TileMode::Decal
        && let (Some(first), Some(end)) = (stops.first().copied(), stops.last().copied())
    {
        // Nothing past the ends: a see-through colour right at 0 and 1, which then goes on.
        stops.splice(0..0, [(0.0, first.1.with_alpha(0.0)), (0.0, first.1)]);
        stops.extend([(1.0, end.1), (1.0, end.1.with_alpha(0.0))]);
    }
    let extend = match paint.tile_mode {
        TileMode::Clamp | TileMode::Decal => Extend::Pad,
        TileMode::Repeated => Extend::Repeat,
        TileMode::Mirror => Extend::Reflect,
    };
    let turn = (paint.rotation != 0.0 && paint.rotation.is_finite())
        .then(|| Affine::rotate_about(paint.rotation, rect.center()));
    (base.with_extend(extend).with_stops(&stops[..]), turn)
}

/// `r` as a line that starts at the left end of the top side and runs clockwise, where browsers put the first dash.
fn from_the_top(r: kurbo::RoundedRect) -> BezPath {
    let (b, c) = (r.rect(), r.radii());
    let arc = |x: f64, y: f64, r: f64, from: f64| {
        kurbo::Arc::new((x, y), (r, r), from.to_radians(), std::f64::consts::FRAC_PI_2, 0.0)
    };
    let mut line = BezPath::new();
    line.move_to((b.x0 + c.top_left, b.y0));
    let corners = [
        ((b.x1 - c.top_right, b.y0), arc(b.x1 - c.top_right, b.y0 + c.top_right, c.top_right, 270.0)),
        (
            (b.x1, b.y1 - c.bottom_right),
            arc(b.x1 - c.bottom_right, b.y1 - c.bottom_right, c.bottom_right, 0.0),
        ),
        ((b.x0 + c.bottom_left, b.y1), arc(b.x0 + c.bottom_left, b.y1 - c.bottom_left, c.bottom_left, 90.0)),
        ((b.x0, b.y0 + c.top_left), arc(b.x0 + c.top_left, b.y0 + c.top_left, c.top_left, 180.0)),
    ];
    for (to, corner) in corners {
        line.line_to(to);
        if corner.radii.x > 0.0 {
            line.extend(corner.append_iter(0.1));
        }
    }
    line.close_path();
    line
}

/// The stroke of `side` along a line `length` long: whole, or in the dashes or dots of its style.
fn dashes(side: &BorderSide, length: f64, closed: bool) -> Stroke {
    let whole = Stroke::new(side.width).with_caps(Cap::Butt);
    match side.style.pattern(side.width, length, closed) {
        None => whole,
        Some((dash, gap, false)) => whole.with_dashes(0.0, [dash, gap]),
        // A dot is a dash without length whose round ends make the circle.
        Some((dash, gap, true)) => {
            Stroke::new(side.width).with_caps(Cap::Round).with_dashes(0.0, [DOT, dash + gap - DOT])
        }
    }
}

/// The length of the dash inside a round dot (a dash of no length at all draws nothing).
const DOT: f64 = 0.01;

/// Stroke a single border edge as a straight line from `p0` to `p1` (left to right, top to bottom). Butt caps:
/// the edge ends exactly at the box (kurbo's `Stroke::new` defaults to round caps, which bled `width / 2`
/// past each corner and anti-aliased about a pixel outside a 1 px border). `inwards` is 1 where the box's
/// inside is below or right of the edge, else -1; `trim`: how much shorter a double side's inner line is.
fn paint_side(
    cx: &mut PaintCx<'_>,
    side: BorderSide,
    p0: (f64, f64),
    p1: (f64, f64),
    inwards: f64,
    trim: (f64, f64),
) {
    if side.drawn() <= 0.0 {
        return;
    }
    let across = p0.1 == p1.1;
    if side.style == BorderStyle::Solid && cx.line_scale().is_some() {
        // A filled box keeps to the pixels wherever the zoom puts it.
        let h = side.width / 2.0;
        let (x, y) = if across { (0.0, h) } else { (h, 0.0) };
        let line = Rect::new(p0.0 - x, p0.1 - y, p1.0 + x, p1.1 + y);
        cx.scene.fill(Fill::NonZero, Affine::IDENTITY, side.color, None, &line);
        return;
    }
    let mut draw = |stroke: &Stroke, off: f64, from: f64, to: f64| {
        let (a, b) = if across {
            ((p0.0 + from, p0.1 + off), (p1.0 - to, p1.1 + off))
        } else {
            ((p0.0 + off, p0.1 + from), (p1.0 + off, p1.1 - to))
        };
        let mut line = BezPath::new();
        line.move_to(a);
        line.line_to(b);
        cx.scene.stroke(stroke, Affine::IDENTITY, side.color, None, &line);
    };
    if let Some(line) = side.double_line() {
        let stroke = Stroke::new(line).with_caps(Cap::Butt);
        let off = (side.width - line) / 2.0 * inwards;
        draw(&stroke, -off, 0.0, 0.0);
        draw(&stroke, off, trim.0, trim.1);
        return;
    }
    let stroke = dashes(&side, if across { p1.0 - p0.0 } else { p1.1 - p0.1 }, false);
    // The first and the last round dot lie inside the box.
    let (from, to) = match stroke.start_cap {
        Cap::Round => (side.width / 2.0, side.width / 2.0 - DOT),
        _ => (0.0, 0.0),
    };
    draw(&stroke, 0.0, from, to);
}

#[cfg(test)]
mod tests {

    fn deco(shape: BoxShape) -> BoxDecoration {
        BoxDecoration { shape, radius: BorderRadius::all(6.0), ..BoxDecoration::new() }
    }

    fn outline_shape(o: Outline) -> (Option<Circle>, Option<kurbo::RoundedRect>, BezPath) {
        match o {
            Outline::Circle(c) => (Some(c), None, c.to_path(0.1)),
            Outline::RRect(r) => (None, Some(r), r.to_path(0.1)),
            Outline::Shaped(s) => (None, None, s.path()),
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
        match gradient_brush(g, rect).0.kind {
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
    fn a_css_radial_gradient_is_an_ellipse_of_the_box_and_a_conic_one_starts_at_the_top() {
        let two = || [(None, Color::BLACK), (None, Color::WHITE)];
        let rect = Rect::new(10.0, 20.0, 210.0, 120.0);
        let (g, press) = gradient_brush(&Gradient::css_radial((0.5, 0.25), (0.5, 0.75), two()), rect);
        let peniko::GradientKind::Radial(r) = g.kind else { panic!("not radial") };
        assert_eq!((r.end_center.x, r.end_center.y, r.end_radius), (110.0, 45.0, 100.0));
        // The circle's lowest point lands three quarters of the box under the centre.
        let low = press.unwrap() * Point::new(110.0, 145.0);
        assert!((low.x - 110.0).abs() < 1e-6 && (low.y - 120.0).abs() < 1e-6, "{low:?}");
        let (g, turn) = gradient_brush(&Gradient::css_conic(0.0, (0.5, 0.5), two()), rect);
        assert!(matches!(g.kind, peniko::GradientKind::Sweep(_)));
        // The first colour runs to the right by itself, and up once turned.
        let up = turn.unwrap() * Point::new(120.0, 70.0);
        assert!((up.x - 110.0).abs() < 1e-6 && (up.y - 60.0).abs() < 1e-6, "{up:?}");
    }

    #[test]
    fn pb5_stop_offsets_pass_through_and_missing_ones_fill_in() {
        let offsets = |g: Gradient| {
            gradient_brush(&g, Rect::new(0.0, 0.0, 10.0, 10.0))
                .0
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

    /// The lines under a zoom: `(width of a stroke, or thickness of a filled line)` in device pixels.
    fn zoomed_lines(border: Border, scale: f64) -> Vec<f64> {
        let mut tree = RenderTree::new();
        let mut zoom = crate::objects::RenderTransform::new(Affine::scale(scale), Alignment::TOP_LEFT);
        zoom.line_scale = Some(scale);
        let (root, child) = (
            tree.insert(Box::new(zoom)),
            tree.insert(Box::new(RenderDecoratedBox::new(BoxDecoration::new().border(border)))),
        );
        tree.set_children(root, vec![child]);
        tree.root = Some(root);
        let mut text = TextEnv::new();
        tree.layout(&mut text, BoxConstraints::tight(Size::new(100.0, 50.0)));
        let mut scene = Scene::new();
        tree.paint(&mut text, &mut scene);
        fn walk(ops: &[Op], out: &mut Vec<f64>) {
            for op in ops {
                match op {
                    Op::Fragment { ops, .. } => walk(ops, out),
                    Op::Stroke { style, .. } => out.push(style.width),
                    Op::Fill { shape: Geometry::Rect(r), .. } => out.push(r.width().min(r.height())),
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(scene.ops(), &mut out);
        out.iter().map(|w| w * scale).collect()
    }

    #[test]
    fn a_border_is_whole_pixels_wide_under_a_zoom_and_never_less_than_one() {
        let line = |w: f64| BorderSide::new(Color::BLACK, w);
        let near = |got: Vec<f64>, want: &[f64]| {
            assert!(
                got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9),
                "{got:?} {want:?}"
            );
        };
        for scale in [0.1, 0.33, 0.5, 0.67, 0.9, 1.0, 1.25, 1.9] {
            near(zoomed_lines(Border::all(line(1.0)), scale), &[1.0]);
            near(
                zoomed_lines(Border::only(line(1.0), BorderSide::NONE, line(1.0), BorderSide::NONE), scale),
                &[1.0, 1.0],
            );
        }
        near(zoomed_lines(Border::all(line(3.0)), 0.5), &[1.0]);
        near(zoomed_lines(Border::all(line(4.0)), 0.7), &[2.0]);
        near(zoomed_lines(Border::all(line(1.0)), 2.0), &[2.0]);
        near(zoomed_lines(Border::all(BorderSide::NONE), 0.5), &[]);
        // Two lines and a gap need three pixels.
        near(zoomed_lines(Border::all(line(3.0).style(BorderStyle::Double)), 0.5), &[1.0]);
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

    // ---- PF2 / PF3 / PF6 / PF7: what Flutter's BoxDecoration takes ----

    use crate::decoration::{BoxShadow, ImageFit};

    /// A white `w` × `h` picture.
    fn pic(w: u32, h: u32) -> DecorationImage {
        DecorationImage::new(image_from_rgba8(w, h, vec![255; (w * h * 4) as usize]))
    }

    /// Where the one picture of `d` is drawn in the 100 × 50 box.
    fn placed(d: BoxDecoration) -> Rect {
        let ops = ops_of(d);
        ops.iter()
            .find_map(|op| match op {
                Op::Image { image, transform, .. } => Some(transform.transform_rect_bbox(Rect::new(
                    0.0,
                    0.0,
                    f64::from(image.image.width),
                    f64::from(image.image.height),
                ))),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no picture: {ops:?}"))
    }

    #[test]
    fn a_picture_sits_where_its_alignment_says() {
        let at = |a| placed(BoxDecoration::new().image(pic(20, 10).fit(ImageFit::None).alignment(a)));
        assert_eq!(at(Alignment::CENTER), Rect::new(40.0, 20.0, 60.0, 30.0));
        assert_eq!(at(Alignment::TOP_LEFT), Rect::new(0.0, 0.0, 20.0, 10.0));
        assert_eq!(at(Alignment::BOTTOM_RIGHT), Rect::new(80.0, 40.0, 100.0, 50.0));
        let moved =
            pic(20, 10).fit(ImageFit::None).alignment(Alignment::TOP_LEFT).offset(Offset::new(12.0, 8.0));
        assert_eq!(placed(BoxDecoration::new().image(moved)), Rect::new(12.0, 8.0, 32.0, 18.0));
    }

    #[test]
    fn a_picture_takes_every_fit() {
        let size = |f, p: DecorationImage| {
            let r = placed(BoxDecoration::new().image(p.fit(f)));
            (r.width(), r.height())
        };
        assert_eq!(size(ImageFit::FitWidth, pic(50, 50)), (100.0, 100.0));
        assert_eq!(size(ImageFit::FitHeight, pic(50, 100)), (25.0, 50.0));
        assert_eq!(size(ImageFit::ScaleDown, pic(20, 10)), (20.0, 10.0), "never larger than it is");
        assert_eq!(size(ImageFit::ScaleDown, pic(200, 200)), (50.0, 50.0));
        // Two of its pixels to one of the box's: half as large at its own size, the same when it is fitted.
        assert_eq!(size(ImageFit::None, pic(40, 20).scale(2.0)), (20.0, 10.0));
        assert_eq!(size(ImageFit::Contain, pic(40, 40).scale(2.0)), (50.0, 50.0));
    }

    #[test]
    fn a_picture_repeats_along_the_sides_asked_for() {
        let area = |r| {
            let d = pic(10, 10).fit(ImageFit::None).alignment(Alignment::TOP_LEFT).repeat(r);
            let ops = ops_of(BoxDecoration::new().image(d));
            let fills: Vec<Rect> = ops
                .iter()
                .filter_map(|op| match op {
                    Op::Fill { shape, .. } => Some(shape.bounding_box()),
                    _ => None,
                })
                .collect();
            assert_eq!(fills.len(), 1, "one fill, whatever the size of the tile: {ops:?}");
            fills[0]
        };
        assert_eq!(area(ImageRepeat::Repeat), Rect::new(0.0, 0.0, 100.0, 50.0));
        assert_eq!(area(ImageRepeat::RepeatX), Rect::new(0.0, 0.0, 100.0, 10.0));
        assert_eq!(area(ImageRepeat::RepeatY), Rect::new(0.0, 0.0, 10.0, 50.0));
    }

    #[test]
    fn a_pictures_slices_filter_and_opacity_reach_the_scene() {
        let slice = Rect::new(3.0, 3.0, 7.0, 7.0);
        let ops = ops_of(BoxDecoration::new().image(pic(10, 10).center_slice(slice)));
        assert!(
            ops.iter().any(|op| matches!(op, Op::ImageNine { center, .. } if *center == slice)),
            "{ops:?}"
        );
        let tint = pic(10, 10).color_filter(Color::from_rgb8(255, 0, 0), BlendMode::Multiply);
        let layers = |d: DecorationImage| geometries(&ops_of(BoxDecoration::new().image(d))).len();
        assert_eq!(layers(tint), layers(pic(10, 10)) + 2, "a blended layer with the colour");
        assert!(ops_of(BoxDecoration::new().image(pic(10, 10).opacity(0.0))).is_empty());
    }

    fn stops_of(g: Gradient) -> (Vec<(f32, f32)>, Extend, Option<Affine>) {
        let (b, turn) = gradient_brush(&g, Rect::new(0.0, 0.0, 100.0, 50.0));
        (b.stops.iter().map(|s| (s.offset, s.color.components[3])).collect(), b.extend, turn)
    }

    #[test]
    fn a_gradient_takes_stops_tile_mode_and_rotation() {
        let g = || Gradient::horizontal([Color::BLACK, Color::WHITE, Color::BLACK]);
        assert_eq!(stops_of(g()).0, [(0.0, 1.0), (0.5, 1.0), (1.0, 1.0)], "spread evenly");
        let (stops, extend, turn) = stops_of(g().stops([0.1, 0.2, 0.9]).tile_mode(TileMode::Mirror));
        assert_eq!(stops, [(0.1, 1.0), (0.2, 1.0), (0.9, 1.0)]);
        assert_eq!((extend, turn), (Extend::Reflect, None));
        assert_eq!(
            stops_of(g().stops([0.5, 0.2, 2.0])).0,
            [(0.5, 1.0), (0.5, 1.0), (1.0, 1.0)],
            "kept in order"
        );
        assert_eq!(stops_of(g().stops([0.5])).0.len(), 3, "too few places: spread evenly");
        let decal = stops_of(g().tile_mode(TileMode::Decal)).0;
        assert_eq!((decal[0], decal[1], *decal.last().unwrap()), ((0.0, 0.0), (0.0, 1.0), (1.0, 0.0)));
        // A quarter turn around the middle: the left edge's middle goes to the top.
        let p = stops_of(g().rotation(std::f64::consts::FRAC_PI_2)).2.unwrap() * Point::new(0.0, 25.0);
        assert!((p.x - 50.0).abs() < 1e-9 && (p.y + 25.0).abs() < 1e-9, "{p:?}");
        assert_eq!(GradientPaint::default().tile_mode, TileMode::Clamp);
    }

    #[test]
    fn a_radial_gradient_takes_a_focal_point() {
        let g = Gradient::radial(0.5, [Color::WHITE, Color::BLACK]).focal(Alignment::TOP_LEFT, 0.1);
        match gradient_brush(&g, Rect::new(0.0, 0.0, 100.0, 50.0)).0.kind {
            peniko::GradientKind::Radial(r) => {
                assert_eq!((r.start_center, r.end_center), (Point::new(0.0, 0.0), Point::new(50.0, 25.0)));
                assert_eq!((r.start_radius, r.end_radius), (5.0, 25.0));
            }
            k => panic!("{k:?}"),
        }
    }

    #[test]
    fn a_border_lies_inside_on_or_outside_the_edge() {
        let side = |align| BorderSide::new(Color::BLACK, 4.0).stroke_align(align);
        let line = |b: Border| {
            let ops = ops_of(BoxDecoration::new().border(b));
            geometries(&ops)[0].1.bounding_box()
        };
        assert_eq!(line(Border::all(side(BorderSide::INSIDE))), Rect::new(2.0, 2.0, 98.0, 48.0));
        assert_eq!(line(Border::all(side(BorderSide::CENTER))), Rect::new(0.0, 0.0, 100.0, 50.0));
        assert_eq!(line(Border::all(side(BorderSide::OUTSIDE))), Rect::new(-2.0, -2.0, 102.0, 52.0));
        // One side by itself.
        let top = |align| Border::only(side(align), BorderSide::NONE, BorderSide::NONE, BorderSide::NONE);
        assert_eq!(line(top(BorderSide::INSIDE)).y0, 2.0);
        assert_eq!(line(top(BorderSide::OUTSIDE)).y0, -2.0);
        assert_eq!(top(BorderSide::OUTSIDE).dimensions(), (0.0, 0.0, 0.0, 0.0), "it takes no room inside");
        assert_eq!(top(BorderSide::CENTER).dimensions(), (0.0, 2.0, 0.0, 0.0));
        let r = RenderDecoratedBox::new(BoxDecoration::new().border(Border::all(side(BorderSide::OUTSIDE))));
        assert_eq!(
            r.paint_bounds(Size::new(10.0, 10.0)),
            Rect::new(-4.0, -4.0, 14.0, 14.0),
            "not culled away"
        );
    }

    #[test]
    fn a_border_with_style_none_is_not_drawn_and_takes_no_room() {
        let b = Border::all(BorderSide::new(Color::BLACK, 4.0).style(BorderStyle::None));
        assert!(ops_of(BoxDecoration::new().border(b)).is_empty());
        assert_eq!(b.dimensions(), (0.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn an_inset_shadow_falls_into_the_box_and_a_border_takes_a_gradient() {
        let dark = Color::from_rgba8(0, 0, 0, 128);
        let inner = BoxShadow::css(dark, Offset::new(0.0, 2.0), 4.0, 0.0).inset();
        let d = || BoxDecoration::new().color(Color::WHITE);
        let names = |d: BoxDecoration| {
            ops_of(d)
                .iter()
                .map(|o| format!("{o:?}").split([' ', '(']).next().unwrap_or("").to_string())
                .collect::<Vec<_>>()
        };
        let (plain, inset) = (names(d()), names(d().shadow(inner)));
        assert_eq!(inset[..plain.len()], plain, "over the fill: {inset:?}");
        assert!(inset.len() > plain.len());
        // It doesn't reach outside, so it doesn't grow what is painted.
        let bounds = |d: BoxDecoration| RenderDecoratedBox::new(d).paint_bounds(Size::new(10.0, 10.0));
        assert_eq!(bounds(d().shadow(inner)), Rect::new(0.0, 0.0, 10.0, 10.0));

        let line = Border::new(Color::BLACK, 2.0);
        let two = Gradient::horizontal([Color::WHITE, Color::BLACK]);
        assert!(names(d().border(line).border_gradient(two.clone())).len() > names(d().border(line)).len());
        assert_eq!(names(d().border_gradient(two)), names(d()), "no border, no gradient");
    }

    #[test]
    fn a_css_shadow_is_cut_out_of_a_box_one_can_see_through() {
        let shadow = BoxShadow::css(Color::BLACK, Offset::new(0.0, 6.0), 12.0, 0.0);
        let count = |d: BoxDecoration| ops_of(d).len();
        let one = |s: BoxShadow| BoxDecoration::new().shadow(s);
        assert_eq!(
            count(one(shadow).color(Color::WHITE)),
            2,
            "a full fill hides it: only the shadow and the fill"
        );
        assert_eq!(count(one(shadow)), 6, "in a layer of its own, with the box taken out");
        assert_eq!(
            count(one(BoxShadow::new(Color::BLACK, Offset::ZERO, 12.0, 0.0))),
            1,
            "Flutter's stays as it is"
        );
    }

    #[test]
    fn a_double_border_is_two_lines_a_third_thick() {
        let b = |w| Border::all(BorderSide::new(Color::BLACK, w).style(BorderStyle::Double));
        assert_eq!(ops_of(BoxDecoration::new().border(b(2.0))).len(), 1, "too thin for two");
        assert_eq!(ops_of(BoxDecoration::new().border(b(6.0))).len(), 2);
        // Measured in Chrome 143: 3 px is 1 1 1, 4 px 1 2 1, 5 px 2 1 2, 7 px 2 3 2, 8 px 3 2 3.
        for (w, line) in [(3.0, 1.0), (4.0, 1.0), (5.0, 2.0), (6.0, 2.0), (7.0, 2.0), (8.0, 3.0)] {
            assert_eq!(b(w).top.double_line(), Some(line), "{w}");
        }
        assert_eq!(b(6.0).dimensions(), (6.0, 6.0, 6.0, 6.0), "it takes a solid one's room");
        let mut one = b(6.0);
        one.left = BorderSide::NONE;
        assert_eq!(ops_of(BoxDecoration::new().border(one)).len(), 6, "two lines on each of three sides");
    }

    #[test]
    fn elevation_is_materials_table() {
        assert!(BoxShadow::elevation(0.0).is_empty() && BoxShadow::elevation(f64::NAN).is_empty());
        let at =
            |e| BoxShadow::elevation(e).iter().map(|s| (s.offset.y, s.blur, s.spread)).collect::<Vec<_>>();
        assert_eq!(at(4.0), [(2.0, 4.0, -1.0), (4.0, 5.0, 0.0), (1.0, 10.0, 0.0)]);
        assert_eq!(at(5.0)[1], (5.0, 7.5, 0.0), "half way from 4 to 6");
        assert_eq!(at(99.0), at(24.0));
        assert_eq!(BoxDecoration::new().elevation(2.0).shadows.len(), 3);
    }

    #[test]
    fn corners_have_flutters_names() {
        assert_eq!(BorderRadius::circular(4.0), BorderRadius::all(4.0));
        assert_eq!(BorderRadius::vertical(1.0, 2.0), BorderRadius::only(1.0, 1.0, 2.0, 2.0));
        assert_eq!(BorderRadius::horizontal(1.0, 2.0), BorderRadius::only(1.0, 2.0, 2.0, 1.0));
    }

    // ---- PF12: corners that aren't round ----

    #[test]
    fn shaped_corners_are_paths_and_round_ones_stay_a_primitive() {
        let d = |shape, r| {
            BoxDecoration::new().color(Color::BLACK).radius(BorderRadius::all(r)).corner_shape(shape)
        };
        let first = |d| match ops_of(d).remove(0) {
            Op::Fill { shape, .. } => shape,
            _ => panic!("a fill"),
        };
        let path = |g: &Geometry| matches!(g, Geometry::Path(_));
        assert!(path(&first(d(CornerShape::Cut, 8.0))) && path(&first(d(CornerShape::Smooth, 8.0))));
        assert!(!path(&first(d(CornerShape::Round, 8.0))));
        assert!(!path(&first(d(CornerShape::Cut, 0.0))), "a corner without a radius has no shape");
    }

    #[test]
    fn a_shaped_box_has_shaped_shadows_and_a_line_of_one_width() {
        let base = || BoxDecoration::new().radius(BorderRadius::all(10.0)).corner_shape(CornerShape::Cut);
        let shadow = |blur| BoxShadow::css(Color::BLACK, Offset::new(0.0, 4.0), blur, 2.0);
        let ops = ops_of(base().color(Color::WHITE).shadow(shadow(8.0)).shadow(shadow(0.0)));
        assert!(
            matches!(&ops[..], [Op::BlurredFill { sigma, .. }, Op::Fill { .. }, Op::Fill { .. }] if *sigma == 4.0),
            "{ops:?}"
        );
        // The ring between the box's edge and the same outline 3 px further in: 3 px of each side and of each cut.
        let ops = ops_of(base().border(Border::new(Color::BLACK, 3.0)));
        let [Op::Fill { shape: Geometry::Path(ring), style: Fill::EvenOdd, .. }] = &ops[..] else {
            panic!("{ops:?}")
        };
        let subpaths = ring.elements().iter().filter(|e| matches!(e, kurbo::PathEl::MoveTo(_))).count();
        assert_eq!(subpaths, 2);
        assert_eq!(ring.bounding_box(), Rect::new(0.0, 0.0, 100.0, 50.0));
        // Shadows into the box: its colour, less the blurred part the light reaches.
        let ops = ops_of(base().shadow(shadow(8.0).inset()));
        assert!(
            ops.iter().any(|o| matches!(o, Op::BlurredFill { .. }))
                && !ops.iter().any(|o| matches!(o, Op::BlurredRect { .. }))
        );
    }

    // ---- PF12: outlines, sides of their own, several backgrounds ----

    fn sides(w: [f64; 4], c: [Color; 4]) -> Border {
        let s = |i: usize| BorderSide::new(c[i], w[i]);
        Border::only(s(0), s(1), s(2), s(3))
    }

    const FOUR: [Color; 4] = [
        Color::from_rgb8(255, 0, 0),
        Color::from_rgb8(0, 255, 0),
        Color::from_rgb8(0, 0, 255),
        Color::from_rgb8(255, 255, 0),
    ];

    #[test]
    fn an_outline_keeps_its_distance_takes_no_room_and_is_painted_last() {
        let line = BorderSide::new(Color::BLACK, 3.0);
        let base = || BoxDecoration::new().color(FOUR[0]).radius(BorderRadius::all(10.0));
        let ops = ops_of(base().border(Border::new(FOUR[1], 1.0)).outline(line, 4.0));
        let Op::Fill { shape: Geometry::Path(ring), style: Fill::EvenOdd, .. } = &ops[ops.len() - 1] else {
            panic!("{ops:?}")
        };
        let (at, want) = (ring.bounding_box(), Rect::new(-7.0, -7.0, 107.0, 57.0));
        assert!(
            (at.origin() - want.origin()).hypot() + (at.x1 - want.x1).abs() + (at.y1 - want.y1).abs() < 1e-9
        );
        let size = Size::new(100.0, 50.0);
        let reach = |d| RenderDecoratedBox::new(d).paint_bounds(size);
        assert_eq!(reach(base().outline(line, 4.0)), Rect::new(-7.0, -7.0, 107.0, 57.0));
        assert_eq!(reach(base().outline(line, -8.0)), Rect::new(0.0, 0.0, 100.0, 50.0));
        // Nothing to see: no line, a line without width, no room for it.
        let n = ops_of(base()).len();
        assert_eq!(ops_of(base().outline(BorderSide::NONE, 4.0)).len(), n);
        assert_eq!(ops_of(base().outline(BorderSide::new(Color::BLACK, 0.0), 4.0)).len(), n);
        assert_eq!(ops_of(base().outline(line, -25.0)).len(), n);
    }

    #[test]
    fn sides_of_their_own_follow_round_corners() {
        let base = |r: f64| BoxDecoration::new().radius(BorderRadius::all(r));
        let whole = Rect::new(0.0, 0.0, 100.0, 50.0);
        // One colour, four widths: one ring, no layer.
        let ops = ops_of(base(10.0).border(sides([1.0, 2.0, 3.0, 4.0], [FOUR[0]; 4])));
        let [Op::Fill { shape: Geometry::Path(ring), style: Fill::EvenOdd, .. }] = &ops[..] else {
            panic!("{ops:?}")
        };
        assert_eq!(ring.bounding_box(), whole);
        // Its inner edge is as far in as each side is wide.
        let b = Corners::new(
            Outline::RRect(whole.to_rounded_rect(10.0)),
            sides([1.0, 2.0, 3.0, 4.0], [FOUR[0]; 4]),
        );
        assert_eq!(b.contour(1.0).bounding_box(), Rect::new(4.0, 1.0, 98.0, 47.0));
        // Only a left line: the ring is the side and its two corners, and nothing elsewhere.
        let mut one = Border::all(BorderSide::NONE);
        one.left = BorderSide::new(FOUR[0], 6.0);
        let ops = ops_of(base(16.0).border(one));
        let [Op::Fill { shape: Geometry::Path(ring), .. }] = &ops[..] else { panic!("{ops:?}") };
        let lit = |x: f64, y: f64| ring.winding(Point::new(x, y)).rem_euclid(2) == 1;
        assert!(lit(3.0, 25.0) && !lit(50.0, 0.5) && !lit(97.0, 25.0), "{ring:?}");
        // Four colours: a layer each.
        let ops = ops_of(base(10.0).border(sides([4.0; 4], FOUR)));
        let fills = ops.iter().filter(|o| matches!(o, Op::Fill { .. })).count();
        assert_eq!((fills, ops.len()), (4, 12), "{ops:?}");
    }

    #[test]
    fn every_point_of_a_border_of_four_colors_belongs_to_the_side_it_is_nearest_to() {
        let whole = Rect::new(0.0, 0.0, 100.0, 50.0);
        for (r, w) in [(10.0, [4.0; 4]), (25.0, [8.0; 4]), (6.0, [10.0; 4]), (20.0, [2.0, 6.0, 12.0, 16.0])] {
            let b = Corners::new(Outline::RRect(whole.to_rounded_rect(r)), sides(w, FOUR));
            let (outer, inner) = (b.contour(0.0), b.contour(1.0));
            let parts: Vec<BezPath> = (0..4).map(|i| b.part(i, (0.0, 0.0))).collect();
            let mut on_ring = 0;
            for x in 0..200 {
                for y in 0..100 {
                    let p = Point::new(x as f64 / 2.0 + 0.21, y as f64 / 2.0 + 0.13);
                    if outer.winding(p) == 0 || inner.winding(p) != 0 {
                        continue;
                    }
                    on_ring += 1;
                    let owners = parts.iter().filter(|s| s.winding(p) != 0).count();
                    assert_eq!(owners, 1, "r {r} w {w:?} at {p:?}");
                }
            }
            assert!(on_ring > 1000);
        }
    }

    #[test]
    fn square_sides_of_two_colors_meet_on_a_slant() {
        let d = BoxDecoration::new().border(sides([10.0; 4], FOUR));
        let ops = ops_of(d);
        let bars: Vec<&BezPath> = ops
            .iter()
            .map(|o| match o {
                Op::Fill { shape: Geometry::Path(p), .. } => p,
                _ => panic!("{o:?}"),
            })
            .collect();
        assert_eq!(bars.len(), 4);
        // The last one that covers a point is what one sees there.
        let seen = |x: f64, y: f64| bars.iter().rposition(|b| b.winding(Point::new(x, y)) != 0);
        assert_eq!((seen(4.0, 2.0), seen(2.0, 4.0)), (Some(0), Some(3)));
        assert_eq!((seen(96.0, 2.0), seen(98.0, 4.0)), (Some(0), Some(1)));
        assert_eq!((seen(96.0, 48.0), seen(4.0, 48.0), seen(2.0, 46.0)), (Some(2), Some(2), Some(3)));
        assert_eq!(seen(50.0, 25.0), None);
        // One colour stays the four straight lines it was.
        let ops = ops_of(BoxDecoration::new().border(sides([1.0, 2.0, 1.0, 2.0], [FOUR[0]; 4])));
        assert!(ops.iter().all(|o| matches!(o, Op::Stroke { .. })), "{ops:?}");
    }

    #[test]
    fn backgrounds_lie_over_the_fill_in_their_order() {
        use crate::decoration::Background;
        let ops = ops_of(
            BoxDecoration::new()
                .color(FOUR[0])
                .background(Background::color(FOUR[1]))
                .background(Background::color(FOUR[2]).blend(BlendMode::Multiply)),
        );
        let kinds: Vec<&str> = ops
            .iter()
            .map(|o| match o {
                Op::Fill { .. } => "fill",
                Op::PushLayer { .. } => "push",
                Op::PopLayer => "pop",
                _ => "?",
            })
            .collect();
        assert_eq!(kinds, ["fill", "fill", "push", "fill", "pop"]);
    }
}
