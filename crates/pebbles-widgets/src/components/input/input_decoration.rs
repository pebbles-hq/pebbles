//! [`InputDecoration`]: Flutter's, the one description of what surrounds an input: its fill, its line in every
//! state, its room, and the styles of its label, hint, helper and error. Taken by `text_field`, `text_area`,
//! `select`, `combobox`, `multi_select`, `date_field` and `time_field`.

use pebbles_foundation::{Alignment, Color, CrossAxisAlignment, EdgeInsets, MainAxisSize};
use pebbles_render::{Border, BorderRadius, BorderSide, BoxConstraints, BoxDecoration, IconData, TextStyle};

use super::button_style::over;
use crate::design::widget_state::{WidgetState, WidgetStateProperty, WidgetStates};
use crate::theme::theme;
use crate::widgets::{Container, Expanded, column, gap_h, row, text};
use pebbles_core::widget::{AnyWidget, IntoWidget};

/// The line of an input (Flutter `InputBorder`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputBorder {
    /// Flutter `InputBorder.none`.
    None,
    /// A line under the input; the radius rounds the fill (Flutter `UnderlineInputBorder`).
    Underline(BorderSide, BorderRadius),
    /// A line around it (Flutter `OutlineInputBorder`).
    Outline(BorderSide, BorderRadius),
}

impl InputBorder {
    /// A line under the input, square corners.
    pub const fn underline(side: BorderSide) -> Self {
        Self::Underline(side, BorderRadius::ZERO)
    }
    /// A line around the input, every corner alike.
    pub const fn outline(side: BorderSide, radius: f64) -> Self {
        Self::Outline(side, BorderRadius::circular(radius))
    }

    /// The same shape with another side.
    fn with_side(self, side: BorderSide) -> Self {
        match self {
            Self::None => Self::None,
            Self::Underline(_, r) => Self::Underline(side, r),
            Self::Outline(_, r) => Self::Outline(side, r),
        }
    }

    fn radius(self) -> BorderRadius {
        match self {
            Self::None => BorderRadius::ZERO,
            Self::Underline(_, r) | Self::Outline(_, r) => r,
        }
    }
}

/// What surrounds an input (Flutter `InputDecoration`). What isn't set stays as the input and the theme have it.
///
/// The label stays above the input and the helper or error below it, as everywhere in Pebbles.
///
/// ```
/// use pebbles_foundation::{Color, EdgeInsets};
/// use pebbles_render::BorderSide;
/// use pebbles_widgets::{InputBorder, InputDecoration, text_field};
/// let blue = Color::from_rgb8(37, 99, 235);
/// let d = InputDecoration::new()
///     .label_text("Email")
///     .hint_text("you@example.com")
///     .filled(true)
///     .fill_color(Color::from_rgb8(241, 245, 249))
///     .content_padding(EdgeInsets::symmetric(16.0, 12.0))
///     .enabled_border(InputBorder::underline(BorderSide::new(Color::from_rgb8(148, 163, 184), 1.0)))
///     .focused_border(InputBorder::underline(BorderSide::new(blue, 2.0)));
/// let _ = text_field().decoration(d);
/// ```
#[derive(Clone, Default)]
pub struct InputDecoration {
    pub label_text: Option<String>,
    pub label_style: Option<TextStyle>,
    pub hint_text: Option<String>,
    pub hint_style: Option<TextStyle>,
    pub helper_text: Option<String>,
    pub helper_style: Option<TextStyle>,
    pub error_text: Option<String>,
    pub error_style: Option<TextStyle>,
    /// Under the input, at its end ("12 / 80").
    pub counter_text: Option<String>,
    pub counter_style: Option<TextStyle>,
    pub prefix_icon: Option<IconData>,
    pub prefix_icon_color: Option<WidgetStateProperty<Color>>,
    pub suffix_icon: Option<IconData>,
    pub suffix_icon_color: Option<WidgetStateProperty<Color>>,
    /// Before what is typed, on the same line ("€").
    pub prefix_text: Option<String>,
    pub prefix_style: Option<TextStyle>,
    pub suffix_text: Option<String>,
    pub suffix_style: Option<TextStyle>,
    /// `false`: no fill. `None`: the `fill_color` when there is one, else the input's own.
    pub filled: Option<bool>,
    pub fill_color: Option<WidgetStateProperty<Color>>,
    /// Over the fill while hovered.
    pub hover_color: Option<Color>,
    /// Over the fill while focused.
    pub focus_color: Option<Color>,
    pub content_padding: Option<EdgeInsets>,
    pub constraints: Option<BoxConstraints>,
    /// The shape of the line in every state that has none of its own; its colour and width stay the input's.
    pub border: Option<InputBorder>,
    pub enabled_border: Option<InputBorder>,
    pub focused_border: Option<InputBorder>,
    pub error_border: Option<InputBorder>,
    pub focused_error_border: Option<InputBorder>,
    pub disabled_border: Option<InputBorder>,
}

