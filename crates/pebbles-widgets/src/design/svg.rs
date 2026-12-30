//! A small SVG rasteriser for icons and drawings (the `svg` feature), for [`ImageView`](crate::ImageView) and
//! [`use_image`](crate::use_image):
//! `svg` (viewBox / width / height), `g`, `path`, `rect`, `circle`, `ellipse`, `line`,
//! `polyline`, `polygon`, `use` of `defs`; `fill` / `stroke` / `stroke-width` /
//! `opacity` / `fill-opacity` / `stroke-opacity` / `fill-rule` as attributes or in
//! `style`, inherited through groups; `transform` (matrix, translate, scale, rotate,
//! skewX, skewY); linear and radial gradients by their stops (linear ones as gradients,
//! radial ones as their mean colour); `mask`, `clip-path`, `stroke-dasharray`. Text and filters are ignored.
//! Paths are parsed by kurbo and filled by tiny-skia (anti-aliased); the result is
//! straight-alpha RGBA.

use std::collections::HashMap;

use kurbo::{Affine, BezPath, PathEl, Shape};
use tiny_skia::{
    Color as SkColor, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Mask, MaskType, Paint,
    PathBuilder, Pixmap, PixmapPaint, Point as SkPoint, SpreadMode, Stroke, StrokeDash, Transform,
};

/// A paint server: a solid colour or a gradient.
#[derive(Clone, Debug)]
enum Fill {
    None,
    Color([f32; 4]),
    Linear { stops: Vec<(f32, [f32; 4])>, from: (f64, f64), to: (f64, f64), user_space: bool },
}

#[derive(Clone, Debug)]
struct Style {
    fill: Fill,
    stroke: Fill,
    stroke_width: f64,
    cap: LineCap,
    join: LineJoin,
    /// Dash and gap lengths (none: a full line) and where along them the line starts.
    dash: Vec<f64>,
    dash_offset: f64,
    opacity: f32,
    fill_opacity: f32,
    stroke_opacity: f32,
    even_odd: bool,
    current_color: [f32; 4],
}

impl Default for Style {
    fn default() -> Self {
        Style {
            fill: Fill::Color([0.0, 0.0, 0.0, 1.0]),
            stroke: Fill::None,
            stroke_width: 1.0,
            cap: LineCap::Butt,
            join: LineJoin::Miter,
            dash: Vec::new(),
            dash_offset: 0.0,
            opacity: 1.0,
            fill_opacity: 1.0,
            stroke_opacity: 1.0,
            even_odd: false,
            current_color: [0.0, 0.0, 0.0, 1.0],
        }
    }
}

fn named(name: &str) -> Option<[u8; 3]> {
    Some(match name {
        "black" => [0, 0, 0],
        "white" => [255, 255, 255],
        "red" => [255, 0, 0],
        "green" => [0, 128, 0],
        "lime" => [0, 255, 0],
        "blue" => [0, 0, 255],
        "yellow" => [255, 255, 0],
        "orange" => [255, 165, 0],
        "purple" => [128, 0, 128],
        "gray" | "grey" => [128, 128, 128],
        "silver" => [192, 192, 192],
        "navy" => [0, 0, 128],
        "teal" => [0, 128, 128],
        "maroon" => [128, 0, 0],
        "olive" => [128, 128, 0],
        "aqua" | "cyan" => [0, 255, 255],
        "fuchsia" | "magenta" => [255, 0, 255],
        _ => return None,
    })
}

