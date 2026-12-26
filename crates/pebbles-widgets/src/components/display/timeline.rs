//! [`Timeline`] — a vertical list of events in order. Each has a marker (a dot, or a disc holding an icon) in its tone,
//! a title with its time at the end, a muted description, and a line down to the next event. A list for screen readers
//! (one list item per event).
//!
//! ```ignore
//! timeline().item(timeline_item("Order placed").time("Mar 4").tone(TimelineTone::Success))
//!           .item(timeline_item("Shipped").time("Mar 6"))
//! ```

use pebbles_foundation::{Alignment, CrossAxisAlignment, EdgeInsets, MainAxisSize};
use pebbles_render::{BorderRadius, BoxDecoration, IconData, SemanticsRole};

use crate::components::icon;
use crate::theme::theme;
use crate::widgets::{Container, column, expanded, gap_h, gap_w, positioned, row, semantics, stack, text};
use pebbles_core::widget::{AnyWidget, IntoWidget};

/// The colour of an event's marker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TimelineTone {
    #[default]
    Neutral,
    Info,
    Success,
    Warning,
    Danger,
}

/// One event; build with [`timeline_item`].
#[derive(Clone)]
pub struct TimelineItem {
    title: String,
    time: String,
    description: String,
    icon: Option<IconData>,
    tone: TimelineTone,
}

pub fn timeline_item(title: impl Into<String>) -> TimelineItem {
    TimelineItem {
        title: title.into(),
        time: String::new(),
        description: String::new(),
        icon: None,
        tone: TimelineTone::Neutral,
    }
}

impl TimelineItem {
    /// When it happened, as text (`"2 hours ago"`, `"Mar 4"`); shown at the end of the title row.
    pub fn time(mut self, time: impl Into<String>) -> Self {
        self.time = time.into();
        self
    }
    /// A muted sentence under the title.
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = s.into();
        self
    }
    /// An icon in the marker (default: a dot).
    pub fn icon(mut self, icon: impl Into<IconData>) -> Self {
        self.icon = Some(icon.into());
        self
    }
    pub fn tone(mut self, tone: TimelineTone) -> Self {
        self.tone = tone;
        self
    }
}

/// Build with [`timeline`].
pub struct Timeline {
    items: Vec<TimelineItem>,
    label: String,
}

pub fn timeline() -> Timeline {
    Timeline { items: Vec::new(), label: "Timeline".into() }
}

impl Timeline {
    pub fn item(mut self, item: TimelineItem) -> Self {
        self.items.push(item);
        self
    }
    pub fn items(mut self, items: impl IntoIterator<Item = TimelineItem>) -> Self {
        self.items.extend(items);
        self
    }
    /// Names the list for screen readers (not shown).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
}

impl IntoWidget for Timeline {
    fn into_widget(self) -> AnyWidget {
        let n = self.items.len();
        let rows: Vec<AnyWidget> =
            self.items.into_iter().enumerate().map(|(i, it)| event(it, i + 1 == n)).collect();
        semantics(
            SemanticsRole::List,
            self.label,
            column(rows).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min),
        )
        .into_widget()
    }
}

fn event(it: TimelineItem, last: bool) -> AnyWidget {
    let c = theme().colors;
    let tone = match it.tone {
        TimelineTone::Neutral => c.muted_foreground,
        TimelineTone::Info => c.primary,
        TimelineTone::Success => c.success,
        TimelineTone::Warning => c.warning,
        TimelineTone::Danger => c.destructive,
    };
    // The marker is 24 square: a 10 px dot, or a disc holding the icon.
    let marker: AnyWidget = match it.icon {
        Some(ic) => Container::new()
            .width(24.0)
            .height(24.0)
            .alignment(Alignment::CENTER)
            .decoration(BoxDecoration::new().color(tone).radius(BorderRadius::all(12.0)))
            .child(icon(ic).size(14.0).color(c.background))
            .into_widget(),
        None => Container::new()
            .width(24.0)
            .height(24.0)
            .alignment(Alignment::CENTER)
            .child(
                Container::new()
                    .width(10.0)
                    .height(10.0)
                    .decoration(BoxDecoration::new().color(tone).radius(BorderRadius::all(5.0))),
            )
            .into_widget(),
    };
    let mut head: Vec<AnyWidget> =
        vec![expanded(text(it.title.clone()).size(14.0).semibold().color(c.foreground)).into_widget()];
    if !it.time.is_empty() {
        head.push(gap_w(12.0).into_widget());
        head.push(text(it.time).size(12.0).color(c.muted_foreground).into_widget());
    }
    let mut body: Vec<AnyWidget> =
        vec![row(head).cross_axis_alignment(CrossAxisAlignment::Center).into_widget()];
    if !it.description.is_empty() {
        body.push(gap_h(2.0).into_widget());
        body.push(text(it.description).size(14.0).color(c.muted_foreground).into_widget());
    }
    let content = row(vec![
        marker,
        gap_w(12.0).into_widget(),
        expanded(Container::new().padding(EdgeInsets::only(0.0, 2.0, 0.0, 0.0)).child(
            column(body).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min),
        ))
        .into_widget(),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Start);
    // 20 px of space under every event but the last, inside the item (the line runs through it).
    let content = Container::new()
        .padding(EdgeInsets::only(0.0, 0.0, 0.0, if last { 0.0 } else { 20.0 }))
        .child(content);
    // The line to the next event runs from under the marker to the bottom of the event (the stack is as tall as the row).
    let item: AnyWidget = if last {
        content.into_widget()
    } else {
        stack(vec![
            content.into_widget(),
            positioned(Container::new().width(2.0).color(c.border))
                .left(11.0)
                .top(24.0)
                .bottom(0.0)
                .into_widget(),
        ])
        .into_widget()
    };
    semantics(SemanticsRole::ListItem, it.title, item).into_widget()
}
