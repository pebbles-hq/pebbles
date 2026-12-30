//! [`BoxDecoration`] — the visual styling a box can paint: background color,
//! border, corner radius and drop shadows. This is what makes cards, buttons,
//! inputs and surfaces look like a design system rather than flat rectangles.

use pebbles_foundation::{Alignment, Color, Offset};
/// A ready-to-paint background image (peniko's image brush).
pub use peniko::ImageBrush as Image;
pub use peniko::Mix as BlendMode;

/// Build a paintable [`Image`] from raw, straight-alpha RGBA8 pixels
/// (`width * height * 4` bytes, row-major). Decoders (PNG/JPEG) go through this.
pub fn image_from_rgba8(width: u32, height: u32, rgba: Vec<u8>) -> Image {
    use peniko::{Blob, ImageAlphaType, ImageBrush, ImageData, ImageFormat};
    let data = ImageData {
        data: Blob::from(rgba),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width,
        height,
    };
    ImageBrush::new(data)
}

/// How a background [`Image`] is scaled to fill its box (like CSS `object-fit`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageFit {
    /// Scale to cover the whole box, cropping overflow (the default).
    #[default]
    Cover,
    /// Scale to fit entirely inside the box (may letterbox).
    Contain,
    /// Stretch to exactly fill the box (may distort).
    Fill,
    /// No scaling — natural size, centered.
    None,
    /// As wide as the box, whatever the height.
    FitWidth,
    /// As high as the box, whatever the width.
    FitHeight,
    /// As `Contain`, but never larger than the picture's own size.
    ScaleDown,
}

impl ImageFit {
    /// The scale of a `w` × `h` picture in a box of `bw` × `bh`.
    pub(crate) fn scale(self, (w, h): (f64, f64), (bw, bh): (f64, f64)) -> (f64, f64) {
        let (x, y) = (bw / w, bh / h);
        let both = |s| (s, s);
        match self {
            ImageFit::Cover => both(x.max(y)),
            ImageFit::Contain => both(x.min(y)),
            ImageFit::Fill => (x, y),
            ImageFit::None => both(1.0),
            ImageFit::FitWidth => both(x),
            ImageFit::FitHeight => both(y),
            ImageFit::ScaleDown => both(x.min(y).min(1.0)),
        }
    }
}

/// How a picture fills the room around it (Flutter `ImageRepeat`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageRepeat {
    /// Drawn once.
    #[default]
    NoRepeat,
    /// Side by side in both directions.
    Repeat,
    RepeatX,
    RepeatY,
}

/// The picture behind a box (Flutter `DecorationImage`). A plain [`Image`] works wherever one is asked for.
///
/// ```
/// use pebbles_foundation::Alignment;
/// use pebbles_render::{BoxDecoration, DecorationImage, ImageRepeat, image_from_rgba8};
/// let dots = image_from_rgba8(2, 2, vec![255; 16]);
/// let d = BoxDecoration::new()
///     .image(DecorationImage::new(dots).repeat(ImageRepeat::Repeat).alignment(Alignment::TOP_LEFT).opacity(0.4));
/// assert!(d.image.is_some());
/// ```
#[derive(Clone, Debug)]
pub struct DecorationImage {
    pub image: Image,
    /// `None`: the decoration's `image_fit`.
    pub fit: Option<ImageFit>,
    /// Where the picture sits when it is smaller or larger than the box.
    pub alignment: Alignment,
    /// How far from there, in logical pixels (CSS `background-position` in px, with the alignment at the top left).
    pub offset: Offset,
    pub repeat: ImageRepeat,
    /// 0 (not there) to 1.
    pub opacity: f64,
    /// A colour mixed into the picture (Flutter `ColorFilter.mode`).
    pub color_filter: Option<(Color, BlendMode)>,
    /// The part of the picture (in its own pixels) that stretches; what is around it keeps its size (nine
    /// slices). The picture then fills the box: fit, alignment and repeat don't apply.
    pub center_slice: Option<kurbo::Rect>,
    /// How many of the picture's pixels make one logical pixel, for a picture drawn at its own size (2 for one
    /// made for a screen of twice the density).
    pub scale: f64,
}

impl From<Image> for DecorationImage {
    fn from(image: Image) -> Self {
        Self::new(image)
    }
}

