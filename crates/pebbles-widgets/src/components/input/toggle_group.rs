//! [`ToggleGroup`] — a set of [`Toggle`](super::Toggle) cells with single- or
//! multi-select behavior. Controlled: the selected indices come in via `.value`/
//! `.values`, and changes are reported through `.on_changed(&[usize])`.
//!
//! ```ignore
//! toggle_group_labels(["Left", "Center", "Right"])
//!     .value(align)                         // single-select (default)
//!     .on_changed(move |sel| set_align(sel[0]))
//! ```

use pebbles_foundation::MainAxisSize;
use std::rc::Rc;

use pebbles_foundation::CrossAxisAlignment;
use pebbles_render::{Border, BorderRadius, BorderSide, BoxDecoration, IconKind};

use crate::components::{ToggleSize, ToggleVariant, icon, toggle};
use crate::theme::theme;
use crate::widgets::{Container, gap_w, row, text};
use pebbles_core::widget::{AnyWidget, IntoWidget};

type SelectionCb = Rc<dyn Fn(&[usize])>;

/// A joined set of toggle cells. Build with [`toggle_group`] / [`toggle_group_labels`].
pub struct ToggleGroup {
    cells: Vec<AnyWidget>,
    /// Accessible label per cell (parallel to `cells`) — a text-labelled group carries
    /// each label so its toggle button announces it; icon cells stay `None`.
    labels: Vec<Option<String>>,
    values: Vec<usize>,
    multiple: bool,
    allow_empty: bool,
    variant: ToggleVariant,
    size: ToggleSize,
    disabled: bool,
    on_changed: Option<SelectionCb>,
    /// The first `text_cells` cells are the text `labels`, built at render time in
    /// the size's font (`cells` holds only the cells added after them).
    text_cells: usize,
    style: Option<super::button_style::ButtonStyle>,
}

fn make(cells: Vec<AnyWidget>) -> ToggleGroup {
    let labels = vec![None; cells.len()];
    ToggleGroup {
        cells,
        labels,
        values: Vec::new(),
        multiple: false,
        allow_empty: false,
        variant: ToggleVariant::Outline,
        size: ToggleSize::default(),
        disabled: false,
        style: None,
        on_changed: None,
        text_cells: 0,
    }
}

/// Create an empty [`ToggleGroup`]; add cells with [`item`](ToggleGroup::item), e.g.
/// icons. For text labels use [`toggle_group_labels`].
pub fn toggle_group() -> ToggleGroup {
    make(Vec::new())
}

/// Create a [`ToggleGroup`] whose cells are text labels.
pub fn toggle_group_labels<I, S>(labels: I) -> ToggleGroup
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let labels: Vec<String> = labels.into_iter().map(|l| l.into()).collect();
    let mut g = make(Vec::new());
    g.text_cells = labels.len();
    // Carry each label so the cell's toggle button announces it to assistive tech.
    g.labels = labels.into_iter().map(Some).collect();
    g
}

