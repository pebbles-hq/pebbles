//! Pages and wheels: [`PageView`] (one page at a time, as big as the box), [`PageIndicator`] (its dots) and [`WheelPicker`] (a value
//! turned into the middle, as on a phone).

use std::rc::Rc;

use pebbles_foundation::{Alignment, Axis, Color, EdgeInsets, MainAxisAlignment, MainAxisSize};
use pebbles_render::{BorderRadius, BoxDecoration, ScrollbarPolicy, ScrollbarStyle};

use super::carousel::CarouselController;
use crate::theme::theme;
use crate::widgets::{
    Container, GestureDetector, ListView, Opacity, Padding, ScrollController, Transform, extent_probe,
    ignore_pointer, positioned, row, stack, text,
};
use pebbles_core::focus::create_focus;
use pebbles_core::keyboard::{KeyInput, Motion};
use pebbles_core::widget::{AnyWidget, IntoWidget};
use pebbles_core::{Signal, children, component_props, create_effect, create_signal};

fn no_scrollbar() -> ScrollbarStyle {
    ScrollbarStyle { policy: ScrollbarPolicy::Hidden, ..Default::default() }
}

/// Pages that fill the box, one at a time, swiped or scrolled and settling on a page (Flutter `PageView`). Only the page in sight and
/// a few beside it exist. [`carousel`](crate::carousel) is the same with a height, arrows and dots of its own.
#[derive(Clone)]
pub struct PageView {
    count: usize,
    builder: Rc<dyn Fn(usize) -> AnyWidget>,
    axis: Axis,
    controller: Option<CarouselController>,
    on_page_changed: Option<Rc<dyn Fn(usize)>>,
}

/// See [`PageView`]. `builder` makes a page when it comes near.
///
/// ```ignore
/// let pages = use_carousel_controller();
/// page_view(3, |i| text(format!("Page {i}"))).controller(pages)
/// ```
pub fn page_view<W: IntoWidget>(count: usize, builder: impl Fn(usize) -> W + 'static) -> PageView {
    PageView {
        count,
        builder: Rc::new(move |i| builder(i).into_widget()),
        axis: Axis::Horizontal,
        controller: None,
        on_page_changed: None,
    }
}

impl PageView {
    /// Pages one below the other.
    pub fn vertical(mut self) -> Self {
        self.axis = Axis::Vertical;
        self
    }
    /// Turn the pages from code (`next`, `prev`, `jump`): `use_carousel_controller()`.
    pub fn controller(mut self, controller: CarouselController) -> Self {
        self.controller = Some(controller);
        self
    }
    /// Told the page that is in sight now.
    pub fn on_page_changed(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_page_changed = Some(Rc::new(f));
        self
    }
}

impl IntoWidget for PageView {
    fn into_widget(self) -> AnyWidget {
        component_props(render_page_view, self).into_widget()
    }
}

fn render_page_view(p: &PageView) -> AnyWidget {
    let own_offset = create_signal(0.0_f64);
    let extent = create_signal(0.0_f64);
    let offset = p.controller.map_or(own_offset, |c| c.offset_signal());
    let id = match p.controller {
        Some(_) => offset.raw_id(),
        None => pebbles_core::owner_id().unwrap_or(offset.raw_id()),
    };
    if let Some(c) = p.controller {
        create_effect(move || c.set_width(extent.get()));
    }
    let page = extent.get().max(1.0);
    let count = p.count;
    let last = create_signal(0usize);
    let told = p.on_page_changed.clone();
    create_effect(move || {
        let now =
            ((offset.get() / extent.get().max(1.0)).round().max(0.0) as usize).min(count.saturating_sub(1));
        if last.peek() != now {
            last.set(now);
            if let Some(f) = &told {
                f(now);
            }
        }
    });
    let builder = p.builder.clone();
    // The first frame doesn't know its size yet: the page alone fills the box, so nothing is ever drawn one pixel wide.
    if extent.get() < 1.0 && count > 0 {
        let first = Container::new().width(f64::INFINITY).height(f64::INFINITY).child(builder(last.peek()));
        return extent_probe(p.axis, move |px| extent.set(px), first).into_widget();
    }
    let mut list = ListView::builder(count, page, move |i| builder(i))
        .snap(page)
        .cache_extent(0.0)
        .scrollbar(no_scrollbar())
        .controller(ScrollController::from_parts(id, offset));
    if p.axis == Axis::Horizontal {
        list = list.horizontal();
    }
    extent_probe(p.axis, move |px| extent.set(px), list).into_widget()
}