impl DecorationImage {
    pub fn new(image: Image) -> Self {
        Self {
            image,
            fit: None,
            alignment: Alignment::CENTER,
            offset: Offset::ZERO,
            repeat: ImageRepeat::NoRepeat,
            opacity: 1.0,
            color_filter: None,
            center_slice: None,
            scale: 1.0,
        }
    }
    pub fn fit(mut self, fit: ImageFit) -> Self {
        self.fit = Some(fit);
        self
    }
    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }
    pub fn offset(mut self, offset: Offset) -> Self {
        self.offset = offset;
        self
    }
    pub fn repeat(mut self, repeat: ImageRepeat) -> Self {
        self.repeat = repeat;
        self
    }
    pub fn opacity(mut self, opacity: f64) -> Self {
        self.opacity = opacity;
        self
    }
    pub fn color_filter(mut self, color: Color, blend: BlendMode) -> Self {
        self.color_filter = Some((color, blend));
        self
    }
    pub fn scale(mut self, scale: f64) -> Self {
        self.scale = scale;
        self
    }
    pub fn center_slice(mut self, slice: kurbo::Rect) -> Self {
        self.center_slice = Some(slice);
        self
    }
}

/// Per-corner radii, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct BorderRadius {
    pub top_left: f64,
    pub top_right: f64,
    pub bottom_right: f64,
    pub bottom_left: f64,
}

impl BorderRadius {
    pub const ZERO: BorderRadius = BorderRadius::all(0.0);

    /// The same radius on all four corners.
    pub const fn all(r: f64) -> Self {
        BorderRadius { top_left: r, top_right: r, bottom_right: r, bottom_left: r }
    }

    /// The same radius on all four corners (Flutter's name for [`all`](Self::all)).
    pub const fn circular(r: f64) -> Self {
        Self::all(r)
    }
    /// Each corner by itself.
    pub const fn only(top_left: f64, top_right: f64, bottom_right: f64, bottom_left: f64) -> Self {
        BorderRadius { top_left, top_right, bottom_right, bottom_left }
    }
    /// The two top corners alike, and the two bottom ones.
    pub const fn vertical(top: f64, bottom: f64) -> Self {
        Self::only(top, top, bottom, bottom)
    }
    /// The two left corners alike, and the two right ones.
    pub const fn horizontal(left: f64, right: f64) -> Self {
        Self::only(left, right, right, left)
    }

    /// The largest single radius (used where a uniform radius is required).
    pub fn max(&self) -> f64 {
        self.top_left.max(self.top_right).max(self.bottom_right).max(self.bottom_left)
    }

    pub(crate) fn to_radii(self) -> kurbo::RoundedRectRadii {
        kurbo::RoundedRectRadii::new(self.top_left, self.top_right, self.bottom_right, self.bottom_left)
    }
}

/// One edge of a [`Border`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BorderSide {
    pub color: Color,
    pub width: f64,
    pub style: BorderStyle,
    /// Where the line lies on the box's edge: [`INSIDE`](Self::INSIDE) (−1, the default),
    /// [`CENTER`](Self::CENTER) (0), [`OUTSIDE`](Self::OUTSIDE) (1), or anything between.
    pub stroke_align: f64,
}

/// How a side is drawn: Flutter's `BorderStyle`, and the dashed, dotted and double lines Flutter doesn't have, as
/// browsers draw them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BorderStyle {
    /// Not drawn, and takes no room.
    None,
    #[default]
    Solid,
    /// Dashes twice as long as the side is wide (three times under 3 px), spread so that both ends hold one.
    Dashed,
    /// Round dots as wide as the side (squares up to 3 px).
    Dotted,
    /// Two lines, each a third of the width (one line under 3 px).
    Double,
}

impl BorderStyle {
    /// The dashes of a line `length` long and `width` wide, as Chrome draws them: `(dash, gap, round)`.
    /// `closed`: the line ends where it starts, so it has as many gaps as dashes. `None`: an unbroken line.
    pub fn pattern(self, width: f64, length: f64, closed: bool) -> Option<(f64, f64, bool)> {
        if width.is_nan() || width <= 0.0 || length.is_nan() || length <= 0.0 {
            return None;
        }
        let (dash, gap, round) = match self {
            BorderStyle::Dashed if width >= 3.0 => (2.0 * width, width, false),
            BorderStyle::Dashed => (3.0 * width, 2.0 * width, false),
            BorderStyle::Dotted => (width, width, width > 3.0),
            BorderStyle::None | BorderStyle::Solid | BorderStyle::Double => return None,
        };
        if length <= 2.0 * dash {
            return None;
        }
        if length <= 2.0 * dash + gap {
            // Exactly two dashes, everything in proportion.
            let k = length / (2.0 * dash + gap);
            return Some((dash * k, gap * k, round));
        }
        // As many dashes as leave a gap nearest to the wanted one.
        let room = if closed { length } else { length + gap };
        let fewer = (room / (dash + gap)).floor();
        let of = |n: f64| (length - n * dash) / if closed { n } else { n - 1.0 };
        let (wide, tight) = (of(fewer), of(fewer + 1.0));
        let gap = if tight <= 0.0 || (wide - gap).abs() < (tight - gap).abs() { wide } else { tight };
        Some((dash, gap, round))
    }
}

