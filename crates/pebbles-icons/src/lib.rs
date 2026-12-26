//! The Pebbles icon **data model** and the bundled **Tabler** icon set.
//!
//! An icon is plain data — [`IconData`], a `Copy`, `'static`-friendly value
//! describing drawable geometry in an SVG-style viewbox. Nothing here renders;
//! `pebbles-render`'s `RenderIcon` consumes an [`IconData`] and paints it. This
//! is what makes the icon set **pluggable**: the default set is Tabler, but any
//! `IconData` — yours included — drops straight in.
//!
//! Tabler ships in **two styles**: **outline** (the default stroke look) at the
//! [`tabler`] module root, and **filled** (solid) under [`tabler::filled`] — so the
//! same glyph is available either way (`tabler::HEART` / `tabler::filled::HEART`).
//!
//! **Binary size:** referencing a glyph by its `const` (`tabler::CAMERA`) lets the
//! linker drop every icon you don't name. Calling [`tabler::by_name`] or iterating
//! [`tabler::ALL`] links the whole table (~6,184 glyphs) into the binary, since the
//! lookup can reach any of them — reach for `by_name` only when the name is dynamic.
//!
//! ```ignore
//! use pebbles::prelude::*;
//!
//! icon(IconKind::Check);        // a named built-in (resolves to a Tabler glyph)
//! icon(tabler::CAMERA);         // any of the ~5100 bundled outline icons
//! icon(tabler::filled::STAR);   // …or its solid variant
//! icon(tabler::by_name("circle-check").unwrap());   // …or look one up by name
//!
//! // Bring your own — a compile-time const, no framework buy-in:
//! const BRAND: IconData = IconData::filled(24.0, &[IconPrim::Path("M12 2 …")]);
//! icon(BRAND);
//! ```

pub mod tabler;

/// One drawable primitive in an icon's viewbox, mirroring the SVG element set
/// Tabler uses. Coordinates are in the icon's own `view` units (24 for Tabler).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IconPrim {
    /// An SVG path `d` string (parsed with `kurbo` at paint time).
    Path(&'static str),
    /// A straight segment `(x1, y1) → (x2, y2)`.
    Line(f64, f64, f64, f64),
    /// An open polyline through the given points.
    Polyline(&'static [(f64, f64)]),
    /// A closed polygon through the given points.
    Polygon(&'static [(f64, f64)]),
    /// A circle `(cx, cy)` radius `r`.
    Circle(f64, f64, f64),
    /// An ellipse `(cx, cy)` radii `(rx, ry)`.
    Ellipse(f64, f64, f64, f64),
    /// A rectangle `(x, y, w, h)` with corner radii `(rx, ry)`.
    Rect(f64, f64, f64, f64, f64, f64),
}

/// A renderable icon: geometry plus how to ink it. Cheap to copy and store; the
/// bundled Tabler glyphs are `const` values built entirely from `&'static` data.
///
/// `view` is the side of the (square) viewbox the primitives are authored in;
/// the renderer scales it to the requested pixel size. `fill = false` strokes
/// the geometry (the Tabler style); `fill = true` fills it (for solid glyphs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconData {
    /// Side length of the authoring viewbox (Tabler uses 24).
    pub view: f64,
    /// Fill the geometry instead of stroking it.
    pub fill: bool,
    /// Stroke width, in viewbox units (Tabler uses 2).
    pub stroke_width: f64,
    /// The primitives that make up the glyph.
    pub prims: &'static [IconPrim],
}

impl IconData {
    /// A stroked glyph in a `view`-unit box (stroke width 2 — the Tabler style).
    pub const fn stroked(view: f64, prims: &'static [IconPrim]) -> Self {
        IconData { view, fill: false, stroke_width: 2.0, prims }
    }

    /// A filled glyph in a `view`-unit box (for solid icons / logos).
    pub const fn filled(view: f64, prims: &'static [IconPrim]) -> Self {
        IconData { view, fill: true, stroke_width: 0.0, prims }
    }

    /// Override the stroke width (viewbox units).
    pub const fn with_stroke_width(mut self, w: f64) -> Self {
        self.stroke_width = w;
        self
    }

    /// Build an icon at runtime from SVG path `d` strings — e.g. a glyph loaded
    /// from disk. The strings are **leaked** to `'static`, so this is intended
    /// for a bounded, register-once set (not a per-frame call).
    pub fn leak_svg_paths(view: f64, fill: bool, paths: impl IntoIterator<Item = String>) -> Self {
        let prims: Vec<IconPrim> = paths.into_iter().map(|d| IconPrim::Path(String::leak(d))).collect();
        let prims: &'static [IconPrim] = Vec::leak(prims);
        IconData { view, fill, stroke_width: if fill { 0.0 } else { 2.0 }, prims }
    }
}

/// The built-in **named** icons. These are ergonomic handles used across the
/// widget catalog; each resolves to a bundled Tabler glyph. For the full set,
/// reach for [`tabler`] directly. Any `IconData` also works wherever an
/// `impl Into<IconData>` is accepted, so custom icons need no enum entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconKind {
    Check,
    Close,
    Plus,
    Minus,
    ChevronDown,
    ChevronUp,
    ChevronsUpDown,
    ChevronRight,
    ChevronLeft,
    Menu,
    Search,
    Star,
    Dot,
    Info,
    Warning,
    ArrowRight,
    Circle,
    Eye,
    EyeOff,
    Mail,
    Calendar,
    Lock,
    User,
    Phone,
    Folder,
    File,
}

