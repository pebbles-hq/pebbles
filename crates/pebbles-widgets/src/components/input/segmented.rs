//! [`Segmented`] — a single choice from a row of text segments, by value. A thin
//! shell over [`ToggleGroup`](super::ToggleGroup) (single-select, a selection is always
//! kept), so hover/pressed/focus/disabled feedback and keyboard access are the toggle
//! cells'.
//!
//! ```ignore
//! segmented(["Day", "Week", "Month"]).value("Week").on_changed(move |v| set_range(v.to_string()))
//! ```

use std::rc::Rc;

use pebbles_render::SemanticsRole;

use crate::components::toggle_group_labels;
use crate::theme::ControlSize;
use pebbles_core::widget::{AnyWidget, IntoWidget};

/// A handler that gets the text.
type TextCallback = Rc<dyn Fn(&str)>;

/// Build with [`segmented`].
pub struct Segmented {
    options: Vec<String>,
    value: String,
    label: String,
    size: ControlSize,
    disabled: bool,
    style: Option<super::button_style::ButtonStyle>,
    on_changed: Option<TextCallback>,
}

pub fn segmented<I, S>(options: I) -> Segmented
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    Segmented {
        options: options.into_iter().map(Into::into).collect(),
        value: String::new(),
        label: "Options".into(),
        size: ControlSize::Md,
        disabled: false,
        style: None,
        on_changed: None,
    }
}

impl Segmented {
    /// The chosen option's text (none highlighted when it is not one of the options).
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }
    /// Names the group for screen readers (not shown).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// How the segments look, a value per state (Flutter `SegmentedButton.style`): `Selected` is the chosen one.
    pub fn style(mut self, style: super::button_style::ButtonStyle) -> Self {
        self.style = Some(style);
        self
    }
    /// Reports the picked option's text.
    pub fn on_changed(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.on_changed = Some(Rc::new(f));
        self
    }
}

impl IntoWidget for Segmented {
    fn into_widget(self) -> AnyWidget {
        let mut g = toggle_group_labels(self.options.clone()).size(self.size).disabled(self.disabled);
        if let Some(i) = self.options.iter().position(|o| *o == self.value) {
            g = g.value(i);
        }
        if let Some(style) = self.style {
            g = g.style(style);
        }
        if let Some(cb) = self.on_changed {
            let options = self.options;
            g = g.on_changed(move |sel| {
                if let Some(o) = sel.first().and_then(|&i| options.get(i)) {
                    cb(o);
                }
            });
        }
        crate::widgets::semantics(SemanticsRole::Group, self.label, g).disabled(self.disabled).into_widget()
    }
}