impl BorderSide {
    /// An invisible side.
    pub const NONE: BorderSide = BorderSide {
        color: Color::from_rgba8(0, 0, 0, 0),
        width: 0.0,
        style: BorderStyle::None,
        stroke_align: Self::INSIDE,
    };
    pub const INSIDE: f64 = -1.0;
    pub const CENTER: f64 = 0.0;
    pub const OUTSIDE: f64 = 1.0;
    pub const fn new(color: Color, width: f64) -> Self {
        BorderSide { color, width, style: BorderStyle::Solid, stroke_align: Self::INSIDE }
    }
    pub const fn style(mut self, style: BorderStyle) -> Self {
        self.style = style;
        self
    }
    pub const fn stroke_align(mut self, align: f64) -> Self {
        self.stroke_align = align;
        self
    }
    /// `a` to `b` at `t` (Flutter `BorderSide.lerp`): a side that isn't drawn is the other one, see-through.
    /// Two kinds of line have nothing in between: the new one shows from the middle on.
    pub fn lerp(a: Self, b: Self, t: f64) -> Self {
        let seen = |s: Self, other: Self| {
            if s.style == BorderStyle::None { other.color.with_alpha(0.0) } else { s.color }
        };
        let (from, to) = (seen(a, b).components, seen(b, a).components);
        let mix = |x: f64, y: f64| x + (y - x) * t;
        BorderSide {
            color: Color::new(std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t as f32)),
            width: mix(a.width, b.width),
            style: match (a.style, b.style) {
                (BorderStyle::None, BorderStyle::None) => BorderStyle::Solid,
                (BorderStyle::None, s) | (s, BorderStyle::None) => s,
                (from, to) => {
                    if t < 0.5 {
                        from
                    } else {
                        to
                    }
                }
            },
            stroke_align: mix(a.stroke_align, b.stroke_align),
        }
    }
    /// The width that is drawn: 0 for a side that isn't.
    pub fn drawn(&self) -> f64 {
        if self.style == BorderStyle::None { 0.0 } else { self.width.max(0.0) }
    }
    /// This side where a unit has `scale` device pixels: whole pixels wide, and one at least, as browsers draw it under a zoom.
    pub(crate) fn zoomed(self, scale: f64) -> Self {
        if self.drawn() <= 0.0 || !(scale.is_finite() && scale > 0.0) {
            return self;
        }
        // 1.9999 is 2.
        let pixels = (self.width * scale + 1e-6).floor().max(1.0);
        let style =
            if self.style == BorderStyle::Double && pixels < 3.0 { BorderStyle::Solid } else { self.style };
        BorderSide { width: pixels / scale, style, ..self }
    }
    /// How thick each of the two lines of a [`BorderStyle::Double`] side is; `None`: the side is one line.
    pub fn double_line(&self) -> Option<f64> {
        (self.style == BorderStyle::Double && self.width >= 3.0).then(|| (self.width / 3.0).round())
    }
    /// How much of the line lies inside the box.
    pub fn inset(&self) -> f64 {
        self.drawn() * (1.0 - self.stroke_align) / 2.0
    }
    /// How much of the line lies outside the box.
    pub fn outset(&self) -> f64 {
        self.drawn() * (1.0 + self.stroke_align) / 2.0
    }
}

/// A border around a box — four independently-styled [`BorderSide`]s. A uniform
/// border ([`Border::new`]) is stroked crisply along the (rounded) outline; a
/// non-uniform border strokes each edge as a straight inset line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub top: BorderSide,
    pub right: BorderSide,
    pub bottom: BorderSide,
    pub left: BorderSide,
}

