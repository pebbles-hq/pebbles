//! [`GridPaper`] — a grid of lines over its child, to check what lines up.

use pebbles_foundation::{Color, Offset};

use crate::widgets::{canvas, ignore_pointer, positioned, stack};
use pebbles_core::children;
use pebbles_core::widget::{AnyWidget, IntoWidget};

/// Squared paper over `child` (Flutter `GridPaper`).
#[derive(Clone)]
pub struct GridPaper {
    child: AnyWidget,
    color: Color,
    interval: f64,
    divisions: u32,
    subdivisions: u32,
}

/// See [`GridPaper`]. A strong line every 100 px, two parts between two of them, five in each of those.
pub fn grid_paper(child: impl IntoWidget) -> GridPaper {
    GridPaper {
        child: child.into_widget(),
        color: Color::from_rgba8(0x7F, 0xC3, 0xE8, 0x7F),
        interval: 100.0,
        divisions: 2,
        subdivisions: 5,
    }
}

impl GridPaper {
    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }
    /// The distance between two strong lines.
    pub fn interval(mut self, px: f64) -> Self {
        self.interval = px.max(1.0);
        self
    }
    /// How many parts lie between two strong lines.
    pub fn divisions(mut self, n: u32) -> Self {
        self.divisions = n.max(1);
        self
    }
    /// How many parts each division has.
    pub fn subdivisions(mut self, n: u32) -> Self {
        self.subdivisions = n.max(1);
        self
    }
}

impl IntoWidget for GridPaper {
    fn into_widget(self) -> AnyWidget {
        let (color, step) = (self.color, self.interval / f64::from(self.divisions * self.subdivisions));
        let (divisions, subdivisions) = (self.divisions, self.subdivisions);
        // A line less than 2 px from the next one paints a grey area, not a grid.
        let step = step.max(2.0);
        let lines = canvas(move |c| {
            let size = c.size();
            let width = |i: u32| {
                if i.is_multiple_of(divisions * subdivisions) {
                    1.0
                } else if i.is_multiple_of(subdivisions) {
                    0.5
                } else {
                    0.25
                }
            };
            for i in 0..=(size.width / step) as u32 {
                let x = f64::from(i) * step;
                c.stroke_line(Offset::new(x, 0.0), Offset::new(x, size.height), width(i), color);
            }
            for i in 0..=(size.height / step) as u32 {
                let y = f64::from(i) * step;
                c.stroke_line(Offset::new(0.0, y), Offset::new(size.width, y), width(i), color);
            }
        });
        stack(children![
            self.child,
            positioned(ignore_pointer(lines)).left(0.0).top(0.0).right(0.0).bottom(0.0)
        ])
        .into_widget()
    }
}
