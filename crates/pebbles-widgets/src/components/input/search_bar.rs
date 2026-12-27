//! [`SearchBar`] — a search field: the magnifier at the start, a clear (×) button while it has text, the placeholder as its
//! accessible name, and a search event on Enter. A thin shell over [`TextField`](super::TextField) with [`InputKind::Search`]
//! (hover / focus / disabled feedback, the caret, selection and IME are the field's own).
//!
//! ```ignore
//! search_bar().placeholder("Search orders").on_changed(|q| filter(q)).on_search(|q| run(q))
//! ```

use std::rc::Rc;

use pebbles_core::Signal;
use pebbles_core::widget::{AnyWidget, IntoWidget};
use pebbles_render::Border;

use super::{InputKind, text_field};
use crate::design::look::Part;
use crate::style::style;
use crate::theme::theme;

/// A handler that gets the text.
type TextCallback = Rc<dyn Fn(&str)>;

/// Build with [`search_bar`].
pub struct SearchBar {
    placeholder: String,
    value: Option<String>,
    bind: Option<Signal<String>>,
    width: Option<f64>,
    disabled: bool,
    on_changed: Option<TextCallback>,
    on_search: Option<TextCallback>,
}

pub fn search_bar() -> SearchBar {
    SearchBar {
        placeholder: "Search".into(),
        value: None,
        bind: None,
        width: None,
        disabled: false,
        on_changed: None,
        on_search: None,
    }
}

impl SearchBar {
    /// Shown while it is empty; screen readers read it as the field's name.
    pub fn placeholder(mut self, s: impl Into<String>) -> Self {
        self.placeholder = s.into();
        self
    }
    /// The text it starts with.
    pub fn value(mut self, s: impl Into<String>) -> Self {
        self.value = Some(s.into());
        self
    }
    /// Read and write the text through `signal` (two-way).
    pub fn bind(mut self, signal: Signal<String>) -> Self {
        self.bind = Some(signal);
        self
    }
    pub fn width(mut self, w: f64) -> Self {
        self.width = Some(w);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Runs on every edit, and with `""` when the clear button empties it.
    pub fn on_changed(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.on_changed = Some(Rc::new(f));
        self
    }
    /// Runs when Enter is pressed; gets the text.
    pub fn on_search(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.on_search = Some(Rc::new(f));
        self
    }
}

impl IntoWidget for SearchBar {
    fn into_widget(self) -> AnyWidget {
        let mut f =
            text_field().kind(InputKind::Search).placeholder(self.placeholder).disabled(self.disabled);
        if let Some(v) = self.value {
            f = f.value(v);
        }
        if let Some(s) = self.bind {
            f = f.bind(s);
        }
        if let Some(w) = self.width {
            f = f.width(w);
        }
        if let Some(cb) = self.on_changed {
            f = f.on_changed(move |v| cb(v));
        }
        if let Some(cb) = self.on_search {
            f = f.on_submit(move |v| cb(v));
        }
        let th = theme();
        if th.m3() {
            // Material's search bar: a filled stadium without a line.
            let round = style().radius_all(th.corner(Part::Search)).background(th.colors.muted);
            f = f.style(round.border(Border::new(th.colors.muted, th.border_width)));
        }
        f.into_widget()
    }
}