impl Border {
    /// A uniform border on all four sides.
    pub fn new(color: Color, width: f64) -> Self {
        Border::all(BorderSide::new(color, width))
    }
    /// A uniform border from a single side spec.
    pub fn all(side: BorderSide) -> Self {
        Border { top: side, right: side, bottom: side, left: side }
    }
    /// Vertical (top/bottom) and horizontal (left/right) sides.
    pub fn symmetric(vertical: BorderSide, horizontal: BorderSide) -> Self {
        Border { top: vertical, bottom: vertical, left: horizontal, right: horizontal }
    }
    /// Specific sides only (the rest are [`BorderSide::NONE`]).
    pub fn only(top: BorderSide, right: BorderSide, bottom: BorderSide, left: BorderSide) -> Self {
        Border { top, right, bottom, left }
    }
    /// The space the border takes on each side, `(left, top, right, bottom)`: Flutter's
    /// `Border.dimensions`. A `Container` pads by this: what of a border lies outside the box takes none.
    pub fn dimensions(&self) -> (f64, f64, f64, f64) {
        (self.left.inset(), self.top.inset(), self.right.inset(), self.bottom.inset())
    }
    /// Whether all four sides are identical.
    pub fn is_uniform(&self) -> bool {
        self.top == self.right && self.right == self.bottom && self.bottom == self.left
    }
}

/// A soft drop shadow.
#[derive(Clone, Copy, Debug)]
pub struct BoxShadow {
    pub color: Color,
    pub offset: Offset,
    /// Blur radius (Flutter's `BoxShadow.blurRadius`); the Gaussian σ is [`BoxShadow::blur_sigma`].
    pub blur: f64,
    /// How far to grow (or shrink, if negative) the shadow rect before blurring.
    pub spread: f64,
    /// The Gaussian σ when it is set directly ([`BoxShadow::css`]); `None` derives it from `blur` the Flutter way.
    pub sigma: Option<f64>,
    /// Falls into the box instead of around it (CSS `inset`, a design tool's inner shadow; not in Flutter).
    pub inset: bool,
}

impl BoxShadow {
    /// This shadow, falling into the box.
    pub fn inset(mut self) -> Self {
        self.inset = true;
        self
    }

    pub fn new(color: Color, offset: Offset, blur: f64, spread: f64) -> Self {
        BoxShadow { color, offset, blur, spread, sigma: None, inset: false }
    }

    /// A CSS `box-shadow`: the Gaussian σ is exactly `blur / 2` (what browsers draw), including blur
    /// under 1 px, which Flutter's blur radius cannot express.
    pub fn css(color: Color, offset: Offset, blur: f64, spread: f64) -> Self {
        BoxShadow { color, offset, blur, spread, sigma: Some(blur.max(0.0) / 2.0), inset: false }
    }

    /// The shadows of a surface raised by `elevation` (Material's `kElevationToShadow`, 0 to 24): one sharper
    /// from above, two softer ones around it. Between two of Material's steps they are mixed.
    pub fn elevation(elevation: f64) -> Vec<BoxShadow> {
        // Per step: the offset down, blur and spread of the three layers.
        type Step = (f64, [(f64, f64, f64); 3]);
        const STEPS: [Step; 11] = [
            (0.0, [(0.0, 0.0, 0.0), (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)]),
            (1.0, [(2.0, 1.0, -1.0), (1.0, 1.0, 0.0), (1.0, 3.0, 0.0)]),
            (2.0, [(3.0, 1.0, -2.0), (2.0, 2.0, 0.0), (1.0, 5.0, 0.0)]),
            (3.0, [(3.0, 3.0, -2.0), (3.0, 4.0, 0.0), (1.0, 8.0, 0.0)]),
            (4.0, [(2.0, 4.0, -1.0), (4.0, 5.0, 0.0), (1.0, 10.0, 0.0)]),
            (6.0, [(3.0, 5.0, -1.0), (6.0, 10.0, 0.0), (1.0, 18.0, 0.0)]),
            (8.0, [(5.0, 5.0, -3.0), (8.0, 10.0, 1.0), (3.0, 14.0, 2.0)]),
            (9.0, [(5.0, 6.0, -3.0), (9.0, 12.0, 1.0), (3.0, 16.0, 2.0)]),
            (12.0, [(7.0, 8.0, -4.0), (12.0, 17.0, 2.0), (5.0, 22.0, 4.0)]),
            (16.0, [(8.0, 10.0, -5.0), (16.0, 24.0, 2.0), (6.0, 30.0, 5.0)]),
            (24.0, [(11.0, 15.0, -7.0), (24.0, 38.0, 3.0), (9.0, 46.0, 8.0)]),
        ];
        const ALPHA: [u8; 3] = [0x33, 0x24, 0x1F];
        if elevation.is_nan() || elevation <= 0.0 {
            return Vec::new();
        }
        let e = elevation.min(24.0);
        let i = STEPS.iter().position(|s| s.0 >= e).unwrap_or(STEPS.len() - 1).max(1);
        let ((ea, a), (eb, b)) = (STEPS[i - 1], STEPS[i]);
        let t = (e - ea) / (eb - ea);
        let mix = |x: f64, y: f64| x + (y - x) * t;
        (0..3)
            .map(|k| {
                let (x, y) = (a[k], b[k]);
                let color = Color::from_rgba8(0, 0, 0, ALPHA[k]);
                BoxShadow::new(color, Offset::new(0.0, mix(x.0, y.0)), mix(x.1, y.1), mix(x.2, y.2))
            })
            .collect()
    }

