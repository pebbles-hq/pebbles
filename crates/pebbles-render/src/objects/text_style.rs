//! [`TextStyle`]: Flutter's `TextStyle`, the one description of how text looks that every text-drawing
//! widget takes. Every setting is optional; what isn't set comes from the text around it.

use pebbles_foundation::Color;

use crate::decoration::Gradient;

use super::paragraph::{FontFeature, FontVariation, TextDecorationStyle, TextShadow, TextStroke};

/// How thick the glyphs are (Flutter `FontWeight`): 100 to 900, and anything between for a variable font.
/// A plain number works wherever a `FontWeight` is asked for.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct FontWeight(pub f32);

impl FontWeight {
    pub const W100: Self = Self(100.0);
    pub const W200: Self = Self(200.0);
    pub const W300: Self = Self(300.0);
    pub const W400: Self = Self(400.0);
    pub const W500: Self = Self(500.0);
    pub const W600: Self = Self(600.0);
    pub const W700: Self = Self(700.0);
    pub const W800: Self = Self(800.0);
    pub const W900: Self = Self(900.0);
    pub const NORMAL: Self = Self::W400;
    pub const BOLD: Self = Self::W700;
}

impl From<f32> for FontWeight {
    fn from(w: f32) -> Self {
        Self(w)
    }
}

/// Upright or slanted glyphs (Flutter `FontStyle`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FontStyle {
    #[default]
    Normal,
    Italic,
}

/// The lines drawn with the text (Flutter `TextDecoration`): none, one, or several with [`combine`](Self::combine).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextDecoration {
    pub underline: bool,
    pub overline: bool,
    pub line_through: bool,
}

impl TextDecoration {
    /// No line, also where the text around it has one.
    pub const NONE: Self = Self { underline: false, overline: false, line_through: false };
    pub const UNDERLINE: Self = Self { underline: true, ..Self::NONE };
    pub const OVERLINE: Self = Self { overline: true, ..Self::NONE };
    pub const LINE_THROUGH: Self = Self { line_through: true, ..Self::NONE };

    /// Every line of `all`.
    pub fn combine(all: &[Self]) -> Self {
        all.iter().fold(Self::NONE, |a, b| Self {
            underline: a.underline || b.underline,
            overline: a.overline || b.overline,
            line_through: a.line_through || b.line_through,
        })
    }
}

/// How text looks (Flutter `TextStyle`). Settings left out come from the nearest `default_text_style`, or for a
/// span from its paragraph.
///
/// ```
/// use pebbles_render::{FontWeight, TextDecoration, TextStyle};
/// let title = TextStyle::new().font_size(24.0).font_weight(FontWeight::W600).letter_spacing(-0.2);
/// let link = title.clone().decoration(TextDecoration::UNDERLINE);
/// assert_eq!(link.font_size, Some(24.0));
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// `false`: what isn't set takes the default, not the style of the text around it.
    pub inherit: bool,
    pub color: Option<Color>,
    /// A fill behind the text, as high as its line.
    pub background_color: Option<Color>,
    /// The letters in a gradient, in place of `color` (in Flutter a `foreground` paint with a shader).
    pub gradient: Option<Gradient>,
    /// A line round the letters (in Flutter a second text with a stroked `foreground` paint).
    pub stroke: Option<TextStroke>,
    /// Logical pixels.
    pub font_size: Option<f32>,
    pub font_weight: Option<FontWeight>,
    pub font_style: Option<FontStyle>,
    /// Pixels added after each letter; may be negative.
    pub letter_spacing: Option<f32>,
    /// Pixels added at each space; may be negative.
    pub word_spacing: Option<f32>,
    /// The line's height as a multiple of the font size.
    pub height: Option<f32>,
    pub decoration: Option<TextDecoration>,
    /// The lines' colour (default: the text's).
    pub decoration_color: Option<Color>,
    pub decoration_style: Option<TextDecorationStyle>,
    /// The lines' thickness as a multiple of the font's own.
    pub decoration_thickness: Option<f32>,
    pub font_family: Option<String>,
    /// Families tried in order when `font_family` isn't there.
    pub font_family_fallback: Vec<String>,
    /// Shadows under the glyphs, in this order.
    pub shadows: Option<Vec<TextShadow>>,
    pub font_features: Option<Vec<FontFeature>>,
    pub font_variations: Option<Vec<FontVariation>>,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            inherit: true,
            color: None,
            background_color: None,
            gradient: None,
            stroke: None,
            font_size: None,
            font_weight: None,
            font_style: None,
            letter_spacing: None,
            word_spacing: None,
            height: None,
            decoration: None,
            decoration_color: None,
            decoration_style: None,
            decoration_thickness: None,
            font_family: None,
            font_family_fallback: Vec::new(),
            shadows: None,
            font_features: None,
            font_variations: None,
        }
    }
}

