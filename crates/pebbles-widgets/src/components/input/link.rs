//! [`Link`] — a text link: the theme's primary colour, underlined while the pointer is on it or the keyboard focus is
//! (never colour alone), a pointer cursor, a focus ring that does not move the text, Enter / Space to follow it, and a Link
//! role for screen readers. It does not open anything itself: `.on_click` decides (a route, an address, an action). The
//! router's `link(to, ..)` is the in-app navigation link; this is the text one.
//!
//! ```ignore
//! hyperlink("Terms of service").on_click(|| open_terms())
//! ```

use std::rc::Rc;

use pebbles_foundation::Color;
use pebbles_render::{Border, BorderRadius, BoxDecoration, Cursor};

use crate::theme::theme;
use crate::widgets::{Container, GestureDetector, Opacity, SemanticsRole, semantics, text};
use pebbles_core::component::{Element, component_props};
use pebbles_core::context::Callback;
use pebbles_core::focus::create_focus;
use pebbles_core::reactive::create_signal;
use pebbles_core::widget::{AnyWidget, IntoWidget};

/// Build with [`hyperlink`].
#[derive(Clone)]
pub struct Link {
    label: String,
    size: Option<f32>,
    color: Option<Color>,
    disabled: bool,
    on_click: Option<Callback>,
}

/// A text link with `label`; add [`Link::on_click`].
pub fn hyperlink(label: impl Into<String>) -> Link {
    Link { label: label.into(), size: None, color: None, disabled: false, on_click: None }
}

impl Link {
    /// Font size in px (default: the surrounding text's).
    pub fn size(mut self, px: f32) -> Self {
        self.size = Some(px);
        self
    }
    /// Override the link colour (default: the theme's primary).
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
    /// Dim it and stop it responding to the pointer and the keyboard (still announced, disabled).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Runs when the link is clicked, or Enter / Space is pressed on it.
    pub fn on_click(mut self, cb: impl Fn() + 'static) -> Self {
        self.on_click = Some(pebbles_core::action(cb));
        self
    }
}

impl IntoWidget for Link {
    fn into_widget(self) -> AnyWidget {
        Box::new(component_props(render, self))
    }
}

fn render(l: &Link) -> Element {
    let hovered = create_signal(false);
    let node = create_focus();
    let th = theme();
    let c = th.colors;
    let focused = !l.disabled && node.is_focus_visible();

    let mut label = text(l.label.clone()).color(l.color.unwrap_or(c.primary));
    if let Some(px) = l.size {
        label = label.size(px);
    }
    // Underlined while hovered or focused: the cue is not the colour alone.
    if !l.disabled && (hovered.get() || focused) {
        label = label.underline();
    }
    let mut body = Container::new().child(label);
    if focused {
        // A foreground ring never moves the text (PB2).
        body = body.foreground_decoration(
            BoxDecoration::new().radius(BorderRadius::all(2.0)).border(Border::new(c.ring, 2.0)),
        );
    }

    if l.disabled {
        return semantics(
            SemanticsRole::Link,
            l.label.clone(),
            GestureDetector::new(Opacity::new(0.55, body)).cursor(Cursor::NotAllowed),
        )
        .disabled(true)
        .into_widget();
    }

    let activation: Rc<dyn Fn()> = match &l.on_click {
        Some(Callback::Plain(f)) => f.clone(),
        _ => Rc::new(|| {}),
    };
    node.register(activation, None, false);
    let mut gesture = GestureDetector::new(body)
        .cursor(crate::design::theme::action_cursor())
        .on_hover_enter(move || hovered.set(true))
        .on_hover_exit(move || hovered.set(false))
        .on_pointer_down(move || node.request_focus());
    if let Some(cb) = l.on_click.clone() {
        gesture = gesture.on_tap(cb);
    }
    semantics(SemanticsRole::Link, l.label.clone(), gesture).into_widget()
}