    /// The Gaussian standard deviation of this shadow: the CSS `blur / 2` when built with [`BoxShadow::css`], else
    /// Flutter/Skia's `convertRadiusToSigma`: `σ = radius · 0.57735 + 0.5` for a positive radius, else 0 (a hard edge).
    pub fn blur_sigma(&self) -> f64 {
        match self.sigma {
            Some(s) => s,
            None if self.blur > 0.0 => self.blur * 0.57735 + 0.5,
            None => 0.0,
        }
    }

    /// The corner radius of the shadow shape after the spread (CSS `box-shadow`): `r + s`, but for a positive
    /// spread larger than the radius the corner stays rounder, `r + s·(1 + (r/s − 1)³)`; a square corner stays square.
    pub fn spread_radius(&self, r: f64) -> f64 {
        let s = self.spread;
        if r <= 0.0 {
            0.0
        } else if s > 0.0 && r < s {
            r + s * (1.0 + (r / s - 1.0).powi(3))
        } else {
            (r + s).max(0.0)
        }
    }
}

/// The outline shape of a box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoxShape {
    /// A rectangle, honoring the corner radius.
    #[default]
    Rectangle,
    /// A circle inscribed in the box (radius is ignored).
    Circle,
}

/// A multi-stop color gradient fill. Endpoints are given as [`Alignment`]s
/// (`-1..1` within the box), like CSS/Flutter, so a gradient scales with any size.
#[derive(Clone, Debug, PartialEq)]
pub enum Gradient {
    /// A linear gradient from `begin` to `end` through evenly-spaced `colors`.
    Linear { begin: Alignment, end: Alignment, colors: Vec<Color>, paint: GradientPaint },
    /// A radial gradient from `center` out to `radius` (fraction of the box's
    /// shorter side) through evenly-spaced `colors`.
    Radial {
        center: Alignment,
        radius: f64,
        colors: Vec<Color>,
        /// Where the first colour starts, with its radius (a fraction like `radius`); `None` = the centre, 0.
        focal: Option<(Alignment, f64)>,
        paint: GradientPaint,
    },
    /// A conic ("sweep") gradient rotating clockwise around `center` from
    /// `start_angle` to `end_angle` (radians, 0 = positive X axis) through
    /// evenly-spaced `colors`. A full `0..2π` sweep has no seam.
    Sweep { center: Alignment, start_angle: f64, end_angle: f64, colors: Vec<Color>, paint: GradientPaint },
    /// CSS `linear-gradient(<angle>, stops…)`: the gradient line is resolved per rect (CSS "magic
    /// corners": the 0 % and 100 % colours land exactly on the opposite corners). `angle_deg` is
    /// CSS's: 0 = to top, 90 = to right. Stops are `(offset 0..1, color)`, already filled in.
    CssLinear { angle_deg: f64, stops: Vec<(f32, Color)> },
    /// CSS `radial-gradient(<rx>% <ry>% at <x>% <y>%, stops…)`: an ellipse. `center` and `radii` are fractions of the box's
    /// width and height, so the gradient follows the shape of the box.
    CssRadial { center: (f64, f64), radii: (f64, f64), stops: Vec<(f32, Color)> },
    /// CSS `conic-gradient(from <angle> at <x>% <y>%, stops…)`: once around `center` (fractions of the box), clockwise from
    /// `angle_deg` (0 = up).
    CssConic { angle_deg: f64, center: (f64, f64), stops: Vec<(f32, Color)> },
}

