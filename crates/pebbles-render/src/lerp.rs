//! [`Lerp`]: a value between two others, for an animation (Flutter's `Color.lerp`, `EdgeInsets.lerp`, `BoxDecoration.lerp`, …).

use kurbo::Affine;
use pebbles_foundation::{Alignment, Color, EdgeInsets, Offset, Size};

use crate::{Border, BorderRadius, BorderSide, BoxDecoration, BoxShadow, CornerShape, Gradient};

/// A value `t` of the way (0 to 1) from one to another.
pub trait Lerp: Clone {
    fn lerp(a: &Self, b: &Self, t: f64) -> Self;
}

/// What has nothing in between: the new one shows from the middle on.
fn snap<T: Clone>(a: &T, b: &T, t: f64) -> T {
    if t < 0.5 { a.clone() } else { b.clone() }
}

impl Lerp for f64 {
    fn lerp(a: &f64, b: &f64, t: f64) -> f64 {
        a + (b - a) * t
    }
}

impl Lerp for f32 {
    fn lerp(a: &f32, b: &f32, t: f64) -> f32 {
        a + (b - a) * t as f32
    }
}

impl Lerp for Color {
    /// To or from a colour that isn't there the other one fades, it doesn't pass through black.
    fn lerp(a: &Color, b: &Color, t: f64) -> Color {
        let (mut x, mut y) = (a.components, b.components);
        if x[3] == 0.0 {
            x = [y[0], y[1], y[2], 0.0];
        } else if y[3] == 0.0 {
            y = [x[0], x[1], x[2], 0.0];
        }
        Color::new(std::array::from_fn(|i| f32::lerp(&x[i], &y[i], t)))
    }
}

impl Lerp for Offset {
    fn lerp(a: &Offset, b: &Offset, t: f64) -> Offset {
        Offset::new(f64::lerp(&a.x, &b.x, t), f64::lerp(&a.y, &b.y, t))
    }
}

impl Lerp for Size {
    fn lerp(a: &Size, b: &Size, t: f64) -> Size {
        Size::new(f64::lerp(&a.width, &b.width, t), f64::lerp(&a.height, &b.height, t))
    }
}

impl Lerp for Alignment {
    fn lerp(a: &Alignment, b: &Alignment, t: f64) -> Alignment {
        Alignment::new(f64::lerp(&a.x, &b.x, t), f64::lerp(&a.y, &b.y, t))
    }
}

impl Lerp for EdgeInsets {
    fn lerp(a: &EdgeInsets, b: &EdgeInsets, t: f64) -> EdgeInsets {
        EdgeInsets {
            left: f64::lerp(&a.left, &b.left, t),
            top: f64::lerp(&a.top, &b.top, t),
            right: f64::lerp(&a.right, &b.right, t),
            bottom: f64::lerp(&a.bottom, &b.bottom, t),
        }
    }
}

impl Lerp for BorderRadius {
    fn lerp(a: &BorderRadius, b: &BorderRadius, t: f64) -> BorderRadius {
        BorderRadius {
            top_left: f64::lerp(&a.top_left, &b.top_left, t),
            top_right: f64::lerp(&a.top_right, &b.top_right, t),
            bottom_right: f64::lerp(&a.bottom_right, &b.bottom_right, t),
            bottom_left: f64::lerp(&a.bottom_left, &b.bottom_left, t),
        }
    }
}

impl Lerp for Affine {
    /// Number by number: right for moving and scaling, near enough for small turns.
    fn lerp(a: &Affine, b: &Affine, t: f64) -> Affine {
        let (x, y) = (a.as_coeffs(), b.as_coeffs());
        Affine::new(std::array::from_fn(|i| f64::lerp(&x[i], &y[i], t)))
    }
}

impl Lerp for BorderSide {
    fn lerp(a: &BorderSide, b: &BorderSide, t: f64) -> BorderSide {
        BorderSide::lerp(*a, *b, t)
    }
}

impl Lerp for Border {
    fn lerp(a: &Border, b: &Border, t: f64) -> Border {
        Border {
            top: BorderSide::lerp(a.top, b.top, t),
            right: BorderSide::lerp(a.right, b.right, t),
            bottom: BorderSide::lerp(a.bottom, b.bottom, t),
            left: BorderSide::lerp(a.left, b.left, t),
        }
    }
}