/// A dot per page, the one in sight filled (Flutter `TabPageSelector`).
#[derive(Clone)]
pub struct PageIndicator {
    count: usize,
    index: usize,
    color: Option<Color>,
    selected_color: Option<Color>,
    size: f64,
    on_select: Option<Rc<dyn Fn(usize)>>,
}

/// See [`PageIndicator`].
pub fn page_indicator(count: usize, index: usize) -> PageIndicator {
    PageIndicator { count, index, color: None, selected_color: None, size: 8.0, on_select: None }
}

impl PageIndicator {
    /// The dots of the other pages.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
    /// The dot of the page in sight (default: the theme's primary).
    pub fn selected_color(mut self, color: Color) -> Self {
        self.selected_color = Some(color);
        self
    }
    /// A dot's diameter (default 8).
    pub fn indicator_size(mut self, px: f64) -> Self {
        self.size = px;
        self
    }
    /// A press on a dot goes to its page.
    pub fn on_select(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl IntoWidget for PageIndicator {
    fn into_widget(self) -> AnyWidget {
        let c = theme().colors;
        let (on, off) = (
            self.selected_color.unwrap_or(c.primary),
            self.color.unwrap_or(c.muted_foreground.with_alpha(0.35)),
        );
        let dots: Vec<AnyWidget> = (0..self.count)
            .map(|i| {
                let color = if i == self.index { on } else { off };
                let dot = Container::new()
                    .width(self.size)
                    .height(self.size)
                    .decoration(BoxDecoration::new().color(color).radius(BorderRadius::all(999.0)));
                let dot = Padding::new(EdgeInsets::all(4.0), dot);
                match &self.on_select {
                    Some(f) => {
                        let f = f.clone();
                        GestureDetector::new(dot)
                            .cursor(crate::design::theme::action_cursor())
                            .on_tap(move || f(i))
                            .into_widget()
                    }
                    None => dot.into_widget(),
                }
            })
            .collect();
        row(dots)
            .main_axis_size(MainAxisSize::Min)
            .main_axis_alignment(MainAxisAlignment::Center)
            .into_widget()
    }
}

/// Values on a wheel, the one in the middle chosen (Flutter's `ListWheelScrollView` and `CupertinoPicker`): hours, months, sizes.
/// Scroll, drag, press a value, or use the arrow keys, Home and End.
#[derive(Clone)]
pub struct WheelPicker {
    items: Rc<Vec<String>>,
    selected: usize,
    width: f64,
    item_extent: f64,
    visible: usize,
    label: String,
    on_changed: Option<Rc<dyn Fn(usize)>>,
}

/// See [`WheelPicker`].
///
/// ```ignore
/// wheel_picker((0..24).map(|h| format!("{h:02}"))).selected(9).on_changed(move |h| hour.set(h))
/// ```
pub fn wheel_picker<I, S>(items: I) -> WheelPicker
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    WheelPicker {
        items: Rc::new(items.into_iter().map(Into::into).collect()),
        selected: 0,
        width: 120.0,
        item_extent: 36.0,
        visible: 5,
        label: String::new(),
        on_changed: None,
    }
}

impl WheelPicker {
    /// The value in the middle at first.
    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }
    pub fn width(mut self, px: f64) -> Self {
        self.width = px;
        self
    }
    /// The height of one value (default 36).
    pub fn item_extent(mut self, px: f64) -> Self {
        self.item_extent = px.max(1.0);
        self
    }
    /// How many values show, an odd number (default 5).
    pub fn visible_items(mut self, n: usize) -> Self {
        self.visible = n.max(1) | 1;
        self
    }
    /// The name a screen reader says.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
    /// Told the value that comes to rest in the middle.
    pub fn on_changed(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_changed = Some(Rc::new(f));
        self
    }
}

