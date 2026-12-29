//! [`ButtonStyle`]: Flutter's, the one description of a button's look, with a value per state. Taken by
//! [`Button`](crate::Button), [`IconButton`](crate::IconButton) and [`Fab`](crate::Fab).

use pebbles_foundation::{Alignment, Color, EdgeInsets, Size};
use pebbles_render::{BorderRadius, BorderSide, BoxConstraints, BoxShadow, Cursor, TextStyle};

use crate::design::widget_state::{Prop, WidgetState, WidgetStateProperty, WidgetStates};
use crate::theme::mix;

/// The outline of a button (Flutter `OutlinedBorder`); its line is [`ButtonStyle::side`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OutlinedBorder {
    /// Flutter `RoundedRectangleBorder`.
    RoundedRectangle(BorderRadius),
    /// Half circles at the ends.
    Stadium,
    /// A circle in the middle of the button.
    Circle,
}

impl OutlinedBorder {
    /// Every corner alike.
    pub const fn rounded(radius: f64) -> Self {
        Self::RoundedRectangle(BorderRadius::circular(radius))
    }

    /// Its corners on a box of any size.
    pub(crate) const fn radius(self) -> BorderRadius {
        match self {
            Self::RoundedRectangle(r) => r,
            Self::Stadium | Self::Circle => BorderRadius::circular(999.0),
        }
    }
}

/// How a button looks (Flutter `ButtonStyle`). What isn't set stays as the button's variant, size and theme have it.
///
/// Give a plain value for every state, or a [`WidgetStateProperty`] for one that changes:
///
/// ```
/// use pebbles_foundation::{Color, EdgeInsets};
/// use pebbles_widgets::{ButtonStyle, OutlinedBorder, WidgetState, WidgetStateProperty, button};
/// let blue = Color::from_rgb8(37, 99, 235);
/// let style = ButtonStyle::new()
///     .background_color(WidgetStateProperty::all(blue).when(WidgetState::Disabled, Color::from_rgb8(203, 213, 225)))
///     .foreground_color(Color::WHITE)
///     .elevation(WidgetStateProperty::all(1.0).when(WidgetState::Hovered, 6.0))
///     .padding(EdgeInsets::symmetric(24.0, 14.0))
///     .shape(OutlinedBorder::Stadium);
/// let _ = button("Save").style(style);
/// ```
#[derive(Clone, Default)]
pub struct ButtonStyle {
    pub text_style: Prop<TextStyle>,
    pub background_color: Prop<Color>,
    /// The text's and the icons' colour.
    pub foreground_color: Prop<Color>,
    /// Drawn over the background while hovered, focused or pressed.
    pub overlay_color: Prop<Color>,
    pub shadow_color: Prop<Color>,
    /// 0 to 24, as Material's.
    pub elevation: Prop<f64>,
    pub padding: Prop<EdgeInsets>,
    pub minimum_size: Prop<Size>,
    /// Exactly this large; an infinite side stays free.
    pub fixed_size: Prop<Size>,
    pub maximum_size: Prop<Size>,
    /// The icons' colour when it isn't the text's.
    pub icon_color: Prop<Color>,
    pub icon_size: Prop<f64>,
    pub side: Prop<BorderSide>,
    pub shape: Prop<OutlinedBorder>,
    pub mouse_cursor: Prop<Cursor>,
    /// Where the label sits in a button larger than it.
    pub alignment: Option<Alignment>,
    /// Seconds a change of state takes.
    pub animation_duration: Option<f64>,
}

macro_rules! setters {
    ($($(#[$doc:meta])* $name:ident: $t:ty),* $(,)?) => {$(
        $(#[$doc])*
        pub fn $name(mut self, value: impl Into<WidgetStateProperty<$t>>) -> Self {
            self.$name = Some(value.into());
            self
        }
    )*};
}

impl ButtonStyle {
    pub fn new() -> Self {
        Self::default()
    }

    setters! {
        text_style: TextStyle,
        background_color: Color,
        foreground_color: Color,
        overlay_color: Color,
        shadow_color: Color,
        elevation: f64,
        padding: EdgeInsets,
        minimum_size: Size,
        fixed_size: Size,
        maximum_size: Size,
        icon_color: Color,
        icon_size: f64,
        side: BorderSide,
        shape: OutlinedBorder,
        mouse_cursor: Cursor,
    }
    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = Some(alignment);
        self
    }
    pub fn animation_duration(mut self, seconds: f64) -> Self {
        self.animation_duration = Some(seconds);
        self
    }

    /// This style, with `other` for what it leaves out (Flutter `ButtonStyle.merge`).
    pub fn merge(self, other: &Self) -> Self {
        macro_rules! or {
            ($($f:ident),*) => { Self { $($f: self.$f.or_else(|| other.$f.clone())),* } };
        }
        or!(
            text_style,
            background_color,
            foreground_color,
            overlay_color,
            shadow_color,
            elevation,
            padding,
            minimum_size,
            fixed_size,
            maximum_size,
            icon_color,
            icon_size,
            side,
            shape,
            mouse_cursor,
            alignment,
            animation_duration
        )
    }
}

/// Where a button is between its states: how far hovered and pressed (0 to 1, eased), and the ones that switch.
#[derive(Clone, Copy)]
pub(crate) struct Moment {
    pub hover: f64,
    pub press: f64,
    pub states: WidgetStates,
}

impl Moment {
    /// The states at rest, hovered, and pressed (which is hovered too).
    fn steps(&self) -> [WidgetStates; 3] {
        let rest = self.states;
        let hovered = rest.with(WidgetState::Hovered, true);
        [rest, hovered, hovered.with(WidgetState::Pressed, true)]
    }

    /// The states nearest to now, for what can't be mixed.
    fn nearest(&self) -> WidgetStates {
        let [rest, hovered, pressed] = self.steps();
        if self.press >= 0.5 {
            pressed
        } else if self.hover >= 0.5 {
            hovered
        } else {
            rest
        }
    }

    pub(crate) fn pick<T: Clone + 'static>(&self, p: &Prop<T>) -> Option<T> {
        p.as_ref().and_then(|p| p.resolve(self.nearest()))
    }

    /// The value now, mixed between the states it is moving through; `own` where a state sets none.
    pub(crate) fn mixed<T: Clone + 'static>(&self, p: &Prop<T>, own: T, mix: impl Fn(&T, &T, f64) -> T) -> T {
        let Some(p) = p else { return own };
        let [rest, hovered, pressed] = self.steps().map(|s| p.resolve(s).unwrap_or_else(|| own.clone()));
        mix(&mix(&rest, &hovered, self.hover), &pressed, self.press)
    }

    pub(crate) fn color(&self, p: &Prop<Color>, own: Color) -> Color {
        self.mixed(p, own, |a, b, t| mix_seen(*a, *b, t))
    }
}

