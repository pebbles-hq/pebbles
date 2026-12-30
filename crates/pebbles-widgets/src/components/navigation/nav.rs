//! Navigation & chrome components: [`Breadcrumb`], [`Toolbar`], [`StatusBar`] and
//! [`Pagination`].

use std::rc::Rc;

use pebbles_core::IntoCallback;
use pebbles_foundation::{Color, CrossAxisAlignment, MainAxisAlignment, MainAxisSize};
use pebbles_render::{Border, IconData, IconKind, TextStyle, tabler};

use crate::style::{Style, styled};
use crate::theme::theme;
use crate::widgets::{Container, gap_w, row, spacer, text};
use pebbles_core::children;
use pebbles_core::context::Callback;
use pebbles_core::widget::{AnyWidget, IntoWidget};

use crate::components::icon;
use crate::components::{ButtonVariant, button, dropdown_menu, icon_button, menu_item, select};

/// A breadcrumb trail of path segments. When there are more than
/// [`max_visible`](Breadcrumb::max_visible) segments, the middle ones collapse
/// into a "…" dropdown (shadcn's ellipsis breadcrumb).
#[derive(Clone)]
pub struct Breadcrumb {
    segments: Vec<String>,
    max_visible: usize,
    separator: IconData,
    separator_color: Option<Color>,
    text_style: Option<TextStyle>,
    active_text_style: Option<TextStyle>,
    style: Option<Style>,
}

/// Create a [`Breadcrumb`] from path segments.
pub fn breadcrumb(segments: Vec<String>) -> Breadcrumb {
    Breadcrumb {
        segments,
        max_visible: usize::MAX,
        separator: IconKind::ChevronRight.into(),
        separator_color: None,
        text_style: None,
        active_text_style: None,
        style: None,
    }
}

impl Breadcrumb {
    /// Collapse middle segments into a "…" dropdown when the trail is longer
    /// than `n` (minimum 3 — first + "…" + `n - 2` trailing segments).
    pub fn max_visible(mut self, n: usize) -> Self {
        self.max_visible = n;
        self
    }
    /// The glyph between segments (default `ChevronRight`).
    pub fn separator(mut self, glyph: impl Into<IconData>) -> Self {
        self.separator = glyph.into();
        self
    }
    /// The colour of the glyph between segments.
    pub fn separator_color(mut self, value: Color) -> Self {
        self.separator_color = Some(value);
        self
    }
    /// How a segment looks; what it does not say stays the theme's.
    pub fn text_style(mut self, value: TextStyle) -> Self {
        self.text_style = Some(value);
        self
    }
    /// How the last segment, where the person is, looks; what it does not say stays the theme's.
    pub fn active_text_style(mut self, value: TextStyle) -> Self {
        self.active_text_style = Some(value);
        self
    }
    /// Merge a [`Style`](crate::Style) over the trail: box props wrap the row;
    /// text props (color, size) style the segment labels (the active segment
    /// takes the color, the rest stay muted).
    pub fn style(mut self, style: Style) -> Self {
        self.style = Some(style);
        self
    }
}

