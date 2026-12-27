//! [`CornerShape`]: what a box's corners look like inside their radius (CSS `corner-shape`), and the outline of a box with such corners.

use kurbo::{BezPath, Point, Rect, RoundedRectRadii, Vec2};

/// The curve of a corner. A corner takes the room of its [`BorderRadius`](crate::BorderRadius) whatever its shape, so a square one
/// (radius 0) has none. Flutter has two of them as borders of their own (`ContinuousRectangleBorder`, `BeveledRectangleBorder`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum CornerShape {
    /// A quarter circle.
    #[default]
    Round,
    /// Bends in slowly instead of at once: Apple's icons, SwiftUI's `continuous`, CSS `squircle`. Fuller than a round corner of the
    /// same radius.
    Smooth,
    /// Cut off straight (CSS `bevel`).
    Cut,
    /// A quarter circle into the box (CSS `scoop`), as on a ticket.
    Scoop,
    /// A square step into the box (CSS `notch`).
    Notch,
    /// Any curve between them, as CSS `superellipse()`: 1 is round, 2 smooth, 0 cut, -1 a scoop; the higher the fuller.
    Superellipse(f64),
}

impl CornerShape {
    /// The number CSS gives the shape in `superellipse()`.
    pub fn superellipse(self) -> f64 {
        match self {
            CornerShape::Round => 1.0,
            CornerShape::Smooth => 2.0,
            CornerShape::Cut => 0.0,
            CornerShape::Scoop => -1.0,
            CornerShape::Notch => f64::NEG_INFINITY,
            CornerShape::Superellipse(k) if k.is_nan() => 1.0,
            CornerShape::Superellipse(k) => k,
        }
    }

    /// Between two shapes, for an animation: the corner's middle moves evenly, as in CSS.
    pub fn lerp(a: Self, b: Self, t: f64) -> Self {
        if a == b || t <= 0.0 {
            return a;
        }
        if t >= 1.0 {
            return b;
        }
        // Where the curve crosses the diagonal, 0 at the corner's inner end (a notch) to 1 at the box's corner.
        let middle = |k: f64| {
            let m = 0.5f64.powf(1.0 / k.abs().exp2());
            if k >= 0.0 { m } else { 1.0 - m }
        };
        let m = middle(a.superellipse()) * (1.0 - t) + middle(b.superellipse()) * t;
        let (m, sign) = if m >= 0.5 { (m, 1.0) } else { (1.0 - m, -1.0) };
        CornerShape::Superellipse(sign * (0.5f64.ln() / m.ln()).log2())
    }
}

/// Curves this full (or this hollow) are drawn as the square corner (the notch) they can't be told from.
const SHARP: f64 = 7.0;
/// Pieces of a corner's curve; at this number a corner of 200 px is off by less than a hundredth of a pixel.
const PIECES: usize = 16;

/// A rectangle with shaped corners, moved inwards by `offset` (outwards when negative) with an even distance all along it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ShapedRect {
    pub rect: Rect,
    pub radii: RoundedRectRadii,
    pub shape: CornerShape,
    pub offset: f64,
}

impl ShapedRect {
    /// The box around it.
    pub fn bounds(&self) -> Rect {
        let (r, d) = (self.rect, self.offset);
        Rect::new(r.x0 + d, r.y0 + d, (r.x1 - d).max(r.x0 + d), (r.y1 - d).max(r.y0 + d))
    }

