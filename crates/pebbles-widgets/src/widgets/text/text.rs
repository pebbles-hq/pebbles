//! [`Text`] — a leaf widget that shapes and paints a string. Backs
//! [`pebbles_render::RenderParagraph`].

use pebbles_foundation::{Color, TextAlign};
use pebbles_render::{FontStyle, ParagraphStyle, RenderObject, RenderParagraph, TextDecoration, TextStyle};

use pebbles_core::IntoWidget;
use pebbles_core::widget::{AnyWidget, RenderWidget};

type LinkCb = std::rc::Rc<dyn Fn(&str)>;
/// A link-hover callback: `Some(url)` while the pointer is over a link span,
/// `None` when it leaves the last link.
type LinkHoverCb = std::rc::Rc<dyn Fn(Option<&str>)>;
type LinkBoxes = std::rc::Rc<std::cell::RefCell<Vec<(pebbles_foundation::Rect, usize)>>>;

/// A document-wide selection: `(anchor_index, anchor_byte, focus_index, focus_byte)`
/// where `index` is a leaf's position in its [`SelectionGroup`].
type CrossSel = (usize, usize, usize, usize);

/// A registered leaf: `(select_id, global rect, text)`.
type LeafInfo = (u64, pebbles_foundation::Rect, String);
/// A group's leaves, keyed by document index.
type GroupLeaves = std::collections::HashMap<usize, LeafInfo>;

