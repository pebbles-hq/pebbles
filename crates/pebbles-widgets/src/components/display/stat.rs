//! [`Stat`] — a key figure in a card: a muted label, the big value, an optional change
//! (arrow + text, green when it is good news, red when bad) with a helper note beside
//! it, and room for a small chart. The caller formats the numbers (`"$12,400"`,
//! `"+12.5%"`).
//!
//! ```ignore
//! stat("Revenue", "$12,400").delta("12.5%").trend(Trend::Up).helper("from last month")
//! ```

use pebbles_foundation::{CrossAxisAlignment, EdgeInsets, MainAxisSize};
use pebbles_render::{SemanticsRole, TextStyle, tabler};

use crate::components::{card, icon};
use crate::theme::theme;
use crate::widgets::{column, gap_h, gap_w, row, text};
use pebbles_core::widget::{AnyWidget, IntoWidget};

/// Which way a [`Stat`]'s figure moved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trend {
    Up,
    Down,
    #[default]
    Neutral,
}

/// Build with [`stat`].
pub struct Stat {
    label: String,
    value: String,
    delta: String,
    trend: Trend,
    good_when: Trend,
    helper: String,
    sparkline: Option<AnyWidget>,
    label_style: Option<TextStyle>,
    value_style: Option<TextStyle>,
    delta_style: Option<TextStyle>,
    helper_style: Option<TextStyle>,
    style: Option<crate::style::Style>,
}

pub fn stat(label: impl Into<String>, value: impl Into<String>) -> Stat {
    Stat {
        label: label.into(),
        value: value.into(),
        delta: String::new(),
        trend: Trend::Neutral,
        good_when: Trend::Up,
        helper: String::new(),
        sparkline: None,
        label_style: None,
        value_style: None,
        delta_style: None,
        helper_style: None,
        style: None,
    }
}

impl Stat {
    /// The change since the last period, as text; empty = no change badge.
    pub fn delta(mut self, delta: impl Into<String>) -> Self {
        self.delta = delta.into();
        self
    }
    pub fn trend(mut self, trend: Trend) -> Self {
        self.trend = trend;
        self
    }
    /// Which direction is good news (default Up): it colours the change green or red;
    /// down is good for costs and error counts.
    pub fn good_when(mut self, good: Trend) -> Self {
        self.good_when = good;
        self
    }
    /// A note beside the change ("from last month").
    pub fn helper(mut self, helper: impl Into<String>) -> Self {
        self.helper = helper.into();
        self
    }
    /// How the label looks; what it does not say stays the theme's.
    pub fn label_style(mut self, value: TextStyle) -> Self {
        self.label_style = Some(value);
        self
    }
    /// How the figure looks; what it does not say stays the theme's.
    pub fn value_style(mut self, value: TextStyle) -> Self {
        self.value_style = Some(value);
        self
    }
    /// How the change looks; what it does not say stays the theme's.
    pub fn delta_style(mut self, value: TextStyle) -> Self {
        self.delta_style = Some(value);
        self
    }
    /// How the note beside the change looks; what it does not say stays the theme's.
    pub fn helper_style(mut self, value: TextStyle) -> Self {
        self.helper_style = Some(value);
        self
    }
    /// Merge a [`Style`](crate::Style) onto the card (user fields win).
    pub fn style(mut self, value: crate::style::Style) -> Self {
        self.style = Some(value);
        self
    }
    /// A small chart under the figure; it stretches across the card.
    pub fn sparkline(mut self, w: impl IntoWidget) -> Self {
        self.sparkline = Some(w.into_widget());
        self
    }
}

impl IntoWidget for Stat {
    fn into_widget(self) -> AnyWidget {
        let c = theme().colors;
        let mut col: Vec<AnyWidget> = vec![
            text(self.label.clone())
                .size(13.0)
                .color(c.muted_foreground)
                .styled_as(&self.label_style)
                .into_widget(),
            gap_h(4.0).into_widget(),
            text(self.value.clone())
                .size(28.0)
                .weight(600.0)
                .color(c.foreground)
                .styled_as(&self.value_style)
                .into_widget(),
        ];
        let mut said = format!("{}: {}", self.label, self.value);
        if !self.delta.is_empty() || !self.helper.is_empty() {
            let tone = match self.trend {
                Trend::Neutral => c.muted_foreground,
                t if t == self.good_when => c.success,
                _ => c.destructive,
            };
            let mut meta: Vec<AnyWidget> = Vec::new();
            if !self.delta.is_empty() {
                match self.trend {
                    Trend::Up => meta.push(icon(tabler::ARROW_UP).size(14.0).color(tone).into_widget()),
                    Trend::Down => meta.push(icon(tabler::ARROW_DOWN).size(14.0).color(tone).into_widget()),
                    Trend::Neutral => {}
                }
                meta.push(
                    text(self.delta.clone())
                        .size(13.0)
                        .weight(500.0)
                        .color(tone)
                        .styled_as(&self.delta_style)
                        .into_widget(),
                );
                let way = match self.trend {
                    Trend::Up => "up ",
                    Trend::Down => "down ",
                    Trend::Neutral => "",
                };
                said.push_str(&format!(", {way}{}", self.delta));
            }
            if !self.helper.is_empty() {
                if !meta.is_empty() {
                    meta.push(gap_w(6.0).into_widget());
                }
                meta.push(
                    text(self.helper.clone())
                        .size(13.0)
                        .color(c.muted_foreground)
                        .styled_as(&self.helper_style)
                        .into_widget(),
                );
                said.push_str(&format!(" {}", self.helper));
            }
            col.push(gap_h(8.0).into_widget());
            col.push(
                row(meta)
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .main_axis_size(MainAxisSize::Min)
                    .into_widget(),
            );
        }
        let stretch = self.sparkline.is_some();
        if let Some(s) = self.sparkline {
            col.push(gap_h(8.0).into_widget());
            col.push(s);
        }
        // Hug the content unless a chart has to stretch across the card.
        let cross = if stretch { CrossAxisAlignment::Stretch } else { CrossAxisAlignment::Start };
        let body = column(col).cross_axis_alignment(cross).main_axis_size(MainAxisSize::Min);
        let boxed = card()
            .padding(EdgeInsets::symmetric(20.0, 16.0))
            .style(self.style.unwrap_or_default())
            .child(body);
        crate::widgets::semantics(SemanticsRole::Group, said, boxed).into_widget()
    }
}