impl IconKind {
    /// The glyph this named icon resolves to: the app's override (see [`set_icon_override`]) when it
    /// supplies one, otherwise the bundled Tabler glyph.
    pub fn data(self) -> IconData {
        match ICON_OVERRIDE.get().and_then(|f| f(self)) {
            Some(d) => d,
            None => self.default_data(),
        }
    }

    /// The bundled Tabler glyph this named icon resolves to (ignores the override).
    pub const fn default_data(self) -> IconData {
        match self {
            IconKind::Check => tabler::CHECK,
            IconKind::Close => tabler::X,
            IconKind::Plus => tabler::PLUS,
            IconKind::Minus => tabler::MINUS,
            IconKind::ChevronDown => tabler::CHEVRON_DOWN,
            IconKind::ChevronUp => tabler::CHEVRON_UP,
            IconKind::ChevronsUpDown => tabler::SELECTOR,
            IconKind::ChevronRight => tabler::CHEVRON_RIGHT,
            IconKind::ChevronLeft => tabler::CHEVRON_LEFT,
            IconKind::Menu => tabler::MENU_2,
            IconKind::Search => tabler::SEARCH,
            IconKind::Star => tabler::STAR,
            IconKind::Dot => tabler::POINT,
            IconKind::Info => tabler::INFO_CIRCLE,
            IconKind::Warning => tabler::ALERT_TRIANGLE,
            IconKind::ArrowRight => tabler::ARROW_RIGHT,
            IconKind::Circle => tabler::CIRCLE,
            IconKind::Eye => tabler::EYE,
            IconKind::EyeOff => tabler::EYE_OFF,
            IconKind::Mail => tabler::MAIL,
            IconKind::Calendar => tabler::CALENDAR,
            IconKind::Lock => tabler::LOCK,
            IconKind::User => tabler::USER,
            IconKind::Phone => tabler::PHONE,
            IconKind::Folder => tabler::FOLDER,
            IconKind::File => tabler::FILE,
        }
    }
}

static ICON_OVERRIDE: std::sync::OnceLock<fn(IconKind) -> Option<IconData>> = std::sync::OnceLock::new();

/// Replace the built-in icons Pebbles widgets draw (chevrons, checks, close...) with the app's own set.
/// Call once at start-up, before the first frame; returns `false` (and changes nothing) if already set.
/// Returning `None` for a kind keeps the bundled Tabler glyph.
pub fn set_icon_override(f: fn(IconKind) -> Option<IconData>) -> bool {
    ICON_OVERRIDE.set(f).is_ok()
}

impl From<IconKind> for IconData {
    fn from(k: IconKind) -> IconData {
        k.data()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINE: IconData = IconData::stroked(24.0, &[IconPrim::Line(4.0, 12.0, 20.0, 12.0)]);

    // One test: the override is process-wide and set once.
    #[test]
    fn override_replaces_a_chevron_and_only_that() {
        assert_eq!(IconKind::ChevronDown.data(), tabler::CHEVRON_DOWN);
        assert!(set_icon_override(|k| (k == IconKind::ChevronDown).then_some(MINE)));
        assert_eq!(IconKind::ChevronDown.data(), MINE);
        assert_eq!(IconData::from(IconKind::ChevronDown), MINE);
        assert_eq!(IconKind::Check.data(), tabler::CHECK, "None keeps Tabler");
        assert_eq!(IconKind::ChevronDown.default_data(), tabler::CHEVRON_DOWN);
        assert!(!set_icon_override(|_| None), "second set is refused");
    }
}