    /// The outline: from the left end of the top side, clockwise.
    pub fn path(&self) -> BezPath {
        let (r, q) = (self.rect, self.radii);
        let (left, right, up, down) =
            (Vec2::new(-1.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(0.0, -1.0), Vec2::new(0.0, 1.0));
        // Each corner with the way back along the side that leads to it and the way on along the next.
        let corners = [
            (Point::new(r.x0, r.y0), down, right, q.top_left),
            (Point::new(r.x1, r.y0), left, down, q.top_right),
            (Point::new(r.x1, r.y1), up, left, q.bottom_right),
            (Point::new(r.x0, r.y1), right, up, q.bottom_left),
        ];
        let k = self.shape.superellipse();
        let (mut path, room) = (BezPath::new(), self.bounds().size().min_side() / 2.0);
        for (at, back, on, radius) in corners {
            let place = |(u, v): (f64, f64)| at + back * u + on * v;
            for (i, piece) in corner(k, radius, self.offset, room).into_iter().enumerate() {
                match piece {
                    (None, to) if i == 0 && path.elements().is_empty() => path.move_to(place(to)),
                    (None, to) => path.line_to(place(to)),
                    (Some(by), to) => path.quad_to(place(by), place(to)),
                }
            }
        }
        path.close_path();
        path
    }
}

/// A point of a corner: how far back along the first side and how far on along the second.
type At = (f64, f64);

/// The pieces of one corner of `radius`, moved inwards by `d`, which has `room` on each side: each goes to a point, straight or bent by a control point.
fn corner(k: f64, radius: f64, d: f64, room: f64) -> Vec<(Option<At>, At)> {
    let vertex = vec![(None, (d, d))];
    if radius <= 0.0 || k >= SHARP {
        return vertex;
    }
    if k <= -SHARP {
        // A notch keeps its size; both of its sides and its inner corner move.
        let inner = radius + d;
        return if inner <= d {
            vertex
        } else {
            vec![(None, (inner, d)), (None, (inner, inner)), (None, (d, inner))]
        };
    }
    // The curve is `x^n + y^n = 1`, seen from the corner's inner end (full) or from the box's corner (hollow).
    let n = k.abs().exp2();
    let curve = |turn: f64| {
        // The point whose normal is turned by `turn`: even turns make even pieces.
        let (s, c) = turn.sin_cos();
        if n <= 1.0 + 1e-6 {
            let t = turn / std::f64::consts::FRAC_PI_2;
            return (1.0 - t, t);
        }
        let e = 1.0 / (n - 1.0);
        let (x, y) = if c >= s { (1.0, (s / c).powf(e)) } else { ((c / s).powf(e), 1.0) };
        let size = (x.powf(n) + y.powf(n)).powf(1.0 / n);
        (x / size, y / size)
    };
    let quarter = std::f64::consts::FRAC_PI_2;
    if k >= 0.0 {
        // The moved curve is the same one in a smaller corner, as deep on the diagonal as it has to be. For a round and a cut corner
        // that is exact; a smooth one is that close to it that it can't be seen.
        let depth = std::f64::consts::SQRT_2 * (1.0 - 0.5f64.powf(1.0 / n));
        // Outwards a nearly square corner would have to grow without end: it stops at twice the way.
        let r =
            (radius - d * (std::f64::consts::SQRT_2 - 1.0) / depth).min(radius - 2.0 * d.min(0.0)).min(room);
        if r <= 0.0 {
            return vertex;
        }
        if n <= 1.0 + 1e-6 {
            return vec![(None, (d + r, d)), (None, (d, d + r))];
        }
        let at = |turn: f64| {
            let (x, y) = curve(turn);
            (d + r * (1.0 - y), d + r * (1.0 - x))
        };
        return pieces(0.0, quarter, at, f64::sin_cos);
    }
    // Hollow: every point moves along its normal, away from the box's corner.
    let at = |turn: f64| {
        let ((x, y), (s, c)) = (curve(turn), turn.sin_cos());
        (radius * x + d * c, radius * y + d * s)
    };
    if radius + d <= d.max(0.0) {
        return vertex;
    }
    if d <= 0.0 {
        // The ends stand out over the old sides: straight on to the new ones.
        let mut out = vec![(None, (radius + d, d))];
        out.extend(pieces(0.0, quarter, at, |t| (t.cos(), t.sin())));
        out.push((None, (d, radius + d)));
        return out;
    }
    // Only what lies inside the new sides: the curve is symmetric, so one end gives the other.
    // Looked for by the way up the curve, not by its turn: a full curve hardly turns near its ends.
    let turn = |way: f64| way.powf(n - 1.0).atan();
    let (mut from, mut to) = (0.0, 1.0);
    if at(turn(to)).1 <= d {
        return vertex;
    }
    for _ in 0..40 {
        let mid = (from + to) / 2.0;
        if at(turn(mid)).1 < d { from = mid } else { to = mid }
    }
    let from = turn(to);
    pieces(from, quarter - from, at, |t| (t.cos(), t.sin()))
}

/// A curve from `from` to `to` in even turns: each piece bends at the point where the tangents of its ends meet. `normal` is the
/// direction across the curve.
fn pieces(from: f64, to: f64, at: impl Fn(f64) -> At, normal: impl Fn(f64) -> At) -> Vec<(Option<At>, At)> {
    let mut out = vec![(None, at(from))];
    let mut last = (at(from), normal(from));
    for i in 1..=PIECES {
        let t = from + (to - from) * i as f64 / PIECES as f64;
        let ((p, a), (q, b)) = (last, (at(t), normal(t)));
        // `a . x = a . p` and `b . x = b . q`.
        let (da, db, det) = (a.0 * p.0 + a.1 * p.1, b.0 * q.0 + b.1 * q.1, a.0 * b.1 - a.1 * b.0);
        let by = ((da * b.1 - db * a.1) / det, (a.0 * db - b.0 * da) / det);
        out.push((Some(by), q));
        last = (q, b);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::{ParamCurve, ParamCurveNearest, PathSeg, Shape};

    fn shaped(shape: CornerShape, radius: f64, offset: f64) -> ShapedRect {
        ShapedRect {
            rect: Rect::new(10.0, 20.0, 210.0, 120.0),
            radii: RoundedRectRadii::from_single_radius(radius),
            shape,
            offset,
        }
    }

    /// Points along `path`, and how far each lies from `from`.
    fn distances(path: &BezPath, from: &BezPath) -> Vec<f64> {
        let other: Vec<PathSeg> = from.segments().collect();
        path.segments()
            .flat_map(|s| (0..8).map(move |i| s.eval(f64::from(i) / 8.0)))
            .map(|p| other.iter().map(|s| s.nearest(p, 1e-6).distance_sq).fold(f64::MAX, f64::min).sqrt())
            .collect()
    }

    #[test]
    fn a_round_corner_is_the_quarter_circle() {
        let ours = shaped(CornerShape::Round, 40.0, 0.0).path();
        let circle = Rect::new(10.0, 20.0, 210.0, 120.0).to_rounded_rect(40.0).to_path(1e-4);
        assert!(distances(&ours, &circle).into_iter().all(|d| d < 0.01));
        assert!((ours.area() - circle.area()).abs() < 0.5, "{} {}", ours.area(), circle.area());
    }

    #[test]
    fn each_shape_takes_what_css_says_it_takes_off_the_corner() {
        // Of a corner of 40 x 40: x^n + y^n = 1 leaves the box this much (the exact integrals for n = 4, 1 and 2).
        let cut_off = |s| (200.0 * 100.0 - shaped(s, 40.0, 0.0).path().area()) / 4.0 / 1600.0;
        for (shape, want) in [
            (CornerShape::Round, 1.0 - std::f64::consts::FRAC_PI_4),
            (CornerShape::Smooth, 1.0 - 0.927_037),
            (CornerShape::Cut, 0.5),
            (CornerShape::Scoop, std::f64::consts::FRAC_PI_4),
            (CornerShape::Notch, 1.0),
            (CornerShape::Superellipse(f64::INFINITY), 0.0),
            (CornerShape::Superellipse(-2.0), 0.927_037),
        ] {
            assert!((cut_off(shape) - want).abs() < 6e-4, "{shape:?}: {} not {want}", cut_off(shape));
        }
    }

    #[test]
    fn a_moved_outline_keeps_its_distance() {
        for shape in [
            CornerShape::Round,
            CornerShape::Smooth,
            CornerShape::Cut,
            CornerShape::Scoop,
            CornerShape::Notch,
            CornerShape::Superellipse(-0.5),
        ] {
            let whole = shaped(shape, 40.0, 0.0).path();
            for d in [1.0, 4.0, 10.0] {
                let inner = shaped(shape, 40.0, d).path();
                // The smooth one is moved by a formula: a tenth of the width at most, and never thicker than that.
                let off = match shape {
                    CornerShape::Smooth => 0.12 * d,
                    // Its corners into the box are pointed, as a square corner's are out of it.
                    CornerShape::Notch => 0.42 * d,
                    _ => 0.02,
                };
                let far: Vec<f64> = distances(&inner, &whole);
                assert!(
                    far.iter().all(|x| (x - d).abs() <= off),
                    "{shape:?} by {d}: {:?}",
                    far.iter().copied().fold((f64::MAX, 0.0f64), |a, x| (a.0.min(x), a.1.max(x)))
                );
            }
            let b = shaped(shape, 40.0, -6.0).path().bounding_box();
            assert!((b.x0 - 4.0).abs() < 1e-6 && (b.y1 - 126.0).abs() < 1e-6, "{shape:?}: {b:?}");
        }
    }

    #[test]
    fn odd_sizes_never_give_a_broken_outline() {
        for k in [-9.0, -3.0, -1.0, -0.2, 0.0, 0.3, 1.0, 2.0, 5.0, 9.0, f64::NAN, f64::INFINITY] {
            for radius in [0.0, 0.5, 3.0, 50.0] {
                for d in [-20.0, -1.0, 0.0, 0.5, 3.0, 49.0, 80.0] {
                    let s = shaped(CornerShape::Superellipse(k), radius, d);
                    let p = s.path();
                    assert!(p.is_finite() && !p.elements().is_empty(), "{k} {radius} {d}");
                    if d < 49.0 {
                        let (b, whole) = (p.bounding_box(), s.bounds());
                        assert!(
                            b.x0 >= whole.x0 - 1e-6
                                && b.x1 <= whole.x1 + 1e-6
                                && b.y0 >= whole.y0 - 1e-6
                                && b.y1 <= whole.y1 + 1e-6,
                            "{k} {radius} {d}: {b:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn an_animation_runs_through_the_shapes_between() {
        let half = CornerShape::lerp(CornerShape::Scoop, CornerShape::Round, 0.5);
        assert!(
            half.superellipse().abs() < 1e-9,
            "halfway between a scoop and a round corner is a cut one: {half:?}"
        );
        assert_eq!(CornerShape::lerp(CornerShape::Notch, CornerShape::Cut, 1.0), CornerShape::Cut);
        let near = CornerShape::lerp(CornerShape::Notch, CornerShape::Round, 0.01).superellipse();
        assert!(near < -4.0 && near.is_finite(), "{near}");
    }
}