impl Gradient {
    /// A linear gradient. `linear-gradient(begin → end, colors…)`.
    pub fn linear(begin: Alignment, end: Alignment, colors: impl IntoIterator<Item = Color>) -> Self {
        Gradient::Linear { begin, end, colors: colors.into_iter().collect(), paint: GradientPaint::default() }
    }
    /// A CSS linear gradient. A stop without an offset is filled in as CSS does: the first is 0, the
    /// last is 1, others spread evenly between their neighbours; an offset never goes below the one before it.
    pub fn css_linear(angle_deg: f64, stops: impl IntoIterator<Item = (Option<f32>, Color)>) -> Self {
        Gradient::CssLinear { angle_deg, stops: css_stops(stops) }
    }
    /// A CSS radial gradient; `center` and `radii` are fractions of the box's width and height (0.5, 0.5: its middle, and
    /// out to its sides). Stops as in [`css_linear`](Self::css_linear).
    pub fn css_radial(
        center: (f64, f64),
        radii: (f64, f64),
        stops: impl IntoIterator<Item = (Option<f32>, Color)>,
    ) -> Self {
        Gradient::CssRadial { center, radii, stops: css_stops(stops) }
    }
    /// A CSS conic gradient around `center` (fractions of the box), clockwise from `angle_deg` (0 = up). Stops as in
    /// [`css_linear`](Self::css_linear).
    pub fn css_conic(
        angle_deg: f64,
        center: (f64, f64),
        stops: impl IntoIterator<Item = (Option<f32>, Color)>,
    ) -> Self {
        Gradient::CssConic { angle_deg, center, stops: css_stops(stops) }
    }
    /// A top-to-bottom linear gradient.
    pub fn vertical(colors: impl IntoIterator<Item = Color>) -> Self {
        Gradient::linear(Alignment::TOP_CENTER, Alignment::BOTTOM_CENTER, colors)
    }
    /// A left-to-right linear gradient.
    pub fn horizontal(colors: impl IntoIterator<Item = Color>) -> Self {
        Gradient::linear(Alignment::CENTER_LEFT, Alignment::CENTER_RIGHT, colors)
    }
    /// A radial gradient centered in the box (`radius` = fraction of the shorter side).
    pub fn radial(radius: f64, colors: impl IntoIterator<Item = Color>) -> Self {
        Gradient::Radial {
            center: Alignment::CENTER,
            radius,
            colors: colors.into_iter().collect(),
            focal: None,
            paint: GradientPaint::default(),
        }
    }
    /// A full-circle conic gradient centered in the box, starting at the positive
    /// X axis (12 o'clock is `start_angle` + `-π/2`; pass an offset to rotate).
    pub fn sweep(colors: impl IntoIterator<Item = Color>) -> Self {
        Gradient::Sweep {
            center: Alignment::CENTER,
            start_angle: 0.0,
            end_angle: std::f64::consts::TAU,
            colors: colors.into_iter().collect(),
            paint: GradientPaint::default(),
        }
    }
    /// A conic gradient with an explicit arc. `start_angle`/`end_angle` are radians
    /// clockwise from the positive X axis; a full-circle sweep must close the loop
    /// with matching first/last colors to avoid a hard seam.
    pub fn sweep_arc(start_angle: f64, end_angle: f64, colors: impl IntoIterator<Item = Color>) -> Self {
        Gradient::Sweep {
            center: Alignment::CENTER,
            start_angle,
            end_angle,
            colors: colors.into_iter().collect(),
            paint: GradientPaint::default(),
        }
    }

    fn paint_mut(&mut self) -> Option<&mut GradientPaint> {
        match self {
            Gradient::Linear { paint, .. }
            | Gradient::Radial { paint, .. }
            | Gradient::Sweep { paint, .. } => Some(paint),
            Gradient::CssLinear { .. } | Gradient::CssRadial { .. } | Gradient::CssConic { .. } => None,
        }
    }
    /// Where each colour sits, 0 to 1, one per colour in rising order (left out: spread evenly). A
    /// [`css_linear`](Self::css_linear) gradient has its own.
    pub fn stops(mut self, stops: impl Into<Vec<f32>>) -> Self {
        if let Some(p) = self.paint_mut() {
            p.stops = Some(stops.into());
        }
        self
    }
    /// What is drawn past the first and last colour.
    pub fn tile_mode(mut self, mode: TileMode) -> Self {
        if let Some(p) = self.paint_mut() {
            p.tile_mode = mode;
        }
        self
    }
    /// Turn the gradient clockwise around the box's centre, in radians (Flutter `GradientRotation`).
    pub fn rotation(mut self, radians: f64) -> Self {
        if let Some(p) = self.paint_mut() {
            p.rotation = radians;
        }
        self
    }
    /// Move a radial or sweep gradient's centre.
    pub fn center(mut self, at: Alignment) -> Self {
        if let Gradient::Radial { center, .. } | Gradient::Sweep { center, .. } = &mut self {
            *center = at;
        }
        if let Gradient::CssRadial { center, .. } | Gradient::CssConic { center, .. } = &mut self {
            *center = ((at.x + 1.0) / 2.0, (at.y + 1.0) / 2.0);
        }
        self
    }
    /// Start a radial gradient's first colour at `at`, on a circle of `radius` (a fraction, like the gradient's).
    pub fn focal(mut self, at: Alignment, radius: f64) -> Self {
        if let Gradient::Radial { focal, .. } = &mut self {
            *focal = Some((at, radius));
        }
        self
    }
}