impl TextStyle {
    /// A style with nothing set.
    pub fn new() -> Self {
        Self::default()
    }
    pub fn inherit(mut self, yes: bool) -> Self {
        self.inherit = yes;
        self
    }
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
    pub fn gradient(mut self, gradient: Gradient) -> Self {
        self.gradient = Some(gradient);
        self
    }
    pub fn stroke(mut self, stroke: TextStroke) -> Self {
        self.stroke = Some(stroke);
        self
    }
    pub fn background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }
    pub fn font_size(mut self, px: f32) -> Self {
        self.font_size = Some(px);
        self
    }
    pub fn font_weight(mut self, weight: impl Into<FontWeight>) -> Self {
        self.font_weight = Some(weight.into());
        self
    }
    pub fn font_style(mut self, style: FontStyle) -> Self {
        self.font_style = Some(style);
        self
    }
    pub fn letter_spacing(mut self, px: f32) -> Self {
        self.letter_spacing = Some(px);
        self
    }
    pub fn word_spacing(mut self, px: f32) -> Self {
        self.word_spacing = Some(px);
        self
    }
    pub fn height(mut self, factor: f32) -> Self {
        self.height = Some(factor);
        self
    }
    pub fn decoration(mut self, decoration: TextDecoration) -> Self {
        self.decoration = Some(decoration);
        self
    }
    pub fn decoration_color(mut self, color: Color) -> Self {
        self.decoration_color = Some(color);
        self
    }
    pub fn decoration_style(mut self, style: TextDecorationStyle) -> Self {
        self.decoration_style = Some(style);
        self
    }
    pub fn decoration_thickness(mut self, factor: f32) -> Self {
        self.decoration_thickness = Some(factor);
        self
    }
    pub fn font_family(mut self, family: impl Into<String>) -> Self {
        self.font_family = Some(family.into());
        self
    }
    pub fn font_family_fallback<S: Into<String>>(mut self, families: impl IntoIterator<Item = S>) -> Self {
        self.font_family_fallback = families.into_iter().map(Into::into).collect();
        self
    }
    pub fn shadows(mut self, shadows: impl Into<Vec<TextShadow>>) -> Self {
        self.shadows = Some(shadows.into());
        self
    }
    pub fn font_features(mut self, features: impl Into<Vec<FontFeature>>) -> Self {
        self.font_features = Some(features.into());
        self
    }
    pub fn font_variations(mut self, variations: impl Into<Vec<FontVariation>>) -> Self {
        self.font_variations = Some(variations.into());
        self
    }

    /// `other` over this style: what it sets wins (Flutter `TextStyle.merge`). One that doesn't inherit replaces
    /// this style.
    pub fn merge(&self, other: &Self) -> Self {
        if !other.inherit {
            return other.clone();
        }
        // A family named by `other` brings its own fallbacks.
        let fallback = if other.font_family.is_some() || !other.font_family_fallback.is_empty() {
            &other.font_family_fallback
        } else {
            &self.font_family_fallback
        };
        Self {
            inherit: self.inherit,
            color: other.color.or(self.color),
            background_color: other.background_color.or(self.background_color),
            // A colour set later is the colour of the text, not one under this gradient.
            gradient: other.gradient.clone().or(self.gradient.clone().filter(|_| other.color.is_none())),
            stroke: other.stroke.or(self.stroke),
            font_size: other.font_size.or(self.font_size),
            font_weight: other.font_weight.or(self.font_weight),
            font_style: other.font_style.or(self.font_style),
            letter_spacing: other.letter_spacing.or(self.letter_spacing),
            word_spacing: other.word_spacing.or(self.word_spacing),
            height: other.height.or(self.height),
            decoration: other.decoration.or(self.decoration),
            decoration_color: other.decoration_color.or(self.decoration_color),
            decoration_style: other.decoration_style.or(self.decoration_style),
            decoration_thickness: other.decoration_thickness.or(self.decoration_thickness),
            font_family: other.font_family.clone().or_else(|| self.font_family.clone()),
            font_family_fallback: fallback.clone(),
            shadows: other.shadows.clone().or_else(|| self.shadows.clone()),
            font_features: other.font_features.clone().or_else(|| self.font_features.clone()),
            font_variations: other.font_variations.clone().or_else(|| self.font_variations.clone()),
        }
    }

    /// The family and its fallbacks as one list, first found wins; `None` when neither is set.
    pub fn families(&self) -> Option<String> {
        let all: Vec<String> = self
            .font_family
            .iter()
            .chain(&self.font_family_fallback)
            .map(|f| if f.contains(',') { f.clone() } else { format!("\"{f}\"") })
            .collect();
        match (all.len(), &self.font_family) {
            (0, _) => None,
            (1, Some(f)) => Some(f.clone()),
            _ => Some(all.join(", ")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_takes_what_the_other_sets() {
        let base = TextStyle::new().font_size(20.0).font_weight(FontWeight::BOLD).font_family("Lora");
        let m = base.merge(&TextStyle::new().font_size(12.0).decoration(TextDecoration::NONE));
        assert_eq!((m.font_size, m.font_weight), (Some(12.0), Some(FontWeight::W700)));
        assert_eq!((m.decoration, m.font_family.as_deref()), (Some(TextDecoration::NONE), Some("Lora")));
        let alone = TextStyle::new().inherit(false).font_size(9.0);
        assert_eq!(base.merge(&alone), alone);
    }

    #[test]
    fn families_are_a_list_in_order() {
        assert_eq!(TextStyle::new().families(), None);
        assert_eq!(TextStyle::new().font_family("Inter").families().as_deref(), Some("Inter"));
        let s = TextStyle::new().font_family("Nope").font_family_fallback(["Lora", "Inter"]);
        assert_eq!(s.families().as_deref(), Some("\"Nope\", \"Lora\", \"Inter\""));
    }

    #[test]
    fn decorations_combine() {
        let d = TextDecoration::combine(&[TextDecoration::UNDERLINE, TextDecoration::LINE_THROUGH]);
        assert_eq!((d.underline, d.overline, d.line_through), (true, false, true));
    }
}