/// Parse an SVG colour (`#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb()`, `rgba()`, names).
fn parse_rgba(s: &str) -> Option<[f32; 4]> {
    let s = s.trim();
    if let Some(h) = s.strip_prefix('#') {
        if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        // One digit counts twice (`#f80` is `#ff8800`).
        let short = matches!(h.len(), 3 | 4);
        if !short && !matches!(h.len(), 6 | 8) {
            return None;
        }
        let at = |i: usize| {
            let v = if short {
                u8::from_str_radix(h.get(i..=i)?, 16).ok()? * 17
            } else {
                u8::from_str_radix(h.get(2 * i..2 * i + 2)?, 16).ok()?
            };
            Some(f32::from(v) / 255.0)
        };
        return Some([at(0)?, at(1)?, at(2)?, at(3).unwrap_or(1.0)]);
    }
    if let Some(inner) =
        s.strip_prefix("rgba(").or_else(|| s.strip_prefix("rgb(")).and_then(|r| r.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        let ch = |p: &str| -> Option<f32> {
            Some(match p.strip_suffix('%') {
                Some(pc) => pc.parse::<f32>().ok()? / 100.0,
                None => p.parse::<f32>().ok()? / 255.0,
            })
        };
        let a = parts.get(3).and_then(|p| p.parse::<f32>().ok()).unwrap_or(1.0);
        return Some([ch(parts.first()?)?, ch(parts.get(1)?)?, ch(parts.get(2)?)?, a]);
    }
    let [r, g, b] = named(&s.to_ascii_lowercase())?;
    Some([f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0, 1.0])
}

fn num(s: &str) -> Option<f64> {
    let s = s.trim();
    let s = s.strip_suffix("px").unwrap_or(s);
    if let Some(p) = s.strip_suffix('%') {
        return p.parse::<f64>().ok().map(|v| v / 100.0);
    }
    s.parse().ok()
}

fn numbers(s: &str) -> Vec<f64> {
    s.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|x| !x.is_empty())
        .filter_map(|x| x.parse().ok())
        .collect()
}

/// Parse a `transform` list.
fn parse_transform(s: &str) -> Affine {
    let mut out = Affine::IDENTITY;
    let mut rest = s;
    while let Some(open) = rest.find('(') {
        let name = rest[..open].trim().trim_start_matches(',').trim();
        let Some(close) = rest[open..].find(')') else {
            break;
        };
        let a = numbers(&rest[open + 1..open + close]);
        let g = |i: usize| a.get(i).copied().unwrap_or(0.0);
        let t = match name {
            "matrix" if a.len() == 6 => Affine::new([g(0), g(1), g(2), g(3), g(4), g(5)]),
            "translate" => Affine::translate((g(0), g(1))),
            "scale" => {
                let sx = a.first().copied().unwrap_or(1.0);
                Affine::scale_non_uniform(sx, a.get(1).copied().unwrap_or(sx))
            }
            "rotate" => {
                let r = Affine::rotate(g(0).to_radians());
                if a.len() >= 3 {
                    Affine::translate((g(1), g(2))) * r * Affine::translate((-g(1), -g(2)))
                } else {
                    r
                }
            }
            "skewX" => Affine::skew(g(0).to_radians().tan(), 0.0),
            "skewY" => Affine::skew(0.0, g(0).to_radians().tan()),
            _ => Affine::IDENTITY,
        };
        out *= t;
        rest = &rest[open + close + 1..];
    }
    out
}

struct Ctx<'a> {
    pixmap: Pixmap,
    by_id: HashMap<&'a str, roxmltree::Node<'a, 'a>>,
}

/// An attribute, from the element or its `style`.
fn attr<'a>(n: roxmltree::Node<'a, 'a>, name: &str) -> Option<&'a str> {
    if let Some(st) = n.attribute("style") {
        for decl in st.split(';') {
            if let Some((k, v)) = decl.split_once(':')
                && k.trim() == name
            {
                return Some(v.trim());
            }
        }
    }
    n.attribute(name)
}

impl<'a> Ctx<'a> {
    fn paint_of(&self, v: &str, st: &Style) -> Fill {
        let v = v.trim();
        if v == "none" || v == "transparent" {
            return Fill::None;
        }
        if v == "currentColor" {
            return Fill::Color(st.current_color);
        }
        if let Some(id) = v
            .strip_prefix("url(#")
            .and_then(|r| r.split(')').next())
            .map(|r| r.trim_matches(|c| c == '"' || c == '\''))
        {
            let fallback = v.split(')').nth(1).map(str::trim).and_then(parse_rgba);
            return self.gradient(id, 0).or(fallback.map(Fill::Color)).unwrap_or(Fill::None);
        }
        parse_rgba(v).map(Fill::Color).unwrap_or(Fill::None)
    }