/// Stops as CSS places them: see [`Gradient::css_linear`].
fn css_stops(stops: impl IntoIterator<Item = (Option<f32>, Color)>) -> Vec<(f32, Color)> {
    let raw: Vec<(Option<f32>, Color)> = stops.into_iter().collect();
    let n = raw.len();
    let mut off: Vec<Option<f32>> = raw.iter().map(|s| s.0).collect();
    if let Some(f) = off.first_mut() {
        f.get_or_insert(0.0);
    }
    if let Some(l) = off.last_mut() {
        l.get_or_insert(1.0);
    }
    let mut max = f32::MIN;
    for o in off.iter_mut().flatten() {
        *o = o.max(max);
        max = *o;
    }
    let mut i = 0;
    while i < n {
        if off[i].is_some() {
            i += 1;
            continue;
        }
        let (a, mut j) = (off[i - 1].unwrap_or(0.0), i);
        while off[j].is_none() {
            j += 1;
        }
        let b = off[j].unwrap_or(1.0);
        for (k, slot) in off.iter_mut().enumerate().take(j).skip(i) {
            *slot = Some(a + (b - a) * (k - i + 1) as f32 / (j - i + 1) as f32);
        }
        i = j;
    }
    raw.iter().zip(off).map(|(s, o)| (o.unwrap_or(0.0), s.1)).collect()
}

/// What a gradient draws past its first and last colour (Flutter `TileMode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TileMode {
    /// The first and the last colour go on.
    #[default]
    Clamp,
    /// The gradient starts again.
    Repeated,
    /// It goes back and forth.
    Mirror,
    /// Nothing.
    Decal,
}

/// The settings every gradient shares; see the setters of [`Gradient`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GradientPaint {
    pub stops: Option<Vec<f32>>,
    pub tile_mode: TileMode,
    /// Radians, clockwise around the box's centre.
    pub rotation: f64,
}

/// The complete visual description of a box's surface.
#[derive(Clone, Debug, Default)]
pub struct BoxDecoration {
    pub color: Option<Color>,
    pub gradient: Option<Gradient>,
    pub border: Option<Border>,
    /// Colours the border instead of its sides' colours (CSS `border-image`; not in Flutter). It runs over the whole box.
    pub border_gradient: Option<Gradient>,
    pub radius: BorderRadius,
    /// The curve of the corners inside their radius (CSS `corner-shape`).
    pub corner_shape: crate::CornerShape,
    pub shape: BoxShape,
    pub shadows: Vec<BoxShadow>,
    /// A background image, painted over the fill and clipped to the box.
    pub image: Option<DecorationImage>,
    pub image_fit: ImageFit,
    /// How the background blends with what's painted behind it.
    pub blend: Option<BlendMode>,
    /// More backgrounds over the fill and the picture, the last one on top (CSS has a list of them too; not in Flutter).
    pub backgrounds: Vec<Background>,
    /// A line around the box that takes no room and lies over everything of the box, as a focus ring does (CSS `outline`; not in
    /// Flutter). Its corners follow the box's.
    pub outline: Option<BorderSide>,
    /// The room between the box's edge and its [`outline`](Self::outline); negative inside the box.
    pub outline_offset: f64,
}

/// One of the [`backgrounds`](BoxDecoration::backgrounds) of a box.
#[derive(Clone, Debug)]
pub struct Background {
    pub paint: BackgroundPaint,
    /// How it blends with the backgrounds under it and with what is behind the box.
    pub blend: Option<BlendMode>,
}

/// What a [`Background`] is.
#[derive(Clone, Debug)]
pub enum BackgroundPaint {
    Color(Color),
    Gradient(Gradient),
    Image(DecorationImage),
}

impl Background {
    pub fn new(paint: BackgroundPaint) -> Self {
        Background { paint, blend: None }
    }
    pub fn color(color: Color) -> Self {
        Self::new(BackgroundPaint::Color(color))
    }
    pub fn gradient(gradient: Gradient) -> Self {
        Self::new(BackgroundPaint::Gradient(gradient))
    }
    pub fn image(image: impl Into<DecorationImage>) -> Self {
        Self::new(BackgroundPaint::Image(image.into()))
    }
    pub fn blend(mut self, blend: BlendMode) -> Self {
        self.blend = Some(blend);
        self
    }
}