impl IntoWidget for Breadcrumb {
    fn into_widget(mut self) -> AnyWidget {
        let th = theme();
        let segments = std::mem::take(&mut self.segments);
        // Guard: empty trail renders an empty row (segments[0]/[1..] would panic).
        if segments.is_empty() {
            return row(Vec::<AnyWidget>::new()).main_axis_size(MainAxisSize::Min).into_widget();
        }
        let n = self.max_visible.max(3);
        let len = segments.len();
        let merged = crate::style::style().merge(self.style.clone().unwrap_or_default());
        let seg_color = merged.color.unwrap_or(th.colors.foreground);
        let seg_size = merged.font_size.unwrap_or(13.0);

        // Split into [first] + [hidden middle] + [trailing n-2] when overflowing.
        let hidden: Vec<String> = if len <= n { Vec::new() } else { segments[1..len - (n - 2)].to_vec() };
        let trailing: Vec<String> =
            if len <= n { segments[1..].to_vec() } else { segments[len - (n - 2)..].to_vec() };

        let mut items: Vec<AnyWidget> = Vec::new();
        let mut slots: Vec<String> = Vec::new();
        slots.push(segments[0].clone());
        if !hidden.is_empty() {
            slots.push(String::new()); // sentinel — rendered as the "…" dropdown
        }
        slots.extend(trailing);
        let last = slots.len().saturating_sub(1);
        for (i, seg) in slots.into_iter().enumerate() {
            if seg.is_empty() {
                let menu = dropdown_menu("…").trigger(text("…").size(13.0).color(th.colors.muted_foreground));
                let mut menu = menu;
                for h in &hidden {
                    menu = menu.item(menu_item(h.clone()).disabled(true));
                }
                items.push(menu.into_widget());
            } else {
                let own = if i == last { &self.active_text_style } else { &self.text_style };
                let color = if i == last { seg_color } else { th.colors.muted_foreground };
                items.push(text(seg).size(seg_size).color(color).styled_as(own).into_widget());
            }
            if i != last {
                items.push(gap_w(6.0).into_widget());
                items.push(
                    icon(self.separator)
                        .size(14.0)
                        .color(self.separator_color.unwrap_or(th.colors.muted_foreground))
                        .into_widget(),
                );
                items.push(gap_w(6.0).into_widget());
            }
        }
        styled(row(items).main_axis_size(MainAxisSize::Min), merged).into_widget()
    }
}

/// A horizontal chrome bar (top toolbar) with a bottom border.
#[derive(Clone)]
pub struct Toolbar {
    children: Vec<AnyWidget>,
    style: Option<Style>,
}

impl Toolbar {
    /// Merge a [`Style`](crate::Style) onto the bar: fill, line, room (user fields win).
    pub fn style(mut self, value: Style) -> Self {
        self.style = Some(value);
        self
    }
}

/// Create a [`Toolbar`] row.
pub fn toolbar(children: Vec<AnyWidget>) -> Toolbar {
    Toolbar { children, style: None }
}

impl IntoWidget for Toolbar {
    fn into_widget(mut self) -> AnyWidget {
        let th = theme();
        let base = crate::style::style()
            .background(th.colors.background)
            .border(Border::new(th.colors.border, th.border_width))
            .padding(th.pad(12.0, 8.0));
        styled(
            row(std::mem::take(&mut self.children)).main_axis_size(MainAxisSize::Min),
            base.merge(self.style.take().unwrap_or_default()),
        )
    }
}

/// A bottom status bar.
#[derive(Clone)]
pub struct StatusBar {
    text: String,
    text_style: Option<TextStyle>,
    style: Option<Style>,
}

impl StatusBar {
    /// How the text looks; what it does not say stays the theme's.
    pub fn text_style(mut self, value: TextStyle) -> Self {
        self.text_style = Some(value);
        self
    }
    /// Merge a [`Style`](crate::Style) onto the bar: fill, line, room (user fields win).
    pub fn style(mut self, value: Style) -> Self {
        self.style = Some(value);
        self
    }
}

/// Create a [`StatusBar`] with the given text.
pub fn status_bar(text: impl Into<String>) -> StatusBar {
    StatusBar { text: text.into(), text_style: None, style: None }
}

impl IntoWidget for StatusBar {
    fn into_widget(mut self) -> AnyWidget {
        let th = theme();
        let base = crate::style::style().background(th.colors.muted).padding(th.pad(12.0, 5.0));
        let words = text(std::mem::take(&mut self.text))
            .size(12.0)
            .color(th.colors.muted_foreground)
            .styled_as(&self.text_style);
        styled(
            row(children![words]).main_axis_alignment(MainAxisAlignment::Start),
            base.merge(self.style.take().unwrap_or_default()),
        )
    }
}

/// Prev/Next pagination with a page indicator.
/// The visual design of a [`Pagination`] control.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PaginationVariant {
    /// Numbered page pills with ellipses and chevron arrows — shadcn's classic.
    #[default]
    Numbers,
    /// Chevron arrows around a "Page X of Y" label.
    Simple,
    /// Chevron arrows around a compact "X / Y" label.
    Arrows,
    /// Just first / prev / next / last icon buttons, no label — the shadcn data-table
    /// nav (pair it with [`rows_per_page`](Pagination::rows_per_page) +
    /// [`total_items`](Pagination::total_items) for the full table footer).
    Compact,
}