impl IntoWidget for WheelPicker {
    fn into_widget(self) -> AnyWidget {
        component_props(render_wheel, self).into_widget()
    }
}

struct WheelItem {
    label: String,
    index: usize,
    extent: f64,
    half: f64,
    offset: Signal<f64>,
}

/// One value: the further from the middle, the smaller and paler. It reads the offset itself, so a turn redraws the values in sight.
fn render_wheel_item(p: &WheelItem) -> AnyWidget {
    let c = theme().colors;
    let away = ((p.index as f64) - p.offset.get() / p.extent).abs();
    let share = (away / (p.half + 0.5)).min(1.0);
    let middle = away < 0.5;
    let label = text(p.label.clone())
        .size(16.0)
        .color(if middle { c.foreground } else { c.muted_foreground })
        .weight(if middle { 600.0 } else { 400.0 });
    let label = Container::new().height(p.extent).alignment(Alignment::CENTER).child(label);
    Opacity::new((1.0 - 0.65 * share) as f32, Transform::scale(1.0 - 0.22 * share, label)).into_widget()
}

fn render_wheel(p: &WheelPicker) -> AnyWidget {
    let c = theme().colors;
    let (extent, count) = (p.item_extent, p.items.len());
    let last = count.saturating_sub(1);
    let start = p.selected.min(last);
    let offset = create_signal(start as f64 * extent);
    let chosen = create_signal(start);
    let node = create_focus();
    let id = pebbles_core::owner_id().unwrap_or(offset.raw_id());
    let list = ScrollController::from_parts(id, offset);

    let told = p.on_changed.clone();
    create_effect(move || {
        let now = ((offset.get() / extent).round().max(0.0) as usize).min(last);
        if chosen.peek() != now {
            chosen.set(now);
            if let Some(f) = &told {
                f(now);
            }
        }
    });

    let go = {
        let list = list.clone();
        move |i: usize| list.animate_to(i.min(last) as f64 * extent)
    };
    let go = Rc::new(go);
    let by_key = go.clone();
    node.register(Rc::new(|| {}), None, false);
    node.register_keys(Rc::new(move |k| {
        let now = chosen.peek();
        let to = match k {
            KeyInput::Move { motion: Motion::Up, .. } => now.saturating_sub(1),
            KeyInput::Move { motion: Motion::Down, .. } => now + 1,
            KeyInput::Move { motion: Motion::LineStart | Motion::DocStart, .. } => 0,
            KeyInput::Move { motion: Motion::LineEnd | Motion::DocEnd, .. } => last,
            _ => return false,
        };
        by_key(to);
        true
    }));

    let height = extent * p.visible as f64;
    let half = (p.visible / 2) as f64;
    let items = p.items.clone();
    let values = ListView::builder(count, extent, move |i| {
        let go = go.clone();
        let item = WheelItem { label: items[i].clone(), index: i, extent, half, offset };
        GestureDetector::new(component_props(render_wheel_item, item))
            .cursor(crate::design::theme::action_cursor())
            .on_tap(move || {
                node.request_focus();
                go(i);
            })
    })
    .padding(EdgeInsets::symmetric(0.0, half * extent))
    .snap(extent)
    .scrollbar(no_scrollbar())
    .controller(list);

    let focused = node.is_focus_visible();
    let line = if focused { c.ring } else { c.border };
    let band = Container::new().height(extent).decoration(
        BoxDecoration::new()
            .color(c.muted.with_alpha(0.5))
            .border(pebbles_render::Border::new(line, if focused { 2.0 } else { 1.0 }))
            .radius(BorderRadius::all(theme().corner(crate::design::look::Part::Field))),
    );
    let wheel = Container::new().width(p.width).height(height).child(stack(children![
        positioned(ignore_pointer(band)).left(0.0).right(0.0).top(half * extent),
        positioned(values).left(0.0).right(0.0).top(0.0).bottom(0.0)
    ]));
    crate::widgets::semantics(pebbles_render::SemanticsRole::Slider, p.label.clone(), wheel)
        .value(p.items.get(chosen.get()).cloned().unwrap_or_default())
        .into_widget()
}