impl BoxDecoration {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
    pub fn gradient(mut self, gradient: Gradient) -> Self {
        self.gradient = Some(gradient);
        self
    }
    pub fn border(mut self, border: Border) -> Self {
        self.border = Some(border);
        self
    }
    pub fn radius(mut self, radius: BorderRadius) -> Self {
        self.radius = radius;
        self
    }
    /// Smooth, cut, scooped or notched corners, as large as the [`radius`](Self::radius).
    pub fn corner_shape(mut self, shape: crate::CornerShape) -> Self {
        self.corner_shape = shape;
        self
    }
    pub fn shape(mut self, shape: BoxShape) -> Self {
        self.shape = shape;
        self
    }
    /// The border in a gradient; its width, line and corners are the [`border`](Self::border)'s.
    pub fn border_gradient(mut self, gradient: Gradient) -> Self {
        self.border_gradient = Some(gradient);
        self
    }
    pub fn shadow(mut self, shadow: BoxShadow) -> Self {
        self.shadows.push(shadow);
        self
    }
    /// The shadows of a raised surface, 0 to 24 (Material's elevation), over the ones there are.
    pub fn elevation(mut self, elevation: f64) -> Self {
        self.shadows.extend(BoxShadow::elevation(elevation));
        self
    }
    pub fn blend(mut self, blend: BlendMode) -> Self {
        self.blend = Some(blend);
        self
    }
    /// A picture over the fill: an [`Image`], or a [`DecorationImage`] with its place, repeat, opacity…
    pub fn image(mut self, image: impl Into<DecorationImage>) -> Self {
        self.image = Some(image.into());
        self
    }
    pub fn image_fit(mut self, fit: ImageFit) -> Self {
        self.image_fit = fit;
        self
    }
    /// One more background, over the ones there are.
    pub fn background(mut self, background: Background) -> Self {
        self.backgrounds.push(background);
        self
    }
    /// A line around the box, `offset` away from its edge.
    pub fn outline(mut self, line: BorderSide, offset: f64) -> Self {
        self.outline = Some(line);
        self.outline_offset = offset;
        self
    }
    /// How far the outline reaches past the box.
    pub fn outline_reach(&self) -> f64 {
        self.outline.filter(|o| o.drawn() > 0.0).map_or(0.0, |o| (self.outline_offset + o.width).max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Measured in Chrome 143 on a 203 x 61 box: `border: 2px dashed` is 6 on, 4 off along the top and 3.875… down the side.
    #[test]
    fn dashes_and_dots_are_spread_as_chrome_spreads_them() {
        let at = |s: BorderStyle, w: f64, l: f64| {
            s.pattern(w, l, false).map(|(d, g, r)| (d, (g * 1000.0).round() / 1000.0, r))
        };
        assert_eq!(at(BorderStyle::Solid, 2.0, 203.0), None);
        assert_eq!(at(BorderStyle::Dashed, 1.0, 203.0), Some((3.0, 2.0, false)));
        assert_eq!(at(BorderStyle::Dashed, 2.0, 203.0), Some((6.0, 3.85, false)));
        assert_eq!(at(BorderStyle::Dashed, 6.0, 61.0), Some((12.0, 4.333, false)));
        assert_eq!(at(BorderStyle::Dotted, 1.0, 203.0), Some((1.0, 1.0, false)));
        assert_eq!(at(BorderStyle::Dotted, 6.0, 61.0), Some((6.0, 5.0, true)), "six dots and five gaps");
        // Both ends hold a dash: n dashes and n - 1 gaps fill the line; a closed line has as many gaps as dashes.
        for (w, l) in [(1.0, 100.0), (2.0, 77.0), (3.0, 203.0), (4.0, 61.0), (5.0, 1000.0)] {
            for s in [BorderStyle::Dashed, BorderStyle::Dotted] {
                let (d, g, _) = s.pattern(w, l, false).unwrap();
                let n = (l + g) / (d + g);
                assert!((n - n.round()).abs() < 1e-9, "{s:?} {w} {l}: {n}");
                let (d, g, _) = s.pattern(w, l, true).unwrap();
                let n = l / (d + g);
                assert!((n - n.round()).abs() < 1e-9, "closed {s:?} {w} {l}: {n}");
            }
        }
        // Too short for two dashes: one line. Room for two only: they shrink with their gap.
        assert_eq!(at(BorderStyle::Dashed, 4.0, 15.0), None);
        assert_eq!(at(BorderStyle::Dashed, 4.0, 18.0), Some((7.2, 3.6, false)));
    }
}