/// Prev/next pagination with numbered pages. Build with [`pagination`].
#[derive(Clone, Default)]
pub struct Pagination {
    page: usize,
    total: usize,
    variant: PaginationVariant,
    max_buttons: usize,
    edges: bool,
    on_page: Option<Rc<dyn Fn(usize)>>,
    on_prev: Option<Callback>,
    on_next: Option<Callback>,
    // --- table-footer extras (all optional; a bar layout appears when any is set) ---
    page_size: Option<usize>,
    page_size_options: Vec<usize>,
    on_page_size: Option<Rc<dyn Fn(usize)>>,
    rows_per_page_label: String,
    total_items: Option<usize>,
    style: Option<Style>,
    size: crate::theme::ControlSize,
}

/// Create a [`Pagination`] control (1-based `page`). Shows first/last jump buttons
/// (double chevrons) by default — turn them off with [`Pagination::edges`]`(false)`.
pub fn pagination(page: usize, total: usize) -> Pagination {
    Pagination {
        page,
        total,
        max_buttons: 7,
        edges: true,
        rows_per_page_label: "Rows per page".to_string(),
        ..Default::default()
    }
}

impl Pagination {
    /// The design (default [`PaginationVariant::Numbers`]).
    pub fn variant(mut self, variant: PaginationVariant) -> Self {
        self.variant = variant;
        self
    }
    /// The `Numbers` design: how many pills before collapsing to ellipses
    /// (default 7; minimum 5).
    pub fn max_buttons(mut self, n: usize) -> Self {
        self.max_buttons = n.max(5);
        self
    }
    /// Show the first/last jump buttons — the double-chevron controls that go straight
    /// to page 1 or the last page (default `true`).
    pub fn edges(mut self, on: bool) -> Self {
        self.edges = on;
        self
    }
    /// Reports EVERY page change (number pills, prev and next) as the target
    /// 1-based page — the unified callback. When set, `on_prev`/`on_next` are
    /// not used.
    pub fn on_page(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_page = Some(Rc::new(f));
        self
    }
    /// Per-button navigation — an intentional **alternative** to the unified
    /// [`on_page`](Pagination::on_page). Supply `on_prev`/`on_next` and track the page number
    /// yourself, instead of one `on_page(page)`. `on_page` takes precedence when both are set;
    /// pick whichever style fits (this is a sanctioned two-style API, not a deprecation).
    pub fn on_prev(mut self, cb: impl IntoCallback) -> Self {
        self.on_prev = Some(cb.into_callback());
        self
    }
    /// Per-button navigation — see [`on_prev`](Pagination::on_prev). Fires on the Next button;
    /// used when [`on_page`](Pagination::on_page) is unset.
    pub fn on_next(mut self, cb: impl IntoCallback) -> Self {
        self.on_next = Some(cb.into_callback());
        self
    }
    /// Add a **rows-per-page** selector on the left of the control (shadcn's data-table
    /// footer): `current` is the active page size, `options` the choices (e.g.
    /// `[10, 20, 30, 50]`), and `on_change` fires with the newly chosen size. Turns the
    /// control into a full-width bar (size selector + results on the left, nav on the right).
    pub fn rows_per_page(
        mut self,
        current: usize,
        options: impl Into<Vec<usize>>,
        on_change: impl Fn(usize) + 'static,
    ) -> Self {
        self.page_size = Some(current);
        self.page_size_options = options.into();
        self.on_page_size = Some(Rc::new(on_change));
        self
    }
    /// The label before the rows-per-page selector (default `"Rows per page"`).
    pub fn rows_per_page_label(mut self, label: impl Into<String>) -> Self {
        self.rows_per_page_label = label.into();
        self
    }
    /// The total number of items, for a "start–end of N results" summary on the left.
    /// With [`rows_per_page`](Pagination::rows_per_page) it shows the exact range;
    /// without a page size it shows "N results".
    pub fn total_items(mut self, n: usize) -> Self {
        self.total_items = Some(n);
        self
    }
    /// Merge a [`Style`](crate::Style) over the control's surface (background,
    /// border, radius, padding, …).
    pub fn style(mut self, style: Style) -> Self {
        self.style = Some(style);
        self
    }
    /// The control size (shared [`ControlSize`](crate::theme::ControlSize) scale):
    /// every arrow, page number and ellipsis is exactly this size's height (arrows
    /// and single-digit pages square), so the row is level.
    pub fn size(mut self, size: crate::theme::ControlSize) -> Self {
        self.size = size;
        self
    }
}