macro_rules! setters {
    ($($(#[$doc:meta])* $name:ident: $t:ty),* $(,)?) => {$(
        $(#[$doc])*
        pub fn $name(mut self, value: impl Into<$t>) -> Self {
            self.$name = Some(value.into());
            self
        }
    )*};
}

impl InputDecoration {
    pub fn new() -> Self {
        Self::default()
    }

    setters! {
        label_text: String,
        label_style: TextStyle,
        hint_text: String,
        hint_style: TextStyle,
        helper_text: String,
        helper_style: TextStyle,
        error_text: String,
        error_style: TextStyle,
        counter_text: String,
        counter_style: TextStyle,
        prefix_icon: IconData,
        prefix_icon_color: WidgetStateProperty<Color>,
        suffix_icon: IconData,
        suffix_icon_color: WidgetStateProperty<Color>,
        prefix_text: String,
        prefix_style: TextStyle,
        suffix_text: String,
        suffix_style: TextStyle,
        filled: bool,
        fill_color: WidgetStateProperty<Color>,
        hover_color: Color,
        focus_color: Color,
        content_padding: EdgeInsets,
        constraints: BoxConstraints,
        border: InputBorder,
        enabled_border: InputBorder,
        focused_border: InputBorder,
        error_border: InputBorder,
        focused_error_border: InputBorder,
        disabled_border: InputBorder,
    }

    /// No line and no fill: the input alone (Flutter `InputDecoration.collapsed`).
    pub fn collapsed(hint: impl Into<String>) -> Self {
        Self::new()
            .hint_text(hint)
            .border(InputBorder::None)
            .filled(false)
            .content_padding(EdgeInsets::all(0.0))
    }
}

/// The states of an input.
pub(crate) fn input_states(hovered: bool, focused: bool, error: bool, disabled: bool) -> WidgetStates {
    WidgetStates::NONE
        .with(WidgetState::Hovered, hovered && !disabled)
        .with(WidgetState::Focused, focused && !disabled)
        .with(WidgetState::Error, error)
        .with(WidgetState::Disabled, disabled)
}

/// The box of an input as drawn now.
pub(crate) struct InputBox {
    /// The fill, the shadow and the corners; the line too, unless it is in `line`.
    pub deco: BoxDecoration,
    /// What lies over the content: a line that may change its width without moving it.
    pub line: Option<BoxDecoration>,
    /// Added to the content's padding, so it stays where the input's own line would have put it.
    pub inset: f64,
}

impl InputDecoration {
    /// Whether it sets a line for any state.
    fn has_border(&self) -> bool {
        [
            self.border,
            self.enabled_border,
            self.focused_border,
            self.error_border,
            self.focused_error_border,
            self.disabled_border,
        ]
        .iter()
        .any(Option::is_some)
    }

    /// Whether the text may start elsewhere than the input itself puts it.
    pub(crate) fn moves_text(&self) -> bool {
        self.content_padding.is_some()
            || self.prefix_text.is_some()
            || self.constraints.is_some()
            || self.has_border()
    }

    /// The line in `s`; `own` is the side the input would draw itself, for [`Self::border`].
    fn border_in(&self, s: WidgetStates, own: BorderSide) -> Option<InputBorder> {
        let (error, focused) = (s.contains(WidgetState::Error), s.contains(WidgetState::Focused));
        let named = if s.contains(WidgetState::Disabled) {
            if error { self.error_border } else { self.disabled_border }
        } else if error {
            if focused { self.focused_error_border } else { self.error_border }
        } else if focused {
            self.focused_border
        } else {
            self.enabled_border
        };
        // A state without a line of its own keeps the shape, in the input's colour for that state.
        named.or_else(|| self.border.or(self.enabled_border).map(|b| b.with_side(own)))
    }

    /// `own`: the box the input draws itself (its line included), `ring` what it lays over it, `side` its line now,
    /// `base` the width its line takes at rest.
    pub(crate) fn boxed(
        &self,
        mut own: BoxDecoration,
        ring: Option<BoxDecoration>,
        side: BorderSide,
        base: f64,
        s: WidgetStates,
    ) -> InputBox {
        if self.filled == Some(false) {
            own.color = None;
        } else if let Some(c) = self.fill_color.as_ref().and_then(|p| p.resolve(s)) {
            own.color = Some(c);
        }
        for (state, top) in
            [(WidgetState::Focused, self.focus_color), (WidgetState::Hovered, self.hover_color)]
        {
            if let Some(top) = top.filter(|_| s.contains(state) && self.filled != Some(false)) {
                own.color = Some(own.color.map_or(top, |under| over(top, under)));
            }
        }
        if !self.has_border() {
            return InputBox { deco: own, line: ring, inset: 0.0 };
        }
        let line = self.border_in(s, side).unwrap_or(InputBorder::Outline(side, own.radius));
        own.border = None;
        own.radius = line.radius();
        let over = BoxDecoration::new().radius(own.radius);
        let line = match line {
            InputBorder::None => None,
            InputBorder::Underline(side, _) => {
                let none = BorderSide::NONE;
                Some(BoxDecoration::new().border(Border::only(none, none, side, none)))
            }
            InputBorder::Outline(side, _) => Some(over.border(Border::all(side))),
        };
        InputBox { deco: own, line, inset: base }
    }

    /// A one-line input's box around `content`: `room` and `height` are the input's own, which a content padding
    /// replaces.
    pub(crate) fn around(
        &self,
        content: AnyWidget,
        shell: InputBox,
        room: EdgeInsets,
        height: f64,
        width: Option<f64>,
    ) -> Container {
        let p = self.content_padding.unwrap_or(room);
        let more = shell.inset;
        let pad = EdgeInsets::only(p.left + more, p.top + more, p.right + more, p.bottom + more);
        let mut c = Container::new().decoration(shell.deco).padding(pad);
        if let Some(w) = width {
            c = c.width(w);
        }
        c = match self.content_padding {
            None => c.height(height).alignment(Alignment::CENTER_LEFT).child(content),
            Some(_) => c.child(content),
        };
        if let Some(b) = self.constraints {
            c = c.constraints(b);
        }
        match shell.line {
            Some(line) => c.foreground_decoration(line),
            None => c,
        }
    }

    /// An icon's colour in `s`, else `own`.
    pub(crate) fn icon_color(p: &Option<WidgetStateProperty<Color>>, s: WidgetStates, own: Color) -> Color {
        p.as_ref().and_then(|p| p.resolve(s)).unwrap_or(own)
    }

    /// `input` with the label above it and the helper or error, and the counter, below.
    pub(crate) fn with_texts(&self, input: AnyWidget) -> AnyWidget {
        if self.label_text.is_none()
            && self.helper_text.is_none()
            && self.error_text.is_none()
            && self.counter_text.is_none()
        {
            return input;
        }
        let c = theme().colors;
        let plain = TextStyle::new();
        let mut col: Vec<AnyWidget> = Vec::new();
        if let Some(label) = &self.label_text {
            let t = text(label.clone()).size(13.5).weight(500.0).color(c.foreground);
            col.push(t.text_style(self.label_style.as_ref().unwrap_or(&plain)).into_widget());
            col.push(gap_h(7.0).into_widget());
        }
        col.push(input);
        let below = match (&self.error_text, &self.helper_text) {
            (Some(e), _) => {
                let t = text(e.clone()).size(12.5).color(c.destructive_text());
                Some(t.text_style(self.error_style.as_ref().unwrap_or(&plain)))
            }
            (None, Some(h)) => {
                let t = text(h.clone()).size(12.5).color(c.muted_foreground);
                Some(t.text_style(self.helper_style.as_ref().unwrap_or(&plain)))
            }
            (None, None) => None,
        };
        let counter = self.counter_text.as_ref().map(|t| {
            let t = text(t.clone()).size(12.5).color(c.muted_foreground);
            t.text_style(self.counter_style.as_ref().unwrap_or(&plain))
        });
        if below.is_some() || counter.is_some() {
            col.push(gap_h(6.0).into_widget());
        }
        match (below, counter) {
            (Some(b), None) => col.push(b.into_widget()),
            (b, Some(n)) => {
                let b = b.unwrap_or_else(|| text(""));
                col.push(row(vec![Expanded::new(b).into_widget(), n.into_widget()]).into_widget());
            }
            (None, None) => {}
        }
        column(col)
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .main_axis_size(MainAxisSize::Min)
            .into_widget()
    }
}