/// `a` to `b`; a see-through one takes the other's hue, so nothing greys on the way.
fn mix_seen(a: Color, b: Color, t: f64) -> Color {
    let (x, y) = (
        if a.components[3] == 0.0 { b.with_alpha(0.0) } else { a },
        if b.components[3] == 0.0 { a.with_alpha(0.0) } else { b },
    );
    mix(x, y, t as f32)
}

/// `top` drawn over `under`.
pub(crate) fn over(top: Color, under: Color) -> Color {
    let ([tr, tg, tb, ta], [ur, ug, ub, ua]) = (top.components, under.components);
    let a = ta + ua * (1.0 - ta);
    if a <= 0.0 {
        return under;
    }
    let ch = |t: f32, u: f32| (t * ta + u * ua * (1.0 - ta)) / a;
    Color::new([ch(tr, ur), ch(tg, ug), ch(tb, ub), a])
}

impl ButtonStyle {
    /// Whether it says itself how a disabled button looks (else the button is dimmed as a whole).
    pub(crate) fn has_disabled_look(&self) -> bool {
        let off = WidgetStates::NONE.with(WidgetState::Disabled, true);
        [&self.background_color, &self.foreground_color]
            .into_iter()
            .flatten()
            .any(|p| p.resolve(off) != p.resolve(WidgetStates::NONE))
    }

    /// Whether the background changes with the states by itself, so the button's own hover and press shades stay out.
    fn shades_itself(&self, m: &Moment) -> bool {
        self.overlay_color.is_some()
            || self.background_color.as_ref().is_some_and(|p| {
                let [rest, hovered, pressed] = m.steps().map(|s| p.resolve(s));
                rest != hovered || rest != pressed
            })
    }

    /// The fill now. `own`: the button's without this style; `shade` gives a fill the button's own hover and press.
    pub(crate) fn fill(
        &self,
        m: &Moment,
        own: Option<Color>,
        shaded: Option<Color>,
        shade: impl Fn(Color) -> Option<Color>,
    ) -> Option<Color> {
        let base = self
            .background_color
            .is_some()
            .then(|| m.color(&self.background_color, own.unwrap_or(Color::TRANSPARENT)));
        if !self.shades_itself(m) {
            return match base {
                Some(c) if c.components[3] > 0.0 => shade(c),
                Some(_) | None => shaded,
            };
        }
        let under = base.or(own).unwrap_or(Color::TRANSPARENT);
        let top = m.color(&self.overlay_color, Color::TRANSPARENT);
        let c = over(top, under);
        (c.components[3] > 0.0).then_some(c)
    }

    /// The shadows of its elevation, `None` when it sets none.
    pub(crate) fn shadows(&self, m: &Moment) -> Option<Vec<BoxShadow>> {
        self.elevation.as_ref()?;
        let e = m.mixed(&self.elevation, 0.0, |a, b, t| a + (b - a) * t);
        let mut all = BoxShadow::elevation(e);
        if self.shadow_color.is_some() {
            let [r, g, b, a] = m.color(&self.shadow_color, Color::BLACK).components;
            for s in &mut all {
                s.color = Color::new([r, g, b, a * s.color.components[3]]);
            }
        }
        Some(all)
    }

    /// The sizes it asks for, over the button's own `min_height`; `None` when it asks for none.
    pub(crate) fn constraints(&self, m: &Moment, min_height: f64) -> Option<BoxConstraints> {
        let (min, fixed, max) =
            (m.pick(&self.minimum_size), m.pick(&self.fixed_size), m.pick(&self.maximum_size));
        if min.is_none() && fixed.is_none() && max.is_none() {
            return None;
        }
        let min = min.unwrap_or(Size::new(0.0, min_height));
        let max = max.unwrap_or(Size::new(f64::INFINITY, f64::INFINITY));
        let mut c = BoxConstraints {
            min_width: min.width.min(max.width),
            max_width: max.width,
            min_height: min.height.min(max.height),
            max_height: max.height,
        };
        if let Some(f) = fixed {
            // The least and the greatest size still hold (Flutter).
            if f.width.is_finite() {
                let w = f.width.clamp(c.min_width, c.max_width);
                (c.min_width, c.max_width) = (w, w);
            }
            if f.height.is_finite() {
                let h = f.height.clamp(c.min_height, c.max_height);
                (c.min_height, c.max_height) = (h, h);
            }
        }
        Some(c)
    }
}