impl ToggleGroup {
    /// How its cells look, a value per state (Flutter `SegmentedButton.style`): `Selected` is a chosen one. The `side` is
    /// the line around the group and between the cells, the `shape` the group's corners.
    pub fn style(mut self, style: super::button_style::ButtonStyle) -> Self {
        self.style = Some(style);
        self
    }
    /// Append a cell widget (e.g. an icon). The house `.item()` builder pattern.
    pub fn item(mut self, cell: impl IntoWidget) -> Self {
        self.cells.push(cell.into_widget());
        self.labels.push(None);
        self
    }
    /// Append a cell widget with an explicit accessible label (for icon cells, so the
    /// toggle button still announces something meaningful to assistive tech).
    pub fn labelled_item(mut self, cell: impl IntoWidget, label: impl Into<String>) -> Self {
        self.cells.push(cell.into_widget());
        self.labels.push(Some(label.into()));
        self
    }
    /// Allow multiple cells selected at once (default: single-select).
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }
    /// In single-select mode, allow clicking the selected cell to clear it (default
    /// `false` — a selection is always kept).
    pub fn allow_empty(mut self, allow_empty: bool) -> Self {
        self.allow_empty = allow_empty;
        self
    }
    /// The selected index (single-select convenience).
    pub fn value(mut self, index: usize) -> Self {
        self.values = vec![index];
        self
    }
    /// The selected indices (multi-select).
    pub fn values(mut self, values: impl Into<Vec<usize>>) -> Self {
        self.values = values.into();
        self
    }
    /// `Outline` (the default) draws a frame and a line between the cells; `Default` draws neither.
    pub fn variant(mut self, variant: ToggleVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn size(mut self, size: ToggleSize) -> Self {
        self.size = size;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Reports the new selection whenever a cell is toggled.
    pub fn on_changed(mut self, f: impl Fn(&[usize]) + 'static) -> Self {
        self.on_changed = Some(Rc::new(f));
        self
    }

    /// Compute the selection that results from toggling cell `i`.
    fn next_selection(&self, i: usize) -> Vec<usize> {
        let selected = self.values.contains(&i);
        if self.multiple {
            let mut next: Vec<usize> = self.values.iter().copied().filter(|&v| v != i).collect();
            if !selected {
                next.push(i);
                next.sort_unstable();
            }
            next
        } else if selected {
            if self.allow_empty { Vec::new() } else { vec![i] }
        } else {
            vec![i]
        }
    }
}

impl IntoWidget for ToggleGroup {
    fn into_widget(mut self) -> AnyWidget {
        let th = theme();
        let mut cells = std::mem::take(&mut self.cells);
        if self.text_cells > 0 {
            let font = self.size.metrics().font;
            let m = self.size.metrics();
            let mut built: Vec<AnyWidget> = self.labels[..self.text_cells]
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    let label = text(l.clone().unwrap_or_default()).size(font);
                    if !(th.m3() && self.values.contains(&i)) {
                        return label.into_widget();
                    }
                    // Material marks the chosen one with a check too.
                    let check = icon(IconKind::Check).size(m.icon).color(th.colors.foreground);
                    row(vec![check.into_widget(), gap_w(8.0).into_widget(), label.into_widget()])
                        .main_axis_size(MainAxisSize::Min)
                        .into_widget()
                })
                .collect();
            built.append(&mut cells);
            cells = built;
        }
        let group = Rc::new(self);
        let n = cells.len();

        // Cells take the size's full height; the frame's border paints over the
        // strip's edge (it adds no inset), so the group is level with buttons.
        let cell_size = group.size;
        let cell_widget = |i: usize, cell: AnyWidget| -> AnyWidget {
            let pressed = group.values.contains(&i);
            let g = group.clone();
            let mut t = toggle(pressed, cell)
                // The strip draws the lines; a cell with its own would double them.
                .variant(ToggleVariant::Default)
                .size(cell_size)
                .disabled(group.disabled)
                .radius(0.0);
            if let Some(Some(label)) = group.labels.get(i) {
                t = t.label(label.clone());
            }
            if pressed {
                t = t.color(th.colors.secondary);
            }
            if let Some(own) = &group.style {
                // The lines and the corners are the strip's.
                t = t.style(super::button_style::ButtonStyle { side: None, shape: None, ..own.clone() });
            }
            if let Some(cb) = group.on_changed.clone() {
                t = t.on_changed(move || {
                    let next = g.next_selection(i);
                    cb(&next);
                });
            }
            t.into_widget()
        };

        // Joined segmented strip (the ONE look, shadcn's): flatten every cell's
        // radius, divide with a hairline, and clip the whole strip to a rounded
        // frame. The selected cell takes the secondary fill.
        let lines = group.variant == ToggleVariant::Outline;
        let rest = crate::design::widget_state::WidgetStates::NONE;
        let own = group.style.clone().unwrap_or_default();
        let side = crate::design::widget_state::said(&own.side, rest);
        let line = match side {
            Some(side) => Border::all(side),
            None if lines => Border::new(th.colors.input, th.border_width),
            None => Border::all(BorderSide::NONE),
        };
        let corners = crate::design::widget_state::said(&own.shape, rest).map_or(
            BorderRadius::all(th.corner(crate::design::look::Part::Control)),
            super::button_style::OutlinedBorder::radius,
        );
        let mut kids: Vec<AnyWidget> = Vec::with_capacity(n * 2);
        for (i, cell) in cells.into_iter().enumerate() {
            kids.push(cell_widget(i, cell));
            if i + 1 < n && lines {
                let (color, width) = side.map_or((th.colors.input, 1.0), |s| (s.color, s.width));
                kids.push(Container::new().color(color).width(width).into_widget());
            }
        }
        Container::new()
            .decoration(BoxDecoration::new().color(th.colors.input_background).border(line).radius(corners))
            .clip()
            // Exactly the size's height, even inside a taller cross-axis slot (the
            // cells stretch to the strip, never past it).
            .height(group.size.metrics().height)
            .child(
                row(kids).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min),
            )
            .into_widget()
    }
}