/// One item in the `Numbers` window.
enum PageItem {
    Page(usize),
    Ellipsis,
}

/// The numbered window: `1 … p-1 p p+1 … total`, collapsed to ellipses.
fn page_window(page: usize, total: usize, max: usize) -> Vec<PageItem> {
    if total <= max {
        return (1..=total).map(PageItem::Page).collect();
    }
    // `max` slots = first + last + two ellipses + the current page + `siblings` on each side
    // (7 ⇒ one sibling each side, 9 ⇒ two, 5 ⇒ none).
    let siblings = max.saturating_sub(5) / 2;
    let start = page.saturating_sub(siblings).max(2);
    let end = (page + siblings).min(total - 1);
    let mut items = vec![PageItem::Page(1)];
    if start > 2 {
        items.push(PageItem::Ellipsis);
    }
    for p in start..=end {
        items.push(PageItem::Page(p));
    }
    if end < total - 1 {
        items.push(PageItem::Ellipsis);
    }
    items.push(PageItem::Page(total));
    items
}

/// Fire a per-button plain callback, if it is one.
fn invoke(cb: &Callback) {
    if let Callback::Plain(f) = cb {
        f();
    }
}

impl IntoWidget for Pagination {
    fn into_widget(mut self) -> AnyWidget {
        let th = theme();
        let size = self.size;
        let sm = size.metrics();
        let total = self.total.max(1);
        let page = self.page.clamp(1, total);
        let edges = self.edges;
        let on_page = self.on_page.take();
        let on_prev = self.on_prev.take();
        let on_next = self.on_next.take();

        // Two-style navigation: on_page wins; the per-button on_prev/on_next are used when
        // on_page is unset.
        let go: Rc<dyn Fn(usize)> = Rc::new(move |p| {
            if let Some(f) = &on_page {
                f(p);
            } else if p < page
                && let Some(cb) = &on_prev
            {
                invoke(cb);
            } else if p > page
                && let Some(cb) = &on_next
            {
                invoke(cb);
            }
        });

        // A bordered (Outline) arrow control — clearly a button, disabled at the bounds.
        let arrow = |ic: IconData, enabled: bool, target: usize, go: &Rc<dyn Fn(usize)>| -> AnyWidget {
            let mut b = icon_button(ic).variant(ButtonVariant::Outline).size(size);
            if enabled {
                let go = go.clone();
                b = b.on_pressed(move || go(target));
            } else {
                b = b.disabled(true);
            }
            b.into_widget()
        };
        let at_start = page <= 1;
        let at_end = page >= total;
        let first = arrow(tabler::CHEVRONS_LEFT, !at_start, 1, &go);
        let prev = arrow(IconKind::ChevronLeft.into(), !at_start, page.saturating_sub(1).max(1), &go);
        let next = arrow(IconKind::ChevronRight.into(), !at_end, (page + 1).min(total), &go);
        let last = arrow(tabler::CHEVRONS_RIGHT, !at_end, total, &go);

        let line: AnyWidget = match self.variant {
            PaginationVariant::Numbers => {
                let mut kids: Vec<AnyWidget> = Vec::new();
                if edges {
                    kids.push(first);
                    kids.push(gap_w(4.0).into_widget());
                }
                kids.push(prev);
                for item in page_window(page, total, self.max_buttons) {
                    kids.push(gap_w(4.0).into_widget());
                    match item {
                        PageItem::Page(p) => {
                            let active = p == page;
                            let mut b = button(format!("{p}")).size(size).variant(if active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Outline
                            });
                            let go = go.clone();
                            b = b.on_pressed(move || go(p));
                            // At least square, so 1-digit pages match the arrows.
                            kids.push(
                                Container::new()
                                    .constraints(pebbles_render::BoxConstraints {
                                        min_width: sm.height,
                                        max_width: f64::INFINITY,
                                        min_height: 0.0,
                                        max_height: f64::INFINITY,
                                    })
                                    .child(b)
                                    .into_widget(),
                            );
                        }
                        PageItem::Ellipsis => kids.push(
                            Container::new()
                                .width(sm.height)
                                .height(sm.height)
                                .alignment(pebbles_foundation::Alignment::CENTER)
                                .child(text("…").size(sm.font).color(th.colors.muted_foreground))
                                .into_widget(),
                        ),
                    }
                }
                kids.push(gap_w(4.0).into_widget());
                kids.push(next);
                if edges {
                    kids.push(gap_w(4.0).into_widget());
                    kids.push(last);
                }
                row(kids)
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .main_axis_size(MainAxisSize::Min)
                    .into_widget()
            }
            PaginationVariant::Simple | PaginationVariant::Arrows => {
                let label = if self.variant == PaginationVariant::Simple {
                    format!("Page {page} of {total}")
                } else {
                    format!("{page} / {total}")
                };
                let mut kids: Vec<AnyWidget> = Vec::new();
                if edges {
                    kids.push(first);
                    kids.push(gap_w(6.0).into_widget());
                }
                kids.push(prev);
                kids.push(gap_w(10.0).into_widget());
                kids.push(text(label).size(sm.font).color(th.colors.muted_foreground).into_widget());
                kids.push(gap_w(10.0).into_widget());
                kids.push(next);
                if edges {
                    kids.push(gap_w(6.0).into_widget());
                    kids.push(last);
                }
                row(kids)
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .main_axis_size(MainAxisSize::Min)
                    .into_widget()
            }
            PaginationVariant::Compact => {
                // Just the first/prev/next/last icon buttons — no label, no numbers.
                let mut kids: Vec<AnyWidget> = Vec::new();
                if edges {
                    kids.push(first);
                    kids.push(gap_w(6.0).into_widget());
                }
                kids.push(prev);
                kids.push(gap_w(6.0).into_widget());
                kids.push(next);
                if edges {
                    kids.push(gap_w(6.0).into_widget());
                    kids.push(last);
                }
                row(kids)
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .main_axis_size(MainAxisSize::Min)
                    .into_widget()
            }
        };

