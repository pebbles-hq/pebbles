//! [`Region`] — one named area of an app shell (header, sidebar, aside, main, footer,
//! bottom): the padding and edge rule that area normally has, on the theme's own
//! tokens. It does not place itself; the shell (a row/column of regions) does.
//!
//! ```ignore
//! region(RegionArea::Header).child(text("Orders"))
//! ```

use pebbles_foundation::EdgeInsets;
use pebbles_render::{Border, BorderSide, BoxDecoration, SemanticsRole};

use crate::theme::theme;
use crate::widgets::Container;
use pebbles_core::widget::{AnyWidget, IntoWidget};

/// Which part of the shell a [`Region`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionArea {
    Header,
    Sidebar,
    Aside,
    Main,
    Footer,
    Bottom,
}

/// Build with [`region`].
pub struct Region {
    area: RegionArea,
    child: Option<AnyWidget>,
}

pub fn region(area: RegionArea) -> Region {
    Region { area, child: None }
}

impl Region {
    pub fn child(mut self, child: impl IntoWidget) -> Self {
        self.child = Some(child.into_widget());
        self
    }
}

impl IntoWidget for Region {
    fn into_widget(self) -> AnyWidget {
        let c = theme().colors;
        let rule = |top, right, bottom, left| {
            let s = |on: bool| if on { BorderSide::new(c.border, 1.0) } else { BorderSide::NONE };
            BoxDecoration::new().border(Border::only(s(top), s(right), s(bottom), s(left)))
        };
        let (pad, deco, name) = match self.area {
            RegionArea::Header => {
                (EdgeInsets::symmetric(16.0, 10.0), rule(false, false, true, false), "Header")
            }
            RegionArea::Footer => {
                (EdgeInsets::symmetric(16.0, 10.0), rule(true, false, false, false), "Footer")
            }
            RegionArea::Bottom => {
                (EdgeInsets::symmetric(16.0, 10.0), rule(true, false, false, false), "Bottom")
            }
            RegionArea::Sidebar => {
                (EdgeInsets::all(8.0), rule(false, true, false, false).color(c.card), "Sidebar")
            }
            RegionArea::Aside => (EdgeInsets::all(16.0), rule(false, false, false, true), "Aside"),
            RegionArea::Main => (EdgeInsets::all(16.0), BoxDecoration::new(), "Main"),
        };
        let mut body = Container::new().padding(pad).decoration(deco);
        if let Some(ch) = self.child {
            body = body.child(ch);
        }
        crate::widgets::semantics(SemanticsRole::Group, name, body).into_widget()
    }
}