thread_local! {
    /// Registered selectable leaves per group: `group_id → (leaf_index → info)` —
    /// refreshed each layout so a drag can map a global point to the leaf under it
    /// and copy across leaves.
    static SEL_GROUPS: std::cell::RefCell<std::collections::HashMap<u64, GroupLeaves>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// A shared handle that ties several [`RichText::selectable_in`] leaves into one
/// selection surface, so a drag (and copy) spans across them. Create one per
/// document region and give each selectable leaf a monotonic `index`.
#[derive(Clone, Copy)]
pub struct SelectionGroup {
    id: u64,
    sel: pebbles_core::Signal<Option<CrossSel>>,
}

/// Create a [`SelectionGroup`] with a stable `id` (e.g. the owning component's
/// `owner_id`). Call from a component so its selection signal is stable.
pub fn selection_group(id: u64) -> SelectionGroup {
    SelectionGroup { id, sel: pebbles_core::create_signal(None) }
}

/// A stable per-leaf hit-test id from a group + index.
fn leaf_select_id(group: u64, index: usize) -> u64 {
    group.wrapping_mul(1_000_003).wrapping_add(index as u64 + 1)
}

/// The leaf under a global point within a group: `(index, select_id, local_x, local_y)`.
fn group_leaf_at(group: u64, gx: f64, gy: f64) -> Option<(usize, u64, f64, f64)> {
    SEL_GROUPS.with(|g| {
        let g = g.borrow();
        let leaves = g.get(&group)?;
        leaves.iter().find_map(|(&idx, &(sid, rect, _))| {
            rect.contains(pebbles_foundation::Offset::new(gx, gy).to_point()).then_some((
                idx,
                sid,
                gx - rect.x0,
                gy - rect.y0,
            ))
        })
    })
}

/// Which text properties a [`Text`] set **explicitly** — the ones that win over an
/// inherited [`default_text_style`](crate::default_text_style). Unset properties fall
/// through to the ancestor's style (Flutter's `DefaultTextStyle` inheritance).
#[derive(Clone, Copy, Default)]
pub(crate) struct TextFields(u32);

impl TextFields {
    pub(crate) const FONT_SIZE: u32 = 1 << 0;
    pub(crate) const COLOR: u32 = 1 << 1;
    pub(crate) const LINE_HEIGHT: u32 = 1 << 2;
    pub(crate) const WEIGHT: u32 = 1 << 3;
    pub(crate) const ALIGN: u32 = 1 << 4;
    pub(crate) const LETTER_SPACING: u32 = 1 << 5;
    pub(crate) const ITALIC: u32 = 1 << 6;
    pub(crate) const UNDERLINE: u32 = 1 << 7;
    pub(crate) const STRIKETHROUGH: u32 = 1 << 8;
    pub(crate) const FONT_FAMILY: u32 = 1 << 9;
    pub(crate) const MAX_LINES: u32 = 1 << 10;
    pub(crate) const ELLIPSIS: u32 = 1 << 11;
    pub(crate) const SOFT_WRAP: u32 = 1 << 12;
    pub(crate) const TAB_WIDTH: u32 = 1 << 13;
    pub(crate) const WORD_SPACING: u32 = 1 << 14;
    pub(crate) const OVERLINE: u32 = 1 << 15;
    pub(crate) const DECORATION_STYLE: u32 = 1 << 16;
    pub(crate) const DECORATION_COLOR: u32 = 1 << 17;
    pub(crate) const DECORATION_THICKNESS: u32 = 1 << 18;
    pub(crate) const FONT_FEATURES: u32 = 1 << 19;
    pub(crate) const FONT_VARIATIONS: u32 = 1 << 20;
    pub(crate) const SHADOWS: u32 = 1 << 21;
    pub(crate) const BACKGROUND: u32 = 1 << 22;
    pub(crate) const STRUT: u32 = 1 << 23;
    pub(crate) const GRADIENT: u32 = 1 << 24;
    pub(crate) const STROKE: u32 = 1 << 25;
    /// What a [`TextStyle`] describes (the rest is the paragraph's: alignment, lines, wrapping).
    pub(crate) const TEXT_STYLE: u32 = Self::ALL
        & !(Self::ALIGN | Self::MAX_LINES | Self::ELLIPSIS | Self::SOFT_WRAP | Self::TAB_WIDTH | Self::STRUT);
    /// Every property (used by `.paragraph_style(..)`, which sets them all).
    pub(crate) const ALL: u32 = (1 << 26) - 1;

    pub(crate) fn mark(&mut self, bit: u32) {
        self.0 |= bit;
    }
    pub(crate) fn has(self, bit: u32) -> bool {
        self.0 & bit != 0
    }
}

/// Context value carrying the ambient text style for a subtree, provided by
/// [`default_text_style`](crate::default_text_style) and consumed by every
/// descendant [`Text`] that didn't set a given property.
#[derive(Clone)]
pub(crate) struct InheritedTextStyle(pub ParagraphStyle);

/// The ambient text style at this point of the tree: the nearest
/// [`default_text_style`](crate::default_text_style), or — with none above — the theme's
/// body style (default metrics in the theme's `foreground` colour). Flutter's root
/// `DefaultTextStyle` likewise comes from the theme, so unstyled text stays readable in dark
/// mode instead of falling back to black.
pub(crate) fn ambient_text_style() -> ParagraphStyle {
    pebbles_core::consume_context::<InheritedTextStyle>().map(|s| s.0).unwrap_or_else(|| ParagraphStyle {
        color: crate::design::theme::theme().colors.foreground,
        ..ParagraphStyle::default()
    })
}

/// Overlay the properties marked in `set` (from `style`) onto `base` — the shared
/// merge used by both `Text` resolution and `default_text_style` nesting.
pub(crate) fn overlay_fields(base: &mut ParagraphStyle, style: &ParagraphStyle, set: TextFields) {
    if set.has(TextFields::FONT_SIZE) {
        base.font_size = style.font_size;
    }
    if set.has(TextFields::COLOR) {
        base.color = style.color;
    }
    if set.has(TextFields::LINE_HEIGHT) {
        base.line_height = style.line_height;
    }
    if set.has(TextFields::WEIGHT) {
        base.weight = style.weight;
    }
    if set.has(TextFields::ALIGN) {
        base.align = style.align;
    }
    if set.has(TextFields::LETTER_SPACING) {
        base.letter_spacing = style.letter_spacing;
    }
    if set.has(TextFields::ITALIC) {
        base.italic = style.italic;
    }
    if set.has(TextFields::UNDERLINE) {
        base.underline = style.underline;
    }
    if set.has(TextFields::STRIKETHROUGH) {
        base.strikethrough = style.strikethrough;
    }
    if set.has(TextFields::FONT_FAMILY) {
        base.font_family = style.font_family.clone();
    }
    if set.has(TextFields::MAX_LINES) {
        base.max_lines = style.max_lines;
    }
    if set.has(TextFields::ELLIPSIS) {
        base.ellipsis = style.ellipsis;
    }
    if set.has(TextFields::SOFT_WRAP) {
        base.soft_wrap = style.soft_wrap;
    }
    if set.has(TextFields::TAB_WIDTH) {
        base.tab_width = style.tab_width;
    }
    if set.has(TextFields::WORD_SPACING) {
        base.word_spacing = style.word_spacing;
    }
    if set.has(TextFields::OVERLINE) {
        base.overline = style.overline;
    }
    if set.has(TextFields::DECORATION_STYLE) {
        base.decoration_style = style.decoration_style;
    }
    if set.has(TextFields::DECORATION_COLOR) {
        base.decoration_color = style.decoration_color;
    }
    if set.has(TextFields::DECORATION_THICKNESS) {
        base.decoration_thickness = style.decoration_thickness;
    }
    if set.has(TextFields::FONT_FEATURES) {
        base.font_features.clone_from(&style.font_features);
    }
    if set.has(TextFields::FONT_VARIATIONS) {
        base.font_variations.clone_from(&style.font_variations);
    }
    if set.has(TextFields::SHADOWS) {
        base.shadows.clone_from(&style.shadows);
    }
    if set.has(TextFields::BACKGROUND) {
        base.background = style.background;
    }
    if set.has(TextFields::GRADIENT) {
        base.gradient.clone_from(&style.gradient);
    } else if set.has(TextFields::COLOR) {
        // A text with a colour of its own is that colour.
        base.gradient = None;
    }
    if set.has(TextFields::STROKE) {
        base.stroke = style.stroke;
    }
    if set.has(TextFields::STRUT) {
        base.strut.clone_from(&style.strut);
    }
}

/// Write what `ts` sets into `style`, marked in `set`.
pub(crate) fn apply_text_style(style: &mut ParagraphStyle, set: &mut TextFields, ts: &TextStyle) {
    if !ts.inherit {
        let d = ParagraphStyle { color: style.color, ..ParagraphStyle::default() };
        overlay_fields(style, &d, TextFields(TextFields::TEXT_STYLE));
        style.gradient = None;
        set.mark(TextFields::TEXT_STYLE & !TextFields::COLOR);
    }
    let mut mark = |bit| set.mark(bit);
    if let Some(v) = ts.color {
        style.color = v;
        mark(TextFields::COLOR);
    }
    if let Some(v) = &ts.gradient {
        style.gradient = Some(v.clone());
        mark(TextFields::GRADIENT);
    }
    if let Some(v) = ts.stroke {
        style.stroke = Some(v);
        mark(TextFields::STROKE);
    }
    if let Some(v) = ts.background_color {
        style.background = Some(v);
        mark(TextFields::BACKGROUND);
    }
    if let Some(v) = ts.font_size {
        style.font_size = v;
        mark(TextFields::FONT_SIZE);
    }
    if let Some(v) = ts.font_weight {
        style.weight = v.0;
        mark(TextFields::WEIGHT);
    }
    if let Some(v) = ts.font_style {
        style.italic = v == FontStyle::Italic;
        mark(TextFields::ITALIC);
    }
    if let Some(v) = ts.letter_spacing {
        style.letter_spacing = v;
        mark(TextFields::LETTER_SPACING);
    }
    if let Some(v) = ts.word_spacing {
        style.word_spacing = v;
        mark(TextFields::WORD_SPACING);
    }
    if let Some(v) = ts.height {
        style.line_height = v;
        mark(TextFields::LINE_HEIGHT);
    }
    if let Some(v) = ts.decoration {
        (style.underline, style.overline, style.strikethrough) = (v.underline, v.overline, v.line_through);
        mark(TextFields::UNDERLINE | TextFields::OVERLINE | TextFields::STRIKETHROUGH);
    }
    if let Some(v) = ts.decoration_color {
        style.decoration_color = Some(v);
        mark(TextFields::DECORATION_COLOR);
    }
    if let Some(v) = ts.decoration_style {
        style.decoration_style = v;
        mark(TextFields::DECORATION_STYLE);
    }
    if let Some(v) = ts.decoration_thickness {
        style.decoration_thickness = v;
        mark(TextFields::DECORATION_THICKNESS);
    }
    if let Some(v) = ts.families() {
        style.font_family = Some(v);
        mark(TextFields::FONT_FAMILY);
    }
    if let Some(v) = &ts.shadows {
        style.shadows.clone_from(v);
        mark(TextFields::SHADOWS);
    }
    if let Some(v) = &ts.font_features {
        style.font_features.clone_from(v);
        mark(TextFields::FONT_FEATURES);
    }
    if let Some(v) = &ts.font_variations {
        style.font_variations.clone_from(v);
        mark(TextFields::FONT_VARIATIONS);
    }
}

/// A run of styled text.
#[derive(Clone)]
pub struct Text {
    pub data: String,
    pub style: ParagraphStyle,
    /// Which properties were set explicitly (the rest inherit).
    set: TextFields,
}

/// Create a [`Text`] widget. Chain `.size(..)` / `.color(..)` to style it.
pub fn text(data: impl Into<String>) -> Text {
    Text { data: data.into(), style: ParagraphStyle::default(), set: TextFields::default() }
}

/// E5 — a `Text` bound to a `Signal<String>`, isolated in its own leaf component: a
/// write re-renders ONLY this text node, not the owning component. That's the spike's
/// finding — per-component granularity, applied to a leaf, already gives fine-grained
/// text updates, so the heavier render-object-direct-write path stays unbuilt (its win
/// is unproven per the E5 charter). Style it via the closure, e.g.
/// `text_signal(count)` or wrap: `text(sig.get()).size(24.0)` inside `component(..)`.
pub fn text_signal(signal: pebbles_core::Signal<String>) -> impl IntoWidget {
    pebbles_core::component_props(render_text_signal, TextSignalProps { signal })
}

#[derive(Clone)]
struct TextSignalProps {
    signal: pebbles_core::Signal<String>,
}

fn render_text_signal(p: &TextSignalProps) -> Text {
    text(p.signal.get())
}

impl Text {
    /// Set the font size (logical px).
    pub fn size(mut self, size: f32) -> Self {
        self.style.font_size = size;
        self.set.mark(TextFields::FONT_SIZE);
        self
    }

    /// The letters and their lines in a gradient over the text's box, in place of its color (CSS `background-clip: text`).
    pub fn gradient(mut self, gradient: pebbles_render::Gradient) -> Self {
        self.style.gradient = Some(gradient);
        self.set.mark(TextFields::GRADIENT);
        self
    }

    /// A line round the letters (CSS `-webkit-text-stroke`).
    pub fn stroke(mut self, stroke: pebbles_render::TextStroke) -> Self {
        self.style.stroke = Some(stroke);
        self.set.mark(TextFields::STROKE);
        self
    }

    /// Set the text color.
    pub fn color(mut self, color: Color) -> Self {
        self.style.color = color;
        self.set.mark(TextFields::COLOR);
        self
    }

    /// Set the line height as a multiple of the font size.
    pub fn line_height(mut self, factor: f32) -> Self {
        self.style.line_height = factor;
        self.set.mark(TextFields::LINE_HEIGHT);
        self
    }

    /// Set an explicit font weight (400 normal … 700 bold).
    pub fn weight(mut self, weight: f32) -> Self {
        self.style.weight = weight;
        self.set.mark(TextFields::WEIGHT);
        self
    }

    /// Semibold (600).
    pub fn semibold(mut self) -> Self {
        self.style.weight = 600.0;
        self.set.mark(TextFields::WEIGHT);
        self
    }

    /// Bold (700).
    pub fn bold(mut self) -> Self {
        self.style.weight = 700.0;
        self.set.mark(TextFields::WEIGHT);
        self
    }

    /// Horizontal alignment within the text's width.
    pub fn align(mut self, align: TextAlign) -> Self {
        self.style.align = align;
        self.set.mark(TextFields::ALIGN);
        self
    }
    /// Extra spacing between letters (logical px).
    pub fn letter_spacing(mut self, px: f32) -> Self {
        self.style.letter_spacing = px;
        self.set.mark(TextFields::LETTER_SPACING);
        self
    }
    /// TAB advance in space widths (default 1: one column in monospace; 0 counts as 1).
    pub fn tab_width(mut self, w: u16) -> Self {
        self.style.tab_width = w;
        self.set.mark(TextFields::TAB_WIDTH);
        self
    }
    /// Render italic.
    pub fn italic(mut self) -> Self {
        self.style.italic = true;
        self.set.mark(TextFields::ITALIC);
        self
    }
    /// Draw an underline.
    pub fn underline(mut self) -> Self {
        self.style.underline = true;
        self.set.mark(TextFields::UNDERLINE);
        self
    }
    /// Draw a strike-through line.
    pub fn strikethrough(mut self) -> Self {
        self.style.strikethrough = true;
        self.set.mark(TextFields::STRIKETHROUGH);
        self
    }
    /// Select a font family by name (system fallback if unavailable).
    pub fn font_family(mut self, family: impl Into<String>) -> Self {
        self.style.font_family = Some(family.into());
        self.set.mark(TextFields::FONT_FAMILY);
        self
    }
    /// Clamp to at most `n` lines (excess dropped).
    pub fn max_lines(mut self, n: u32) -> Self {
        self.style.max_lines = Some(n);
        self.set.mark(TextFields::MAX_LINES);
        self
    }
    /// Append "…" to the last line when the text overflows. Without `max_lines` the text
    /// is ONE line (Flutter/Skia: an ellipsized paragraph with unlimited lines is clamped to 1).
    pub fn ellipsis(mut self) -> Self {
        self.style.ellipsis = true;
        self.set.mark(TextFields::ELLIPSIS);
        self
    }
    /// Disable line wrapping: the text shapes as a single unbounded line that clips
    /// to its box (combine with [`Self::ellipsis`] for a one-line "…" label).
    pub fn soft_wrap(mut self, wrap: bool) -> Self {
        self.style.soft_wrap = wrap;
        self.set.mark(TextFields::SOFT_WRAP);
        self
    }

    /// Everything Flutter's `TextStyle` says about how text looks, in one value; what it leaves out keeps
    /// coming from the setters used before and the style around this text.
    ///
    /// ```
    /// use pebbles_render::{FontWeight, TextStyle};
    /// use pebbles_widgets::text;
    /// let title = TextStyle::new().font_size(24.0).font_weight(FontWeight::W600);
    /// let _ = text("Orders").text_style(&title);
    /// ```
    pub fn text_style(mut self, style: &TextStyle) -> Self {
        apply_text_style(&mut self.style, &mut self.set, style);
        self
    }
    /// A part of a ready-made widget: the style its user gave it, over the theme's.
    pub(crate) fn styled_as(self, style: &Option<TextStyle>) -> Self {
        match style {
            Some(s) => self.text_style(s),
            None => self,
        }
    }

    /// Style this text from an explicit [`ParagraphStyle`] — sets every property
    /// (so nothing inherits).
    pub fn paragraph_style(mut self, style: ParagraphStyle) -> Self {
        self.style = style;
        self.set.mark(TextFields::ALL);
        self
    }

    /// Resolve the style against an inherited `default_text_style` (if any): start
    /// from the ancestor's style and overlay the properties this `Text` set.
    fn resolved(&self) -> ParagraphStyle {
        let mut base = ambient_text_style();
        overlay_fields(&mut base, &self.style, self.set);
        base
    }

    /// Apply a general [`Style`](crate::Style): its text properties (color, font
    /// size/weight, line height) style the text, and its box properties (padding,
    /// background, …) wrap it.
    pub fn style(mut self, s: crate::style::Style) -> AnyWidget {
        if let Some(c) = s.color {
            self.style.color = c;
            self.set.mark(TextFields::COLOR);
        }
        if let Some(fs) = s.font_size {
            self.style.font_size = fs;
            self.set.mark(TextFields::FONT_SIZE);
        }
        if let Some(w) = s.font_weight {
            self.style.weight = w;
            self.set.mark(TextFields::WEIGHT);
        }
        if let Some(lh) = s.line_height {
            self.style.line_height = lh;
            self.set.mark(TextFields::LINE_HEIGHT);
        }
        if let Some(a) = s.text_align {
            self.style.align = a;
            self.set.mark(TextFields::ALIGN);
        }
        if let Some(ls) = s.letter_spacing {
            self.style.letter_spacing = ls;
            self.set.mark(TextFields::LETTER_SPACING);
        }
        if let Some(i) = s.italic {
            self.style.italic = i;
            self.set.mark(TextFields::ITALIC);
        }
        if let Some(u) = s.underline {
            self.style.underline = u;
            self.set.mark(TextFields::UNDERLINE);
        }
        if let Some(st) = s.strikethrough {
            self.style.strikethrough = st;
            self.set.mark(TextFields::STRIKETHROUGH);
        }
        if let Some(f) = &s.font_family {
            self.style.font_family = Some(f.clone());
            self.set.mark(TextFields::FONT_FAMILY);
        }
        if let Some(m) = s.max_lines {
            self.style.max_lines = Some(m);
            self.set.mark(TextFields::MAX_LINES);
        }
        if let Some(e) = s.ellipsis {
            self.style.ellipsis = e;
            self.set.mark(TextFields::ELLIPSIS);
        }
        if let Some(sw) = s.soft_wrap {
            self.style.soft_wrap = sw;
            self.set.mark(TextFields::SOFT_WRAP);
        }
        crate::style::styled(self, s)
    }
}

pebbles_core::render_widget!(Text);

impl RenderWidget for Text {
    fn create_render_object(&self) -> Box<dyn RenderObject> {
        Box::new(RenderParagraph::new(self.data.clone(), self.resolved()))
    }

    fn update_render_object(&self, object: &mut dyn RenderObject) {
        if let Some(p) = object.downcast_mut::<RenderParagraph>() {
            p.text = self.data.clone();
            p.style = self.resolved();
        }
    }
}

// ---------------------------------------------------------------------------
// Rich text — one paragraph, many styled ranges (Flutter's TextSpan vocabulary)
// ---------------------------------------------------------------------------

/// One styled run of a rich paragraph. Build with [`span`], chain the style
/// setters, and hand a `Vec<TextSpan>` to [`text_rich`]. The whole paragraph
/// shapes as ONE layout with per-range styles — word-wrap, spacing, and BiDi are
/// the text engine's job, never a widget-per-word composition.
#[derive(Clone)]
pub struct TextSpan {
    pub text: String,
    pub weight: Option<f32>,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub color: Option<Color>,
    pub family: Option<String>,
    pub size: Option<f32>,
    /// Rounded background behind the run (inline code chips).
    pub chip: Option<Color>,
    /// Navigation target — taps resolve through [`RichText::on_link`].
    pub link: Option<String>,
    /// An inline widget in place of text (Flutter `WidgetSpan`, see [`widget_span`]).
    pub widget: Option<InlineChild>,
    /// Render-level style extensions (decoration styles, shadows, background, spacing,
    /// OpenType features and axes), applied over the fields above.
    pub extra: pebbles_render::TextSpanStyle,
}

/// An inline widget of a rich paragraph: a builder (widgets are not `Clone`), how it aligns on
/// its line, and an optional baseline offset (default: the child's own baseline, else its
/// height).
#[derive(Clone)]
pub struct InlineChild {
    build: std::rc::Rc<dyn Fn() -> AnyWidget>,
    alignment: pebbles_render::PlaceholderAlignment,
    baseline_offset: Option<f32>,
}

/// An inline widget inside [`text_rich`] (Flutter `WidgetSpan`): laid out with the text, wraps
/// like a word, aligned by [`TextSpan::align`] (default: on the baseline).
pub fn widget_span(child: impl Fn() -> AnyWidget + 'static) -> TextSpan {
    let mut s = span("\u{FFFC}");
    s.widget = Some(InlineChild {
        build: std::rc::Rc::new(child),
        alignment: pebbles_render::PlaceholderAlignment::Baseline,
        baseline_offset: None,
    });
    s
}

/// A plain [`TextSpan`] over `text` — chain setters to style it.
pub fn span(text: impl Into<String>) -> TextSpan {
    TextSpan {
        text: text.into(),
        weight: None,
        italic: false,
        underline: false,
        strikethrough: false,
        color: None,
        family: None,
        size: None,
        chip: None,
        link: None,
        widget: None,
        extra: pebbles_render::TextSpanStyle::new(0..0),
    }
}

impl TextSpan {
    /// How a [`widget_span`] sits on its line (no effect on text spans).
    pub fn align(mut self, alignment: pebbles_render::PlaceholderAlignment) -> Self {
        if let Some(w) = &mut self.widget {
            w.alignment = alignment;
        }
        self
    }
    /// A [`widget_span`]'s baseline, measured from its top (default: the child's baseline).
    pub fn baseline_offset(mut self, px: f32) -> Self {
        if let Some(w) = &mut self.widget {
            w.baseline_offset = Some(px);
        }
        self
    }
    /// The run's style as one [`TextStyle`], over its paragraph's. A decoration or font style set here is
    /// exactly that: `TextDecoration::NONE` draws no line in an underlined paragraph.
    pub fn text_style(mut self, style: &TextStyle) -> Self {
        let e = &mut self.extra;
        if !style.inherit {
            let d = ParagraphStyle::default();
            (self.weight, self.size, self.family) =
                (Some(d.weight), Some(d.font_size), Some(pebbles_render::DEFAULT_FAMILY.into()));
            (e.decoration, e.font_style) = (Some(TextDecoration::NONE), Some(FontStyle::Normal));
            (e.letter_spacing, e.word_spacing, e.line_height) = (Some(0.0), Some(0.0), Some(d.line_height));
        }
        self.color = style.color.or(self.color);
        self.weight = style.font_weight.map(|w| w.0).or(self.weight);
        self.size = style.font_size.or(self.size);
        self.family = style.families().or(self.family);
        e.background = style.background_color.or(e.background);
        if style.gradient.is_some() || style.color.is_some() {
            e.gradient.clone_from(&style.gradient);
        }
        e.stroke = style.stroke.or(e.stroke);
        e.font_style = style.font_style.or(e.font_style);
        e.letter_spacing = style.letter_spacing.or(e.letter_spacing);
        e.word_spacing = style.word_spacing.or(e.word_spacing);
        e.line_height = style.height.or(e.line_height);
        e.decoration = style.decoration.or(e.decoration);
        e.decoration_color = style.decoration_color.or(e.decoration_color);
        e.decoration_style = style.decoration_style.or(e.decoration_style);
        e.decoration_thickness = style.decoration_thickness.or(e.decoration_thickness);
        if let Some(v) = &style.shadows {
            e.shadows.clone_from(v);
        }
        if let Some(v) = &style.font_features {
            e.font_features.clone_from(v);
        }
        if let Some(v) = &style.font_variations {
            e.font_variations.clone_from(v);
        }
        self
    }
    /// Extra spacing between the run's letters (px; may be negative).
    pub fn letter_spacing(mut self, px: f32) -> Self {
        self.extra.letter_spacing = Some(px);
        self
    }
    /// The run's line height as a multiple of its font size; a line is as high as its highest run.
    pub fn line_height(mut self, factor: f32) -> Self {
        self.extra.line_height = Some(factor);
        self
    }
    /// A line over the run.
    pub fn overline(mut self) -> Self {
        self.extra.overline = true;
        self
    }
    /// How the run's decoration lines are drawn (solid, double, dotted, dashed, wavy).
    pub fn decoration_style(mut self, style: pebbles_render::TextDecorationStyle) -> Self {
        self.extra.decoration_style = Some(style);
        self
    }
    /// The decoration lines' color (default: the run's text color).
    pub fn decoration_color(mut self, color: Color) -> Self {
        self.extra.decoration_color = Some(color);
        self
    }
    /// The decoration thickness as a multiple of the font's (default 1).
    pub fn decoration_thickness(mut self, factor: f32) -> Self {
        self.extra.decoration_thickness = Some(factor);
        self
    }
    /// Add a glyph shadow (painted under the glyphs, in the order added).
    pub fn shadow(mut self, shadow: pebbles_render::TextShadow) -> Self {
        self.extra.shadows.push(shadow);
        self
    }
    /// The run's letters in a gradient over the box around the run, in place of its colour.
    pub fn gradient(mut self, gradient: pebbles_render::Gradient) -> Self {
        self.extra.gradient = Some(gradient);
        self
    }
    /// A line round the run's letters.
    pub fn stroke(mut self, stroke: pebbles_render::TextStroke) -> Self {
        self.extra.stroke = Some(stroke);
        self
    }
    /// A fill behind the run spanning its line box.
    pub fn background(mut self, color: Color) -> Self {
        self.extra.background = Some(color);
        self
    }
    /// Extra advance per word separator (px; may be negative).
    pub fn word_spacing(mut self, px: f32) -> Self {
        self.extra.word_spacing = Some(px);
        self
    }
    /// An OpenType feature (`*b"tnum"`, `*b"liga"`, …) set to `value`.
    pub fn font_feature(mut self, tag: [u8; 4], value: u32) -> Self {
        self.extra.font_features.push(pebbles_render::FontFeature { tag, value });
        self
    }
    /// A variable-font axis (`*b"opsz"`, `*b"wdth"`, …) set to `value`.
    pub fn font_variation(mut self, axis: [u8; 4], value: f32) -> Self {
        self.extra.font_variations.push(pebbles_render::FontVariation { axis, value });
        self
    }
    pub fn weight(mut self, w: f32) -> Self {
        self.weight = Some(w);
        self
    }
    /// Semibold (600).
    pub fn semibold(mut self) -> Self {
        self.weight = Some(600.0);
        self
    }
    /// Bold (700).
    pub fn bold(mut self) -> Self {
        self.weight = Some(700.0);
        self
    }
    pub fn italic(mut self) -> Self {
        self.italic = true;
        self
    }
    pub fn underline(mut self) -> Self {
        self.underline = true;
        self
    }
    pub fn strikethrough(mut self) -> Self {
        self.strikethrough = true;
        self
    }
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
    pub fn font_family(mut self, family: impl Into<String>) -> Self {
        self.family = Some(family.into());
        self
    }
    /// Absolute font-size override (px).
    pub fn size(mut self, px: f32) -> Self {
        self.size = Some(px);
        self
    }
    /// Rounded background chip behind the run (inline code).
    pub fn chip(mut self, bg: Color) -> Self {
        self.chip = Some(bg);
        self
    }
    /// Mark the run as a link to `url` (style it explicitly — links don't
    /// auto-underline).
    pub fn link(mut self, url: impl Into<String>) -> Self {
        self.link = Some(url.into());
        self
    }
}

/// A rich paragraph: many styled ranges, one shaped layout. Links resolve by
/// GEOMETRY — the render paragraph publishes each link range's laid-out boxes and
/// the tap handler hit-tests them — so a link that wraps across lines is exactly
/// as clickable as its glyphs, with no per-word widgets.
pub struct RichText {
    base: ParagraphStyle,
    /// Base properties set explicitly; the rest inherit the ambient text style.
    set: TextFields,
    spans: Vec<TextSpan>,
    on_link: Option<LinkCb>,
    on_link_hover: Option<LinkHoverCb>,
    selectable: bool,
    on_selection: Option<LinkCb>,
    group: Option<(SelectionGroup, usize)>,
    keyboard: bool,
}

/// Build a rich paragraph from spans. Base style via the setters.
pub fn text_rich(spans: Vec<TextSpan>) -> RichText {
    RichText {
        base: ParagraphStyle::default(),
        set: TextFields::default(),
        spans,
        on_link: None,
        on_link_hover: None,
        selectable: false,
        on_selection: None,
        group: None,
        keyboard: false,
    }
}

impl RichText {
    /// Base font size (spans may override per-range).
    pub fn size(mut self, px: f32) -> Self {
        self.base.font_size = px;
        self.set.mark(TextFields::FONT_SIZE);
        self
    }
    /// The letters in a gradient over the paragraph's box; a span with a color of its own keeps it.
    pub fn gradient(mut self, gradient: pebbles_render::Gradient) -> Self {
        self.base.gradient = Some(gradient);
        self.set.mark(TextFields::GRADIENT);
        self
    }
    /// A line round the letters; a span may have its own.
    pub fn stroke(mut self, stroke: pebbles_render::TextStroke) -> Self {
        self.base.stroke = Some(stroke);
        self.set.mark(TextFields::STROKE);
        self
    }
    /// Base text color.
    pub fn color(mut self, color: Color) -> Self {
        self.base.color = color;
        self.set.mark(TextFields::COLOR);
        self
    }
    pub fn line_height(mut self, factor: f32) -> Self {
        self.base.line_height = factor;
        self.set.mark(TextFields::LINE_HEIGHT);
        self
    }
    /// Extra spacing between glyphs in logical px (0 = none).
    pub fn letter_spacing(mut self, px: f32) -> Self {
        self.base.letter_spacing = px;
        self.set.mark(TextFields::LETTER_SPACING);
        self
    }
    /// TAB advance in space widths (default 1: one column in monospace; 0 counts as 1).
    pub fn tab_width(mut self, w: u16) -> Self {
        self.base.tab_width = w;
        self.set.mark(TextFields::TAB_WIDTH);
        self
    }
    pub fn align(mut self, align: TextAlign) -> Self {
        self.base.align = align;
        self.set.mark(TextFields::ALIGN);
        self
    }
    pub fn font_family(mut self, family: impl Into<String>) -> Self {
        self.base.font_family = Some(family.into());
        self.set.mark(TextFields::FONT_FAMILY);
        self
    }
    /// Base weight (spans may override).
    pub fn weight(mut self, w: f32) -> Self {
        self.base.weight = w;
        self.set.mark(TextFields::WEIGHT);
        self
    }
    /// The paragraph's style as one [`TextStyle`]; a span overrides what it sets itself.
    pub fn text_style(mut self, style: &TextStyle) -> Self {
        apply_text_style(&mut self.base, &mut self.set, style);
        self
    }
    /// Style the whole paragraph from an explicit [`ParagraphStyle`].
    pub fn paragraph_style(mut self, style: ParagraphStyle) -> Self {
        self.base = style;
        self.set.mark(TextFields::ALL);
        self
    }
    /// Clamp to at most `n` lines (Flutter `RichText.maxLines`).
    pub fn max_lines(mut self, n: u32) -> Self {
        self.base.max_lines = Some(n);
        self.set.mark(TextFields::MAX_LINES);
        self
    }
    /// Append "…" when the text overflows (Flutter `TextOverflow.ellipsis`); without
    /// `max_lines` the text is one line.
    pub fn ellipsis(mut self) -> Self {
        self.base.ellipsis = true;
        self.set.mark(TextFields::ELLIPSIS);
        self
    }
    /// Disable soft wrapping: lines break only at `\n` (code blocks).
    pub fn soft_wrap(mut self, wrap: bool) -> Self {
        self.base.soft_wrap = wrap;
        self.set.mark(TextFields::SOFT_WRAP);
        self
    }
    /// Called with the URL when any link span is tapped.
    pub fn on_link(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.on_link = Some(std::rc::Rc::new(f));
        self
    }
    /// Called as the pointer moves over the paragraph: `Some(url)` when it is over
    /// a link span, `None` when it leaves the last link. The hook for link
    /// hover-previews / status-bar URL display; resolves by the same laid-out link
    /// boxes as [`on_link`](Self::on_link), so multi-line links hover exactly.
    pub fn on_link_hover(mut self, f: impl Fn(Option<&str>) + 'static) -> Self {
        self.on_link_hover = Some(std::rc::Rc::new(f));
        self
    }
    /// Make the paragraph's text selectable: drag to select, and the selection is
    /// copied to the clipboard on release. Links still tap (a click) while a drag
    /// selects. See [`on_selection`](Self::on_selection) to observe the text.
    pub fn selectable(mut self) -> Self {
        self.selectable = true;
        self
    }
    /// Join this leaf into a [`SelectionGroup`] at document position `index`, so a
    /// drag — and the copy on release — spans **across** all leaves in the group
    /// (document-wide selection), not just this one.
    pub fn selectable_in(mut self, group: SelectionGroup, index: usize) -> Self {
        self.selectable = true;
        self.group = Some((group, index));
        self
    }
    /// Called with the selected text when a selection drag ends (implies
    /// [`selectable`](Self::selectable)).
    pub fn on_selection(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.selectable = true;
        self.on_selection = Some(std::rc::Rc::new(f));
        self
    }
    /// Make the paragraph a keyboard focus stop that traverses its links: Tab
    /// focuses it, Left/Right (or Up/Down) cycle between link spans painting a
    /// focus ring, and Enter activates the focused link through
    /// [`on_link`](Self::on_link). Arrowing past the last/first link releases
    /// focus so Tab moves on. A no-op unless the paragraph has link spans and an
    /// [`on_link`](Self::on_link) handler.
    pub fn keyboard_nav(mut self) -> Self {
        self.keyboard = true;
        self
    }
}

/// The leaf render widget behind [`RichText`] (post-resolution: byte ranges,
/// URL indices, and the shared link-box cell are already computed).
#[derive(Clone)]
struct RichTextLeaf {
    text: String,
    style: ParagraphStyle,
    /// Properties of `style` set explicitly; the rest resolve against the ambient
    /// text style at render-object time (like [`Text`]).
    set: TextFields,
    spans: Vec<pebbles_render::TextSpanStyle>,
    boxes: Option<LinkBoxes>,
    /// When set, the paragraph publishes its shaped layout under this id for
    /// point→byte selection hit-testing, and paints `selection`.
    select_id: Option<u64>,
    selection: Option<(usize, usize)>,
    /// When set, the paragraph paints a keyboard-focus ring behind the link span
    /// with this URL index (keyboard link traversal).
    focused_link: Option<usize>,
    /// Inline widgets (one per U+FFFC of `text`, in order).
    inline: Vec<InlineChild>,
}

pebbles_core::render_widget!(RichTextLeaf);

impl RichTextLeaf {
    fn resolved(&self) -> ParagraphStyle {
        let mut base = ambient_text_style();
        overlay_fields(&mut base, &self.style, self.set);
        base
    }
}

impl RenderWidget for RichTextLeaf {
    fn create_render_object(&self) -> Box<dyn RenderObject> {
        let mut p = RenderParagraph::with_spans(self.text.clone(), self.resolved(), self.spans.clone());
        p.link_boxes = self.boxes.clone();
        p.select_id = self.select_id;
        p.selection = self.selection;
        p.focused_link = self.focused_link;
        p.inline = self.inline.iter().map(|c| (c.alignment, c.baseline_offset)).collect();
        Box::new(p)
    }

    fn update_render_object(&self, object: &mut dyn RenderObject) {
        if let Some(p) = object.downcast_mut::<RenderParagraph>() {
            p.text = self.text.clone();
            p.style = self.resolved();
            p.spans = self.spans.clone();
            p.link_boxes = self.boxes.clone();
            p.select_id = self.select_id;
            p.selection = self.selection;
            p.focused_link = self.focused_link;
            p.inline = self.inline.iter().map(|c| (c.alignment, c.baseline_offset)).collect();
        }
    }

    fn take_children(&mut self) -> Vec<AnyWidget> {
        self.inline.iter().map(|c| (c.build)()).collect()
    }
}

/// The inline widgets of `spans`, in text order.
fn inline_children(spans: &[TextSpan]) -> Vec<InlineChild> {
    spans.iter().filter_map(|s| s.widget.clone()).collect()
}

/// Resolve spans → concatenated text + byte-ranged style overrides + link URLs.
fn resolve_spans(spans: &[TextSpan]) -> (String, Vec<pebbles_render::TextSpanStyle>, Vec<String>) {
    let mut text = String::new();
    let mut rspans: Vec<pebbles_render::TextSpanStyle> = Vec::with_capacity(spans.len());
    let mut urls: Vec<String> = Vec::new();
    for s in spans {
        let start = text.len();
        text.push_str(&s.text);
        let mut rs = s.extra.clone();
        rs.range = start..text.len();
        rs.weight = s.weight;
        rs.italic = s.italic;
        rs.underline = s.underline;
        rs.strikethrough = s.strikethrough;
        rs.color = s.color;
        rs.family = s.family.clone();
        rs.size = s.size;
        rs.chip = s.chip;
        if let Some(url) = &s.link {
            rs.link = Some(urls.len());
            urls.push(url.clone());
        }
        rspans.push(rs);
    }
    (text, rspans, urls)
}

/// Wire link tap + hover onto a [`GestureDetector`] over a link-bearing paragraph.
fn wire_links(
    mut gd: crate::widgets::GestureDetector,
    boxes: LinkBoxes,
    urls: std::rc::Rc<Vec<String>>,
    on_link: Option<LinkCb>,
    on_link_hover: Option<LinkHoverCb>,
) -> crate::widgets::GestureDetector {
    if let Some(f) = on_link {
        let (boxes, urls) = (boxes.clone(), urls.clone());
        gd = gd.on_tap(pebbles_core::action_event(move |e| {
            let hit =
                boxes.borrow().iter().find(|(r, _)| r.contains(e.position.to_point())).map(|&(_, ix)| ix);
            if let Some(ix) = hit
                && let Some(url) = urls.get(ix)
            {
                f(url);
            }
        }));
    }
    if let Some(h) = on_link_hover {
        let last = std::rc::Rc::new(std::cell::Cell::new(None::<usize>));
        let (boxes, urls, last_m, h_m) = (boxes.clone(), urls.clone(), last.clone(), h.clone());
        gd = gd.on_hover_move(pebbles_core::action_event(move |e| {
            let hit =
                boxes.borrow().iter().find(|(r, _)| r.contains(e.position.to_point())).map(|&(_, ix)| ix);
            if hit != last_m.get() {
                last_m.set(hit);
                h_m(hit.and_then(|ix| urls.get(ix)).map(String::as_str));
            }
        }));
        gd = gd.on_hover_exit(move || {
            if last.get().is_some() {
                last.set(None);
                h(None);
            }
        });
    }
    gd
}

/// Props for the selectable rich-text component (needs per-widget selection state).
#[derive(Clone)]
struct SelectableRichProps {
    base: ParagraphStyle,
    set: TextFields,
    spans: Vec<TextSpan>,
    on_link: Option<LinkCb>,
    on_link_hover: Option<LinkHoverCb>,
    on_selection: Option<LinkCb>,
    group: Option<(SelectionGroup, usize)>,
}

/// Normalize a cross-selection into `(lo, hi)` document positions.
fn cross_bounds(s: CrossSel) -> ((usize, usize), (usize, usize)) {
    let (ai, ab, fi, fb) = s;
    if (ai, ab) <= (fi, fb) { ((ai, ab), (fi, fb)) } else { ((fi, fb), (ai, ab)) }
}

/// A leaf that participates in a document-wide [`SelectionGroup`]: it registers
/// its shaped layout + global rect, paints its slice of the group selection, and
/// its drag maps global points to whichever leaf is under the pointer.
fn render_group_leaf(p: &SelectableRichProps, group: SelectionGroup, index: usize) -> AnyWidget {
    let sid = leaf_select_id(group.id, index);
    let gid = group.id;
    // The index this leaf element is registered under. A reused element (a virtualized
    // list re-binding its slots as rows shift) can change index: drop the old entry, or
    // its stale rect would still answer hit tests and copies for another row.
    let registered = pebbles_core::create_signal(std::rc::Rc::new(std::cell::Cell::new(index))).peek();
    let was = registered.replace(index);
    if was != index {
        pebbles_render::text_edit::clear(leaf_select_id(gid, was));
        SEL_GROUPS.with(|g| {
            if let Some(m) = g.borrow_mut().get_mut(&gid)
                && m.get(&was).is_some_and(|e| e.0 == leaf_select_id(gid, was))
            {
                m.remove(&was);
            }
        });
    }
    {
        let registered = registered.clone();
        pebbles_core::create_cleanup(move || {
            let index = registered.get();
            pebbles_render::text_edit::clear(leaf_select_id(gid, index));
            SEL_GROUPS.with(|g| {
                if let Some(m) = g.borrow_mut().get_mut(&gid) {
                    m.remove(&index);
                }
            });
        });
    }
    let (text, rspans, urls) = resolve_spans(&p.spans);
    let text = std::rc::Rc::new(text);
    let rect = pebbles_core::use_bounds();
    SEL_GROUPS.with(|g| {
        g.borrow_mut().entry(gid).or_default().insert(index, (sid, rect, (*text).clone()));
    });
    // This leaf's slice of the group selection.
    let local = group.sel.get().and_then(|s| {
        let (lo, hi) = cross_bounds(s);
        if index < lo.0 || index > hi.0 {
            return None;
        }
        let start = if index == lo.0 { lo.1 } else { 0 };
        let end = if index == hi.0 { hi.1 } else { text.len() };
        (start != end).then_some((start, end))
    });
    let has_links = (p.on_link.is_some() || p.on_link_hover.is_some()) && !urls.is_empty();
    let boxes = has_links.then(|| std::rc::Rc::new(std::cell::RefCell::new(Vec::new())));
    let leaf = RichTextLeaf {
        text: (*text).clone(),
        style: p.base.clone(),
        set: p.set,
        spans: rspans,
        boxes: boxes.clone(),
        select_id: Some(sid),
        selection: local,
        focused_link: None,
        inline: inline_children(&p.spans),
    };
    let mut gd = crate::widgets::GestureDetector::new(leaf);
    if let Some(boxes) = boxes {
        gd = wire_links(gd, boxes, std::rc::Rc::new(urls), p.on_link.clone(), p.on_link_hover.clone());
    }
    let selg = group.sel;
    // The press anchors (and collapses) the selection; the drag extends it once the
    // gesture layer's pan slop is crossed.
    gd = gd.on_pointer_down(pebbles_core::action_event(move |e| {
        if let Some(b) = pebbles_render::text_edit::hit(sid, e.position.x, e.position.y) {
            selg.set(Some((index, b, index, b)));
        }
    }));
    gd = gd.on_pan_update(pebbles_core::action_event(move |e| {
        // The drag is captured to this leaf, but the pointer may be over another —
        // map the GLOBAL point to whichever group leaf is under it. When global
        // rects aren't published (no shell bounds), fall back to this leaf locally.
        let target = group_leaf_at(gid, e.global.x, e.global.y)
            .and_then(|(tidx, tsid, lx, ly)| pebbles_render::text_edit::hit(tsid, lx, ly).map(|b| (tidx, b)))
            .or_else(|| pebbles_render::text_edit::hit(sid, e.position.x, e.position.y).map(|b| (index, b)));
        if let Some((tidx, b)) = target {
            selg.update(|s| {
                let (ai, ab) = s.map(|(ai, ab, _, _)| (ai, ab)).unwrap_or((tidx, b));
                *s = Some((ai, ab, tidx, b));
            });
        }
    }));
    let on_selection = p.on_selection.clone();
    gd = gd.on_pan_end(move || {
        let Some(s) = selg.peek() else { return };
        let (lo, hi) = cross_bounds(s);
        let mut out = String::new();
        SEL_GROUPS.with(|g| {
            if let Some(leaves) = g.borrow().get(&gid) {
                for i in lo.0..=hi.0 {
                    let Some((_, _, t)) = leaves.get(&i) else { continue };
                    let start = if i == lo.0 { lo.1.min(t.len()) } else { 0 };
                    let end = if i == hi.0 { hi.1.min(t.len()) } else { t.len() };
                    if start < end && t.is_char_boundary(start) && t.is_char_boundary(end) {
                        if !out.is_empty() {
                            out.push('\n');
                        }
                        out.push_str(&t[start..end]);
                    }
                }
            }
        });
        if !out.is_empty() {
            pebbles_core::clipboard::write(&out);
            if let Some(cb) = &on_selection {
                cb(&out);
            }
        }
    });
    gd.cursor(pebbles_render::Cursor::Text).into_widget()
}

/// Selectable rich text: drag selects (published layout → point→byte via
/// `text_edit`), the selection paints, and it copies to the clipboard on release.
fn render_selectable_rich(p: &SelectableRichProps) -> AnyWidget {
    if let Some((group, index)) = p.group {
        return render_group_leaf(p, group, index);
    }
    let sel = pebbles_core::create_signal(None::<(usize, usize)>);
    let id = pebbles_core::owner_id().unwrap_or(0) ^ 0x5E1E_C700_0000_0000;
    pebbles_core::create_cleanup(move || pebbles_render::text_edit::clear(id));

    let (text, rspans, urls) = resolve_spans(&p.spans);
    let text = std::rc::Rc::new(text);
    let has_links = (p.on_link.is_some() || p.on_link_hover.is_some()) && !urls.is_empty();
    let boxes = has_links.then(|| std::rc::Rc::new(std::cell::RefCell::new(Vec::new())));
    let leaf = RichTextLeaf {
        text: (*text).clone(),
        style: p.base.clone(),
        set: p.set,
        spans: rspans,
        boxes: boxes.clone(),
        select_id: Some(id),
        selection: sel.get(),
        focused_link: None,
        inline: inline_children(&p.spans),
    };
    let mut gd = crate::widgets::GestureDetector::new(leaf);
    if let Some(boxes) = boxes {
        gd = wire_links(gd, boxes, std::rc::Rc::new(urls), p.on_link.clone(), p.on_link_hover.clone());
    }

    // Drag → selection (anchor at press, focus follows), copy on release.
    gd = gd.on_pointer_down(pebbles_core::action_event(move |e| {
        let b = pebbles_render::text_edit::hit(id, e.position.x, e.position.y);
        sel.set(b.map(|b| (b, b)));
    }));
    gd = gd.on_pan_update(pebbles_core::action_event(move |e| {
        if let Some(b) = pebbles_render::text_edit::hit(id, e.position.x, e.position.y) {
            sel.update(|s| {
                let anchor = s.map(|(a, _)| a).unwrap_or(b);
                *s = Some((anchor, b));
            });
        }
    }));
    let on_selection = p.on_selection.clone();
    gd = gd.on_pan_end(move || {
        if let Some((a, f)) = sel.peek() {
            let (lo, hi) = (a.min(f), a.max(f));
            if lo < hi && text.is_char_boundary(lo) && text.is_char_boundary(hi) {
                let picked = &text[lo..hi];
                pebbles_core::clipboard::write(picked);
                if let Some(cb) = &on_selection {
                    cb(picked);
                }
            }
        }
    });
    gd.cursor(pebbles_render::Cursor::Text).into_widget()
}

/// Props for the keyboard-navigable rich-text component.
#[derive(Clone)]
struct KeyboardRichProps {
    base: ParagraphStyle,
    set: TextFields,
    spans: Vec<TextSpan>,
    on_link: Option<LinkCb>,
    on_link_hover: Option<LinkHoverCb>,
}

/// Keyboard link traversal: a focus stop that cycles its link spans with the
/// arrow keys (painting a focus ring) and activates the focused link on
/// Enter/Space. Arrowing past the first/last link returns `false` so Tab moves
/// focus on. Mouse taps still resolve links by geometry (via [`wire_links`]).
fn render_keyboard_rich(p: &KeyboardRichProps) -> AnyWidget {
    let node = pebbles_core::create_focus();
    let focused_idx = pebbles_core::create_signal(0usize);
    let (text, rspans, urls) = resolve_spans(&p.spans);
    let urls = std::rc::Rc::new(urls);
    let n = urls.len();

    // No links, or no tap handler to activate them → an inert, non-focusable
    // paragraph (registering a focus stop with nothing to do would be a dead Tab).
    if n == 0 || p.on_link.is_none() {
        let leaf = RichTextLeaf {
            text,
            style: p.base.clone(),
            set: p.set,
            spans: rspans,
            boxes: None,
            select_id: None,
            selection: None,
            focused_link: None,
            inline: inline_children(&p.spans),
        };
        return leaf.into_widget();
    }

    let is_focused = node.is_focused();

    // Activate the currently-focused link through `on_link`.
    let act_urls = urls.clone();
    let act_link = p.on_link.clone();
    let activate: std::rc::Rc<dyn Fn()> = std::rc::Rc::new(move || {
        if let Some(url) = act_urls.get(focused_idx.peek())
            && let Some(f) = &act_link
        {
            f(url);
        }
    });

    // Arrow keys cycle links; Enter activates. Returning false at an edge (or on
    // an unrelated key) releases the key so Tab/scroll can claim it.
    let keys_activate = activate.clone();
    node.register_keys(std::rc::Rc::new(move |k: pebbles_core::KeyInput| -> bool {
        use pebbles_core::{KeyInput, Motion};
        match k {
            KeyInput::Move { motion: Motion::Right | Motion::Down | Motion::WordRight, .. } => {
                let i = focused_idx.peek();
                if i + 1 < n {
                    focused_idx.set(i + 1);
                    true
                } else {
                    false
                }
            }
            KeyInput::Move { motion: Motion::Left | Motion::Up | Motion::WordLeft, .. } => {
                let i = focused_idx.peek();
                if i > 0 {
                    focused_idx.set(i - 1);
                    true
                } else {
                    false
                }
            }
            KeyInput::Enter => {
                keys_activate();
                true
            }
            _ => false,
        }
    }));

    // `register` makes this a Tab focus stop and handles Space activation (the
    // shell routes Space to `dispatch_activate`; Enter is claimed above).
    node.register(activate, None, false);

    let boxes = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let leaf = RichTextLeaf {
        text,
        style: p.base.clone(),
        set: p.set,
        spans: rspans,
        boxes: Some(boxes.clone()),
        select_id: None,
        selection: None,
        focused_link: is_focused.then(|| focused_idx.get().min(n - 1)),
        inline: inline_children(&p.spans),
    };
    let mut gd = crate::widgets::GestureDetector::new(leaf);
    gd = wire_links(gd, boxes, urls, p.on_link.clone(), p.on_link_hover.clone());
    // A pointer press focuses the paragraph so keyboard traversal picks up there.
    gd = gd.on_pointer_down(move || node.request_focus());
    gd.cursor(pebbles_render::Cursor::Pointer).into_widget()
}

impl IntoWidget for RichText {
    fn into_widget(self) -> AnyWidget {
        // Accessibility: expose a `Link` node for the paragraph's primary (first)
        // interactive link span, labeled with that span's text. NOTE: per-span Link
        // nodes aren't feasible with a small diff — a RichText is ONE shaped layout
        // whose links resolve by GEOMETRY (published link boxes hit-tested by the tap
        // handler), not a widget-per-span composition — so a single whole-paragraph
        // Link node annotates it. A node is emitted only when the paragraph is truly
        // interactive: it has a tap handler AND at least one link span.
        let link_label =
            self.on_link.as_ref().and(self.spans.iter().find(|s| s.link.is_some())).map(|s| s.text.clone());
        let inner: AnyWidget = if self.keyboard && !self.selectable {
            pebbles_core::component_props(
                render_keyboard_rich,
                KeyboardRichProps {
                    base: self.base,
                    set: self.set,
                    spans: self.spans,
                    on_link: self.on_link,
                    on_link_hover: self.on_link_hover,
                },
            )
            .into_widget()
        } else if self.selectable {
            pebbles_core::component_props(
                render_selectable_rich,
                SelectableRichProps {
                    base: self.base,
                    set: self.set,
                    spans: self.spans,
                    on_link: self.on_link,
                    on_link_hover: self.on_link_hover,
                    on_selection: self.on_selection,
                    group: self.group,
                },
            )
            .into_widget()
        } else {
            let (text, rspans, urls) = resolve_spans(&self.spans);
            // Link geometry is needed for tap AND/OR hover; publish boxes if either is wired.
            let interactive = (self.on_link.is_some() || self.on_link_hover.is_some()) && !urls.is_empty();
            let boxes = interactive.then(|| std::rc::Rc::new(std::cell::RefCell::new(Vec::new())));
            let leaf = RichTextLeaf {
                text,
                style: self.base,
                set: self.set,
                spans: rspans,
                boxes: boxes.clone(),
                select_id: None,
                selection: None,
                focused_link: None,
                inline: inline_children(&self.spans),
            };
            match boxes {
                None => leaf.into_widget(),
                Some(boxes) => {
                    let gd = crate::widgets::GestureDetector::new(leaf);
                    let gd = wire_links(gd, boxes, std::rc::Rc::new(urls), self.on_link, self.on_link_hover);
                    gd.cursor(pebbles_render::Cursor::Default).into_widget()
                }
            }
        };
        match link_label {
            Some(label) => {
                crate::widgets::semantics(crate::widgets::SemanticsRole::Link, label, inner).into_widget()
            }
            None => inner,
        }
    }
}