    fn gradient(&self, id: &str, depth: usize) -> Option<Fill> {
        let g = *self.by_id.get(id)?;
        let mut stops: Vec<(f32, [f32; 4])> = Vec::new();
        for s in g.children().filter(|c| c.has_tag_name("stop")) {
            let off = s.attribute("offset").and_then(num).unwrap_or(0.0) as f32;
            let mut c = attr(s, "stop-color").and_then(parse_rgba).unwrap_or([0.0, 0.0, 0.0, 1.0]);
            c[3] *= attr(s, "stop-opacity").and_then(num).unwrap_or(1.0) as f32;
            stops.push((off.clamp(0.0, 1.0), c));
        }
        // `href` inherits the stops of another gradient.
        if stops.is_empty() && depth < 8 {
            let href =
                g.attribute(("http://www.w3.org/1999/xlink", "href")).or_else(|| g.attribute("href"))?;
            let inherited = self.gradient(href.trim_start_matches('#'), depth + 1)?;
            stops = match inherited {
                Fill::Linear { stops, .. } => stops,
                Fill::Color(c) => vec![(0.0, c)],
                Fill::None => return None,
            };
        }
        if stops.is_empty() {
            return None;
        }
        if g.has_tag_name("linearGradient") {
            let user_space = g.attribute("gradientUnits") == Some("userSpaceOnUse");
            let a = |k: &str, d: f64| g.attribute(k).and_then(num).unwrap_or(d);
            return Some(Fill::Linear {
                stops,
                from: (a("x1", 0.0), a("y1", 0.0)),
                to: (a("x2", 1.0), a("y2", 0.0)),
                user_space,
            });
        }
        // Radial (or anything else): the mean colour.
        let n = stops.len() as f32;
        let mut m = [0.0f32; 4];
        for (_, c) in &stops {
            for i in 0..4 {
                m[i] += c[i] / n;
            }
        }
        Some(Fill::Color(m))
    }

    fn style_of(&self, n: roxmltree::Node<'a, 'a>, parent: &Style) -> Style {
        let mut st = parent.clone();
        if let Some(c) = attr(n, "color").and_then(parse_rgba) {
            st.current_color = c;
        }
        if let Some(v) = attr(n, "fill") {
            st.fill = self.paint_of(v, &st);
        }
        if let Some(v) = attr(n, "stroke") {
            st.stroke = self.paint_of(v, &st);
        }
        if let Some(v) = attr(n, "stroke-width").and_then(num) {
            st.stroke_width = v;
        }
        match attr(n, "stroke-linecap") {
            Some("round") => st.cap = LineCap::Round,
            Some("square") => st.cap = LineCap::Square,
            Some(_) => st.cap = LineCap::Butt,
            None => {}
        }
        match attr(n, "stroke-linejoin") {
            Some("round") => st.join = LineJoin::Round,
            Some("bevel") => st.join = LineJoin::Bevel,
            Some(_) => st.join = LineJoin::Miter,
            None => {}
        }
        if let Some(v) = attr(n, "stroke-dasharray") {
            // An odd list is repeated; one with a negative length or no length at all is a full line.
            let mut d = numbers(v);
            if d.len() % 2 == 1 {
                d.extend(d.clone());
            }
            st.dash = if d.iter().any(|x| *x < 0.0) || d.iter().sum::<f64>() <= 0.0 { Vec::new() } else { d };
        }
        if let Some(v) = attr(n, "stroke-dashoffset").and_then(num) {
            st.dash_offset = v;
        }
        if let Some(v) = attr(n, "fill-opacity").and_then(num) {
            st.fill_opacity = v as f32;
        }
        if let Some(v) = attr(n, "stroke-opacity").and_then(num) {
            st.stroke_opacity = v as f32;
        }
        if let Some(v) = attr(n, "fill-rule") {
            st.even_odd = v == "evenodd";
        }
        // Group opacity is approximated by multiplying into the children.
        st.opacity = parent.opacity * attr(n, "opacity").and_then(num).unwrap_or(1.0) as f32;
        st
    }

