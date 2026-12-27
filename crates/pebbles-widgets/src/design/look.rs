//! What each look ([`DesignLanguage`]) makes of a kind of part: its corners, its lift and its line. The widgets ask
//! for the part they draw, never for a look, so a new look is answered here and not in every widget.
//!
//! - **Compact** (`Default`): square, flat, hairlines.
//! - **Modern** (`Tailwind`): the theme's radius and soft shadows, after shadcn.
//! - **Material**: Material 3 as Flutter has it: a radius per kind of part, Material's elevations, no line around
//!   a raised surface.

use pebbles_foundation::{Color, Offset};
use pebbles_render::{Border, BorderRadius, BorderSide, BoxDecoration, BoxShadow};

use super::theme::{ControlMetrics, DesignLanguage, Theme, mix};

/// A kind of part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// A button, a toggle, a segmented control.
    Control,
    /// What is typed or picked in.
    Field,
    Card,
    /// A menu, a list that opens, a popover.
    Menu,
    MenuRow,
    HoverCard,
    Dialog,
    Toast,
    Chip,
    /// A place in a navigation.
    Nav,
    /// A day in a calendar.
    Day,
    Calendar,
    /// A panel at the window's edge.
    Sheet,
    /// What is searched in.
    Search,
    /// A small round-cornered mark.
    Small,
}

impl Theme {
    /// Whether Material decides: its look, with the radius it came with (a radius of the developer's own wins).
    fn is_material(&self) -> bool {
        self.design == DesignLanguage::Material && self.radius == DesignLanguage::Material.radius()
    }

    /// The Material look, whatever the radius.
    pub(crate) fn m3(&self) -> bool {
        self.design == DesignLanguage::Material
    }

    /// The room left and right of a field's text: Material's is less than its buttons'.
    pub(crate) fn field_room(&self, m: &ControlMetrics) -> f64 {
        if self.m3() { m.padding_x.min(16.0) } else { m.padding_x }
    }

    /// The corners of `part`.
    pub(crate) fn corner(&self, part: Part) -> f64 {
        if self.is_material() {
            return match part {
                Part::Control | Part::Nav | Part::Day | Part::Search => 999.0,
                Part::Field | Part::Menu | Part::Toast | Part::Small => 4.0,
                Part::Card | Part::HoverCard => 12.0,
                Part::Dialog | Part::Calendar | Part::Sheet => 28.0,
                Part::Chip => 8.0,
                Part::MenuRow => 0.0,
            };
        }
        match part {
            Part::Control | Part::Field | Part::Card | Part::Menu | Part::Nav | Part::Calendar => self.radius,
            Part::Search => self.radius,
            Part::Sheet => 0.0,
            Part::MenuRow | Part::Small => self.radius_sm(),
            Part::Day => self.radius_md(),
            Part::HoverCard | Part::Toast => self.radius + 2.0,
            Part::Dialog => self.radius + 4.0,
            Part::Chip => self.pill(),
        }
    }

    /// The shadows under `part`.
    pub(crate) fn lift(&self, part: Part) -> Vec<BoxShadow> {
        if self.m3() {
            return BoxShadow::elevation(self.elevation_of(part));
        }
        let far = |alpha, down, blur, spread| {
            vec![BoxShadow::new(Color::from_rgba8(0, 0, 0, alpha), Offset::new(0.0, down), blur, spread)]
        };
        match part {
            Part::Card => self.elevation_shadow(self.elevation).into_iter().collect(),
            Part::Menu | Part::Calendar => far(45, 8.0, 22.0, -4.0),
            Part::HoverCard => far(45, 8.0, 24.0, -6.0),
            Part::Toast => far(60, 8.0, 24.0, -6.0),
            Part::Dialog => far(90, 18.0, 40.0, -8.0),
            _ => Vec::new(),
        }
    }

    /// Material's elevation of `part`.
    fn elevation_of(&self, part: Part) -> f64 {
        match part {
            Part::Card => self.elevation,
            Part::Sheet => 1.0,
            Part::Menu => 3.0,
            Part::HoverCard => 2.0,
            Part::Dialog | Part::Toast | Part::Calendar => 6.0,
            _ => 0.0,
        }
    }

    /// The box of a raised `part` on `fill`: corners, lift and line together.
    pub(crate) fn surface(&self, part: Part, fill: Color) -> BoxDecoration {
        let mut d = BoxDecoration::new().radius(BorderRadius::all(self.corner(part)));
        d.shadows = self.lift(part);
        if self.m3() {
            // No line. On a dark theme, where a shadow barely shows, higher is lighter (Material's tones).
            let tone = if self.dark { 0.04 + 0.01 * self.elevation_of(part) as f32 } else { 0.0 };
            return d.color(mix(fill, self.colors.foreground, tone));
        }
        d.color(fill).border(Border::all(BorderSide::new(self.colors.border, self.border_width)))
    }

    /// The line of a focused field, and other marks of what is active.
    pub(crate) fn active_line(&self) -> Color {
        if self.m3() { self.colors.primary } else { self.colors.ring }
    }
}