impl Lerp for BoxShadow {
    fn lerp(a: &BoxShadow, b: &BoxShadow, t: f64) -> BoxShadow {
        BoxShadow {
            color: Lerp::lerp(&a.color, &b.color, t),
            offset: Lerp::lerp(&a.offset, &b.offset, t),
            blur: Lerp::lerp(&a.blur, &b.blur, t),
            spread: Lerp::lerp(&a.spread, &b.spread, t),
            sigma: match (a.sigma, b.sigma) {
                (Some(x), Some(y)) => Some(f64::lerp(&x, &y, t)),
                (x, y) => snap(&x, &y, t),
            },
            inset: snap(&a.inset, &b.inset, t),
        }
    }
}

/// A list of shadows; one that has no partner fades in or out where it is.
fn shadows(a: &[BoxShadow], b: &[BoxShadow], t: f64) -> Vec<BoxShadow> {
    let gone = |s: &BoxShadow| BoxShadow { color: s.color.with_alpha(0.0), ..*s };
    (0..a.len().max(b.len()))
        .filter_map(|i| match (a.get(i), b.get(i)) {
            (Some(x), Some(y)) => Some(Lerp::lerp(x, y, t)),
            (Some(x), None) => Some(Lerp::lerp(x, &gone(x), t)),
            (None, Some(y)) => Some(Lerp::lerp(&gone(y), y, t)),
            (None, None) => None,
        })
        .collect()
}

/// The gradient with its colours see-through to `alpha`.
fn faded(g: &Gradient, alpha: f64) -> Gradient {
    let mut g = g.clone();
    let fade = |c: &mut Color| *c = c.multiply_alpha(alpha as f32);
    match &mut g {
        Gradient::Linear { colors, .. }
        | Gradient::Radial { colors, .. }
        | Gradient::Sweep { colors, .. } => {
            colors.iter_mut().for_each(fade);
        }
        Gradient::CssLinear { stops, .. }
        | Gradient::CssRadial { stops, .. }
        | Gradient::CssConic { stops, .. } => stops.iter_mut().for_each(|(_, c)| fade(c)),
    }
    g
}

impl Lerp for Gradient {
    /// Two of a kind with as many colours change colour by colour; between others the one goes, then the other comes.
    fn lerp(a: &Gradient, b: &Gradient, t: f64) -> Gradient {
        let run = |x: &[(f32, Color)], y: &[(f32, Color)]| {
            x.iter().zip(y).map(|(p, q)| (f32::lerp(&p.0, &q.0, t), Lerp::lerp(&p.1, &q.1, t))).collect()
        };
        let pair = |x: (f64, f64), y: (f64, f64)| (f64::lerp(&x.0, &y.0, t), f64::lerp(&x.1, &y.1, t));
        match (a, b) {
            (
                Gradient::CssLinear { angle_deg: g, stops: x },
                Gradient::CssLinear { angle_deg: h, stops: y },
            ) if x.len() == y.len() => {
                Gradient::CssLinear { angle_deg: f64::lerp(g, h, t), stops: run(x, y) }
            }
            (
                Gradient::CssRadial { center: c, radii: r, stops: x },
                Gradient::CssRadial { center: d, radii: s, stops: y },
            ) if x.len() == y.len() => {
                Gradient::CssRadial { center: pair(*c, *d), radii: pair(*r, *s), stops: run(x, y) }
            }
            (
                Gradient::CssConic { angle_deg: g, center: c, stops: x },
                Gradient::CssConic { angle_deg: h, center: d, stops: y },
            ) if x.len() == y.len() => {
                Gradient::CssConic { angle_deg: f64::lerp(g, h, t), center: pair(*c, *d), stops: run(x, y) }
            }
            (
                Gradient::Linear { begin, end, colors: x, paint: p },
                Gradient::Linear { begin: begin2, end: end2, colors: y, paint: q },
            ) if x.len() == y.len() && p == q => Gradient::Linear {
                begin: Lerp::lerp(begin, begin2, t),
                end: Lerp::lerp(end, end2, t),
                colors: x.iter().zip(y).map(|(m, n)| Lerp::lerp(m, n, t)).collect(),
                paint: p.clone(),
            },
            _ if a == b => a.clone(),
            _ if t < 0.5 => faded(a, 1.0 - 2.0 * t),
            _ => faded(b, 2.0 * t - 1.0),
        }
    }
}

