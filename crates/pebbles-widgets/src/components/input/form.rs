//! [`Form`] — a stack of [`Field`](super::Field)s with a Cancel / Submit footer.
//! Validation stays the caller's (it knows the rules): pass `.valid(false)` to hold the
//! submit button off, and server errors by field name with `.error(name, msg)` /
//! `.errors(map)` — each lands under the field added with `.field(name, ..)`.
//!
//! ```ignore
//! form()
//!     .field("email", field(text_field()).label("Email"))
//!     .valid(email_ok)
//!     .error_opt("email", server_error)
//!     .busy(saving)
//!     .on_submit(move || save())
//! ```

use std::collections::HashMap;

use pebbles_core::context::{Callback, IntoCallback};
use pebbles_core::widget::{AnyWidget, IntoWidget};
use pebbles_foundation::{CrossAxisAlignment, MainAxisAlignment, MainAxisSize};

use crate::components::{ButtonVariant, Field, button};
use crate::widgets::{column, gap_h, gap_w, row};

enum Item {
    Field(String, Field),
    Other(AnyWidget),
}

/// Build with [`form`].
pub struct Form {
    items: Vec<Item>,
    errors: HashMap<String, String>,
    valid: bool,
    busy: bool,
    submit_label: String,
    cancel_label: String,
    on_submit: Option<Callback>,
    on_cancel: Option<Callback>,
}

pub fn form() -> Form {
    Form {
        items: Vec::new(),
        errors: HashMap::new(),
        valid: true,
        busy: false,
        submit_label: "Save".into(),
        cancel_label: String::new(),
        on_submit: None,
        on_cancel: None,
    }
}

impl Form {
    /// A field the server errors can name.
    pub fn field(mut self, name: impl Into<String>, field: Field) -> Self {
        self.items.push(Item::Field(name.into(), field));
        self
    }
    /// Any other widget between the fields.
    pub fn child(mut self, w: impl IntoWidget) -> Self {
        self.items.push(Item::Other(w.into_widget()));
        self
    }
    /// A server error for the field named `name`.
    pub fn error(mut self, name: impl Into<String>, message: impl Into<String>) -> Self {
        self.errors.insert(name.into(), message.into());
        self
    }
    /// Server errors by field name.
    pub fn errors(mut self, errors: HashMap<String, String>) -> Self {
        self.errors.extend(errors);
        self
    }
    /// False holds the submit button off (default true). A shown server error also does.
    pub fn valid(mut self, valid: bool) -> Self {
        self.valid = valid;
        self
    }
    /// Shows the submit button busy (and blocks it) while a save runs.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }
    pub fn submit_label(mut self, s: impl Into<String>) -> Self {
        self.submit_label = s.into();
        self
    }
    /// The Cancel button's text; empty (default) = no Cancel button.
    pub fn cancel_label(mut self, s: impl Into<String>) -> Self {
        self.cancel_label = s.into();
        self
    }
    pub fn on_submit(mut self, cb: impl IntoCallback) -> Self {
        self.on_submit = Some(cb.into_callback());
        self
    }
    pub fn on_cancel(mut self, cb: impl IntoCallback) -> Self {
        self.on_cancel = Some(cb.into_callback());
        self
    }
}

impl IntoWidget for Form {
    fn into_widget(self) -> AnyWidget {
        let blocked = !self.valid || self.busy || !self.errors.is_empty();
        let mut col: Vec<AnyWidget> = Vec::new();
        for item in self.items {
            if !col.is_empty() {
                col.push(gap_h(16.0).into_widget());
            }
            col.push(match item {
                Item::Field(name, f) => match self.errors.get(&name) {
                    Some(msg) => f.error(msg.clone()).into_widget(),
                    None => f.into_widget(),
                },
                Item::Other(w) => w,
            });
        }
        let mut footer: Vec<AnyWidget> = Vec::new();
        if !self.cancel_label.is_empty() {
            let mut b = button(self.cancel_label).variant(ButtonVariant::Outline).disabled(self.busy);
            if let Some(cb) = self.on_cancel {
                b = b.on_pressed(cb);
            }
            footer.push(b.into_widget());
            footer.push(gap_w(8.0).into_widget());
        }
        let mut submit = button(self.submit_label).loading(self.busy).disabled(blocked);
        if let Some(cb) = self.on_submit {
            submit = submit.on_pressed(cb);
        }
        footer.push(submit.into_widget());
        col.push(gap_h(20.0).into_widget());
        col.push(
            row(footer)
                .main_axis_alignment(MainAxisAlignment::End)
                .main_axis_size(MainAxisSize::Max)
                .into_widget(),
        );
        column(col)
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .main_axis_size(MainAxisSize::Min)
            .into_widget()
    }
}