    fn shape(n: roxmltree::Node<'_, '_>) -> Option<BezPath> {
        let a = |k: &str| n.attribute(k).and_then(num).unwrap_or(0.0);
        Some(match n.tag_name().name() {
            "path" => BezPath::from_svg(n.attribute("d")?).ok()?,
            "rect" => {
                let (w, h) = (a("width"), a("height"));
                if w <= 0.0 || h <= 0.0 {
                    return None;
                }
                let r = kurbo::Rect::new(a("x"), a("y"), a("x") + w, a("y") + h);
                let rx = n.attribute("rx").and_then(num);
                let ry = n.attribute("ry").and_then(num);
                let rad = rx.or(ry).unwrap_or(0.0).min(w / 2.0).min(h / 2.0);
                if rad > 0.0 { kurbo::RoundedRect::from_rect(r, rad).to_path(0.05) } else { r.to_path(0.05) }
            }
            "circle" => kurbo::Circle::new((a("cx"), a("cy")), a("r")).to_path(0.05),
            "ellipse" => kurbo::Ellipse::new((a("cx"), a("cy")), (a("rx"), a("ry")), 0.0).to_path(0.05),
            "line" => {
                let mut p = BezPath::new();
                p.move_to((a("x1"), a("y1")));
                p.line_to((a("x2"), a("y2")));
                p
            }
            "polyline" | "polygon" => {
                let v = numbers(n.attribute("points")?);
                let mut p = BezPath::new();
                for (i, xy) in v.chunks_exact(2).enumerate() {
                    if i == 0 {
                        p.move_to((xy[0], xy[1]));
                    } else {
                        p.line_to((xy[0], xy[1]));
                    }
                }
                if n.has_tag_name("polygon") {
                    p.close_path();
                }
                p
            }
            _ => return None,
        })
    }

    fn sk_path(p: &BezPath) -> Option<tiny_skia::Path> {
        let mut b = PathBuilder::new();
        for el in p.elements() {
            match *el {
                PathEl::MoveTo(q) => b.move_to(q.x as f32, q.y as f32),
                PathEl::LineTo(q) => b.line_to(q.x as f32, q.y as f32),
                PathEl::QuadTo(c, q) => b.quad_to(c.x as f32, c.y as f32, q.x as f32, q.y as f32),
                PathEl::CurveTo(c1, c2, q) => {
                    b.cubic_to(c1.x as f32, c1.y as f32, c2.x as f32, c2.y as f32, q.x as f32, q.y as f32)
                }
                PathEl::ClosePath => b.close(),
            }
        }
        b.finish()
    }

