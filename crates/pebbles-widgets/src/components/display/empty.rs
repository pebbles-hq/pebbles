//! [`Empty`] — an empty-state placeholder (shadcn's `Empty`): a centered icon,
//! title, description and optional action.

use pebbles_foundation::{Color, MainAxisSize};
use pebbles_render::{BorderRadius, BoxDecoration, IconData, TextStyle};

use crate::components::icon;
use crate::style::{Style, styled};
use crate::theme::theme;
use crate::widgets::{Container, center, column, gap_h, text};
use pebbles_core::widget::{AnyWidget, IntoWidget};

/// An empty-state block. Build with [`empty`]; all parts are optional.
#[derive(Clone, Default)]
pub struct Empty {
    icon: Option<IconData>,
    title: Option<String>,
    description: Option<String>,
    action: Option<AnyWidget>,
    icon_color: Option<Color>,
    icon_background: Option<Color>,
    title_style: Option<TextStyle>,
    description_style: Option<TextStyle>,
    style: Option<Style>,
}

/// Create an [`Empty`] state.
pub fn empty() -> Empty {
    Empty::default()
}

impl Empty {
    /// A glyph shown in a muted circle above the text.
    pub fn icon(mut self, icon: impl Into<IconData>) -> Self {
        self.icon = Some(icon.into());
        self
    }
    pub fn title(mut self, s: impl Into<String>) -> Self {
        self.title = Some(s.into());
        self
    }
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = Some(s.into());
        self
    }
    /// The glyph's colour.
    pub fn icon_color(mut self, value: Color) -> Self {
        self.icon_color = Some(value);
        self
    }
    /// The circle behind the glyph.
    pub fn icon_background(mut self, value: Color) -> Self {
        self.icon_background = Some(value);
        self
    }
    /// How the title looks; what it does not say stays the theme's.
    pub fn title_style(mut self, value: TextStyle) -> Self {
        self.title_style = Some(value);
        self
    }
    /// How the description looks; what it does not say stays the theme's.
    pub fn description_style(mut self, value: TextStyle) -> Self {
        self.description_style = Some(value);
        self
    }
    /// A surface of its own: fill, line, corners, padding, size.
    pub fn style(mut self, value: Style) -> Self {
        self.style = Some(value);
        self
    }
    /// An action widget (e.g. a button) below the text.
    pub fn action(mut self, w: impl IntoWidget) -> Self {
        self.action = Some(w.into_widget());
        self
    }
}

impl IntoWidget for Empty {
    fn into_widget(self) -> AnyWidget {
        let th = theme();
        let c = th.colors;
        let mut items: Vec<AnyWidget> = Vec::new();
        if let Some(ic) = self.icon {
            items.push(
                Container::new()
                    .decoration(
                        BoxDecoration::new()
                            .color(self.icon_background.unwrap_or(c.secondary))
                            .radius(BorderRadius::all(999.0)),
                    )
                    .padding(th.pad_all(14.0))
                    .child(icon(ic).size(24.0).color(self.icon_color.unwrap_or(c.muted_foreground)))
                    .into_widget(),
            );
            items.push(gap_h(14.0).into_widget());
        }
        if let Some(t) = self.title {
            items.push(
                text(t).size(15.0).semibold().color(c.foreground).styled_as(&self.title_style).into_widget(),
            );
        }
        if let Some(d) = self.description {
            items.push(gap_h(4.0).into_widget());
            items.push(
                text(d)
                    .size(13.0)
                    .line_height(1.4)
                    .color(c.muted_foreground)
                    .styled_as(&self.description_style)
                    .into_widget(),
            );
        }
        if let Some(a) = self.action {
            items.push(gap_h(16.0).into_widget());
            items.push(a);
        }
        let block = center(
            column(items)
                .cross_axis_alignment(pebbles_foundation::CrossAxisAlignment::Center)
                .main_axis_size(MainAxisSize::Min),
        );
        match self.style {
            Some(s) => styled(block, s),
            None => block.into_widget(),
        }
    }
}
