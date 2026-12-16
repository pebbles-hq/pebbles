//! [`ThemeSwitcher`] — Light / Dark / System, wired to the app's
//! [`ThemeMode`](crate::theme::ThemeMode): picking one calls `set_theme_mode`, and the
//! highlighted segment follows `theme_mode()`, so it also tracks changes made elsewhere.
//! (Pebbles has one palette pair, so there is no theme *list*; a host with several
//! themes adds its own `select` beside it.)

use pebbles_core::widget::{AnyWidget, IntoWidget};
use pebbles_core::component_props;

use crate::components::segmented;
use crate::theme::{ControlSize, ThemeMode, set_theme_mode, theme_mode};

/// Build with [`theme_switcher`].
pub struct ThemeSwitcher {
    label: String,
    size: ControlSize,
}

pub fn theme_switcher() -> ThemeSwitcher {
    ThemeSwitcher { label: "Appearance".into(), size: ControlSize::Md }
}

impl ThemeSwitcher {
    /// Names the group for screen readers (not shown).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }
}

impl IntoWidget for ThemeSwitcher {
    fn into_widget(self) -> AnyWidget {
        component_props(render, self).into_widget()
    }
}

fn render(p: &ThemeSwitcher) -> AnyWidget {
    let cur = match theme_mode() {
        ThemeMode::Light => "Light",
        ThemeMode::Dark => "Dark",
        ThemeMode::System => "System",
    };
    segmented(["Light", "Dark", "System"])
        .value(cur)
        .label(p.label.clone())
        .size(p.size)
        .on_changed(|v| {
            set_theme_mode(match v {
                "Light" => ThemeMode::Light,
                "Dark" => ThemeMode::Dark,
                _ => ThemeMode::System,
            })
        })
        .into_widget()
}