    fn paint(&self, f: &Fill, alpha: f32, bbox: kurbo::Rect, xf: Affine) -> Option<Paint<'static>> {
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        match f {
            Fill::None => return None,
            Fill::Color(c) => {
                paint.set_color(SkColor::from_rgba(c[0], c[1], c[2], (c[3] * alpha).clamp(0.0, 1.0))?);
            }
            Fill::Linear { stops, from, to, user_space } => {
                let map = |(x, y): (f64, f64)| -> kurbo::Point {
                    let p = if *user_space {
                        kurbo::Point::new(x, y)
                    } else {
                        kurbo::Point::new(bbox.x0 + x * bbox.width(), bbox.y0 + y * bbox.height())
                    };
                    xf * p
                };
                let (a, b) = (map(*from), map(*to));
                let st: Vec<GradientStop> = stops
                    .iter()
                    .filter_map(|(o, c)| {
                        Some(GradientStop::new(
                            *o,
                            SkColor::from_rgba(c[0], c[1], c[2], (c[3] * alpha).clamp(0.0, 1.0))?,
                        ))
                    })
                    .collect();
                if st.len() == 1 {
                    let c = stops[0].1;
                    paint.set_color(SkColor::from_rgba(c[0], c[1], c[2], (c[3] * alpha).clamp(0.0, 1.0))?);
                } else {
                    paint.shader = LinearGradient::new(
                        SkPoint::from_xy(a.x as f32, a.y as f32),
                        SkPoint::from_xy(b.x as f32, b.y as f32),
                        st,
                        SpreadMode::Pad,
                        Transform::identity(),
                    )?;
                }
            }
        }
        Some(paint)
    }

    /// The element that `mask="url(#id)"` or `clip-path="url(#id)"` on `n` names.
    fn cover(&self, n: roxmltree::Node<'a, 'a>, name: &str) -> Option<roxmltree::Node<'a, 'a>> {
        let id = attr(n, name)?.trim().strip_prefix("url(#")?.split(')').next()?;
        self.by_id.get(id).copied().filter(|m| {
            m.attribute("clipPathUnits") != Some("objectBoundingBox")
                && m.attribute("maskContentUnits") != Some("objectBoundingBox")
        })
    }

    fn draw(&mut self, n: roxmltree::Node<'a, 'a>, xf: Affine, parent: &Style, depth: usize) {
        if depth > 32 || !n.is_element() {
            return;
        }
        // A masked or clipped element is drawn on a layer of its own, cut, and laid over what is there.
        let covers =
            [(self.cover(n, "mask"), MaskType::Luminance), (self.cover(n, "clip-path"), MaskType::Alpha)];
        if covers.iter().all(|(c, _)| c.is_none()) {
            return self.draw_plain(n, xf, parent, depth);
        }
        let Some(layer) = Pixmap::new(self.pixmap.width(), self.pixmap.height()) else { return };
        let under = std::mem::replace(&mut self.pixmap, layer);
        self.draw_plain(n, xf, parent, depth);
        // The cover's own shapes are in the element's units, so its `transform` counts for them too.
        let at = n.attribute("transform").map_or(xf, |t| xf * parse_transform(t));
        for (c, kind) in covers {
            let Some(c) = c else { continue };
            let Some(shape) = Pixmap::new(under.width(), under.height()) else { continue };
            let drawn = std::mem::replace(&mut self.pixmap, shape);
            let at = c.attribute("transform").map_or(at, |t| at * parse_transform(t));
            for k in c.children() {
                self.draw(k, at, &Style::default(), depth + 1);
            }
            let shape = std::mem::replace(&mut self.pixmap, drawn);
            self.pixmap.apply_mask(&Mask::from_pixmap(shape.as_ref(), kind));
        }
        let layer = std::mem::replace(&mut self.pixmap, under);
        self.pixmap.draw_pixmap(0, 0, layer.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }

    fn draw_plain(&mut self, n: roxmltree::Node<'a, 'a>, xf: Affine, parent: &Style, depth: usize) {
        let name = n.tag_name().name();
        if matches!(
            name,
            "defs"
                | "linearGradient"
                | "radialGradient"
                | "clipPath"
                | "mask"
                | "symbol"
                | "style"
                | "title"
                | "desc"
                | "metadata"
                | "filter"
                | "pattern"
                | "text"
        ) || attr(n, "display") == Some("none")
        {
            return;
        }
        let st = self.style_of(n, parent);
        let xf = match n.attribute("transform") {
            Some(t) => xf * parse_transform(t),
            None => xf,
        };
        if name == "use" {
            let href = n.attribute(("http://www.w3.org/1999/xlink", "href")).or_else(|| n.attribute("href"));
            if let Some(target) = href.and_then(|h| self.by_id.get(h.trim_start_matches('#')).copied()) {
                let a = |k: &str| n.attribute(k).and_then(num).unwrap_or(0.0);
                let xf = xf * Affine::translate((a("x"), a("y")));
                if target.has_tag_name("symbol") {
                    for c in target.children() {
                        self.draw(c, xf, &st, depth + 1);
                    }
                } else {
                    self.draw(target, xf, &st, depth + 1);
                }
            }
            return;
        }
        if matches!(name, "g" | "svg" | "a" | "switch") {
            for c in n.children() {
                self.draw(c, xf, &st, depth + 1);
            }
            return;
        }
        let Some(local) = Self::shape(n) else { return };
        let bbox = local.bounding_box();
        let path = xf * local;
        let Some(sk) = Self::sk_path(&path) else {
            return;
        };
        if let Some(p) = self.paint(&st.fill, st.fill_opacity * st.opacity, bbox, xf) {
            let rule = if st.even_odd { FillRule::EvenOdd } else { FillRule::Winding };
            self.pixmap.fill_path(&sk, &p, rule, Transform::identity(), None);
        }
        if let Some(p) = self.paint(&st.stroke, st.stroke_opacity * st.opacity, bbox, xf) {
            // Uniform-scale approximation of the stroke width under the transform.
            let scale = (xf.determinant().abs()).sqrt();
            let stroke = Stroke {
                width: (st.stroke_width * scale).max(0.0) as f32,
                line_cap: st.cap,
                line_join: st.join,
                dash: StrokeDash::new(
                    st.dash.iter().map(|d| (d * scale) as f32).collect(),
                    (st.dash_offset * scale) as f32,
                ),
                ..Stroke::default()
            };
            self.pixmap.stroke_path(&sk, &p, &stroke, Transform::identity(), None);
        }
    }
}