        // Optional table-footer bar: rows-per-page + results on the left, nav on the
        // right. Appears only when a page size and/or total-item count is configured;
        // otherwise the control is just the nav (backwards-compatible).
        let mut left: Vec<AnyWidget> = Vec::new();
        if let Some(size) = self.page_size
            && !self.page_size_options.is_empty()
        {
            let opts = self.page_size_options.clone();
            let labels: Vec<String> = opts.iter().map(usize::to_string).collect();
            let cur = opts.iter().position(|&o| o == size).unwrap_or(0);
            let on_size = self.on_page_size.clone();
            left.push(
                text(self.rows_per_page_label.clone())
                    .size(13.0)
                    .color(th.colors.muted_foreground)
                    .into_widget(),
            );
            left.push(gap_w(8.0).into_widget());
            left.push(
                select(labels)
                    .value(cur)
                    .size(self.size)
                    .width(74.0)
                    .on_changed(move |i, _| {
                        if let (Some(f), Some(&v)) = (&on_size, opts.get(i)) {
                            f(v);
                        }
                    })
                    .into_widget(),
            );
        }
        if let Some(items) = self.total_items {
            let txt = if items == 0 {
                "No results".to_string()
            } else if let Some(size) = self.page_size {
                let start = (page - 1) * size + 1;
                let end = (page * size).min(items);
                format!("{start}-{end} of {items} results")
            } else {
                format!("{items} results")
            };
            if !left.is_empty() {
                left.push(gap_w(16.0).into_widget());
            }
            left.push(text(txt).size(13.0).color(th.colors.muted_foreground).into_widget());
        }

        let content: AnyWidget = if left.is_empty() {
            line
        } else {
            row(children![
                row(left).cross_axis_alignment(CrossAxisAlignment::Center).main_axis_size(MainAxisSize::Min),
                spacer(),
                line,
            ])
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .into_widget()
        };
        styled(content, self.style.unwrap_or_default()).into_widget()
    }
}