/// Two settings that may be missing; `gone` is what a missing one is beside the other.
fn maybe<T: Lerp>(a: &Option<T>, b: &Option<T>, t: f64, gone: impl Fn(&T) -> T) -> Option<T> {
    match (a, b) {
        (Some(x), Some(y)) => Some(T::lerp(x, y, t)),
        (Some(x), None) if t < 1.0 => Some(T::lerp(x, &gone(x), t)),
        (None, Some(y)) if t > 0.0 => Some(T::lerp(&gone(y), y, t)),
        _ => None,
    }
}

impl Lerp for BoxDecoration {
    /// Fill, gradient, border, corners, shadows and outline change bit by bit (what is missing on one side fades); the
    /// pictures, the shape, the blend and further backgrounds change in the middle.
    fn lerp(a: &BoxDecoration, b: &BoxDecoration, t: f64) -> BoxDecoration {
        let near = if t < 0.5 { a } else { b };
        let clear = |s: BorderSide| BorderSide { color: s.color.with_alpha(0.0), ..s };
        BoxDecoration {
            color: maybe(&a.color, &b.color, t, |c| c.with_alpha(0.0)),
            gradient: maybe(&a.gradient, &b.gradient, t, |g| faded(g, 0.0)),
            border: maybe(&a.border, &b.border, t, |_| Border::all(BorderSide::NONE)),
            border_gradient: maybe(&a.border_gradient, &b.border_gradient, t, |g| faded(g, 0.0)),
            radius: Lerp::lerp(&a.radius, &b.radius, t),
            corner_shape: CornerShape::lerp(a.corner_shape, b.corner_shape, t),
            shadows: shadows(&a.shadows, &b.shadows, t),
            outline: maybe(&a.outline, &b.outline, t, |s| clear(*s)),
            outline_offset: match (a.outline, b.outline) {
                (Some(_), Some(_)) => f64::lerp(&a.outline_offset, &b.outline_offset, t),
                (None, _) => b.outline_offset,
                (_, None) => a.outline_offset,
            },
            shape: near.shape,
            image: near.image.clone(),
            image_fit: near.image_fit,
            blend: near.blend,
            backgrounds: near.backgrounds.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Color = Color::from_rgba8(255, 0, 0, 255);
    const BLUE: Color = Color::from_rgba8(0, 0, 255, 255);

    #[test]
    fn a_decoration_changes_bit_by_bit_and_what_is_missing_fades() {
        let a = BoxDecoration::new().color(RED).radius(BorderRadius::all(4.0));
        let b = BoxDecoration::new()
            .gradient(Gradient::css_linear(90.0, [(None, RED), (None, BLUE)]))
            .radius(BorderRadius::all(12.0))
            .border(Border::new(BLUE, 2.0))
            .shadow(BoxShadow::css(BLUE, Offset::new(0.0, 8.0), 10.0, 0.0));
        let m = BoxDecoration::lerp(&a, &b, 0.25);
        assert_eq!(m.radius, BorderRadius::all(6.0));
        assert_eq!(m.color.map(|c| c.to_rgba8().a), Some(191), "the fill goes");
        let Some(Gradient::CssLinear { stops, .. }) = &m.gradient else { panic!("a gradient") };
        assert_eq!(stops[1].1.to_rgba8().to_u8_array(), [0, 0, 255, 64], "the gradient comes");
        assert_eq!(m.border.map(|b| b.top.width), Some(0.5));
        assert_eq!((m.shadows.len(), m.shadows[0].color.to_rgba8().a, m.shadows[0].offset.y), (1, 64, 8.0));
        for (t, whole) in [(0.0, &a), (1.0, &b)] {
            let m = BoxDecoration::lerp(&a, &b, t);
            assert_eq!(
                (m.color.is_some(), m.gradient.is_some()),
                (whole.color.is_some(), whole.gradient.is_some())
            );
        }
    }

    #[test]
    fn a_colour_fades_to_nothing_without_getting_dark() {
        let m = <Color as Lerp>::lerp(&RED, &Color::from_rgba8(0, 0, 0, 0), 0.5).to_rgba8();
        assert_eq!((m.r, m.g, m.b, m.a), (255, 0, 0, 128));
        let turn = <Affine as Lerp>::lerp(&Affine::IDENTITY, &Affine::scale(2.0), 0.5);
        assert_eq!(turn.as_coeffs(), [1.5, 0.0, 0.0, 1.5, 0.0, 0.0]);
    }
}