/// The intrinsic aspect (width / height) of an SVG document.
fn view_box(root: roxmltree::Node<'_, '_>) -> (f64, f64, f64, f64) {
    if let Some(vb) = root.attribute("viewBox") {
        let v = numbers(vb);
        if v.len() == 4 && v[2] > 0.0 && v[3] > 0.0 {
            return (v[0], v[1], v[2], v[3]);
        }
    }
    let w = root.attribute("width").and_then(num).unwrap_or(16.0);
    let h = root.attribute("height").and_then(num).unwrap_or(16.0);
    (0.0, 0.0, w.max(1.0), h.max(1.0))
}

/// The picture's own size (its `width` and `height`, else its view box); `None`: it isn't an SVG.
pub fn size_of(svg: &str) -> Option<(f64, f64)> {
    let doc = roxmltree::Document::parse_with_options(
        svg,
        roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() },
    )
    .ok()?;
    let root = doc.root_element();
    if !root.has_tag_name("svg") {
        return None;
    }
    let (_, _, w, h) = view_box(root);
    let own = |k: &str| {
        root.attribute(k)
            .and_then(|v| v.trim().trim_end_matches("px").parse::<f64>().ok())
            .filter(|v| *v > 0.0)
    };
    Some(match (own("width"), own("height")) {
        (Some(a), Some(b)) => (a, b),
        (Some(a), None) => (a, a * h / w),
        (None, Some(b)) => (b * w / h, b),
        (None, None) => (w, h),
    })
}

/// Rasterise SVG source into a `w`×`h` straight-alpha RGBA buffer, fitted into the box
/// preserving its aspect ratio (centered, as `xMidYMid meet`).
pub fn rasterize(svg: &str, w: u32, h: u32) -> Result<Vec<u8>, String> {
    let doc = roxmltree::Document::parse_with_options(
        svg,
        roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() },
    )
    .map_err(|e| e.to_string())?;
    let root = doc.root_element();
    if !root.has_tag_name("svg") {
        return Err("not an <svg> document".into());
    }
    let pixmap = Pixmap::new(w.max(1), h.max(1)).ok_or("bad size")?;
    let by_id = doc.descendants().filter_map(|n| n.attribute("id").map(|id| (id, n))).collect();
    let mut cx = Ctx { pixmap, by_id };
    let (vx, vy, vw, vh) = view_box(root);
    let s = (f64::from(w) / vw).min(f64::from(h) / vh);
    let (ox, oy) = ((f64::from(w) - vw * s) / 2.0, (f64::from(h) - vh * s) / 2.0);
    let xf = Affine::translate((ox, oy)) * Affine::scale(s) * Affine::translate((-vx, -vy));
    // The picture's own `color`, `fill` and `stroke` hold for all in it.
    let st = cx.style_of(root, &Style::default());
    for c in root.children() {
        cx.draw(c, xf, &st, 0);
    }
    Ok(unpremultiply(&cx.pixmap))
}

/// A pixmap's pixels as straight-alpha RGBA.
pub fn unpremultiply(p: &Pixmap) -> Vec<u8> {
    let mut out = Vec::with_capacity(p.pixels().len() * 4);
    for px in p.pixels() {
        let c = px.demultiply();
        out.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(buf: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    }

    #[test]
    fn fills_paths_shapes_groups_and_transforms() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16">
            <path fill="#ff0000" d="M0 0h8v8H0z"/>
            <g fill="#00ff00" transform="translate(8 0)"><rect width="8" height="8"/></g>
            <circle cx="4" cy="12" r="3" style="fill:#0000ff"/>
            <rect x="8" y="8" width="8" height="8" fill="none" stroke="#ffffff" stroke-width="2"/>
        </svg>"##;
        let b = rasterize(svg, 32, 32).unwrap();
        assert_eq!(px(&b, 32, 4, 4), [255, 0, 0, 255]);
        assert_eq!(px(&b, 32, 24, 4), [0, 255, 0, 255]);
        assert_eq!(px(&b, 32, 8, 24), [0, 0, 255, 255]);
        assert_eq!(px(&b, 32, 0, 31), [0, 0, 0, 0], "outside every shape");
        assert_eq!(px(&b, 32, 24, 24)[3], 0, "unfilled rect interior");
        assert_eq!(px(&b, 32, 16, 24), [255, 255, 255, 255], "its stroke");
    }

    #[test]
    fn the_root_gives_its_colours_to_what_is_in_it() {
        let b = rasterize(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8" fill="none" color="#0000ff"><path d="M0 0h4v8H0z"/><path d="M4 0h4v8H4z" fill="currentColor"/></svg>"##, 8, 8).unwrap();
        assert_eq!((px(&b, 8, 1, 4)[3], px(&b, 8, 6, 4)), (0, [0, 0, 255, 255]));
    }

    /// Pictures of the template pack: a sheet behind a folder (a mask), a donut of dashed rings, a cropped photo (a clip path).
    #[test]
    fn masks_clips_and_dashes() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16">
            <mask id="m"><rect width="16" height="16" fill="#fff"/><rect x="4" width="4" height="8" fill="#000"/></mask>
            <clipPath id="c"><rect y="8" width="8" height="4"/></clipPath>
            <g mask="url(#m)"><rect width="8" height="8" fill="#ff0000"/></g>
            <rect y="8" width="16" height="8" fill="#0000ff" clip-path="url(#c)"/>
            <path d="M8 2h8" stroke="#00ff00" stroke-width="4" stroke-dasharray="2"/>
        </svg>"##;
        let b = rasterize(svg, 32, 32).unwrap();
        assert_eq!(
            (px(&b, 32, 4, 4), px(&b, 32, 12, 4)[3]),
            ([255, 0, 0, 255], 0),
            "the mask's black part is cut"
        );
        assert_eq!(
            (px(&b, 32, 4, 20), px(&b, 32, 4, 28)[3], px(&b, 32, 20, 20)[3]),
            ([0, 0, 255, 255], 0, 0),
            "only inside the clip"
        );
        assert_eq!(
            (px(&b, 32, 18, 4), px(&b, 32, 22, 4)[3], px(&b, 32, 26, 4)),
            ([0, 255, 0, 255], 0, [0, 255, 0, 255]),
            "a dash, a gap, a dash"
        );
    }

    #[test]
    fn gradients_use_and_aspect_fit() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="32" height="16">
            <defs>
              <linearGradient id="g"><stop offset="0" stop-color="#000"/><stop offset="1" stop-color="#fff"/></linearGradient>
              <path id="sq" d="M0 0h16v16H0z"/>
            </defs>
            <use xlink:href="#sq" fill="url(#g)"/>
            <use href="#sq" x="16" fill="rgb(10, 20, 30)"/>
        </svg>"##;
        let b = rasterize(svg, 32, 32).unwrap();
        // 32x16 into 32x32: centered vertically (rows 8..24).
        assert_eq!(px(&b, 32, 1, 2)[3], 0);
        let (l, r) = (px(&b, 32, 1, 16), px(&b, 32, 14, 16));
        assert!(l[0] < 30 && r[0] > 200, "gradient left {l:?} right {r:?}");
        assert_eq!(px(&b, 32, 24, 16), [10, 20, 30, 255]);
        assert!(rasterize("<html/>", 4, 4).is_err());
    }
}
