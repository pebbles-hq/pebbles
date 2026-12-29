//! A value per interaction state (Flutter `WidgetState`, `WidgetStateProperty`): what a button, a field or a toggle
//! looks like when it is hovered, pressed, focused, off…

use std::rc::Rc;

/// What a control can be, several at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WidgetState {
    Hovered,
    Focused,
    Pressed,
    Dragged,
    Selected,
    Disabled,
    Error,
}

/// The states a control is in now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct WidgetStates(u8);

impl WidgetStates {
    /// In none of them: at rest.
    pub const NONE: Self = Self(0);

    pub fn contains(self, state: WidgetState) -> bool {
        self.0 & (1 << state as u8) != 0
    }
    /// These states and `state`, when `on`.
    #[must_use]
    pub fn with(self, state: WidgetState, on: bool) -> Self {
        if on { Self(self.0 | (1 << state as u8)) } else { self }
    }
}

/// A setting of a widget that may differ per state; unset, the widget keeps its theme's.
pub(crate) type Prop<T> = Option<WidgetStateProperty<T>>;

/// What `p` says for `states`.
pub(crate) fn said<T: Clone + 'static>(p: &Prop<T>, states: WidgetStates) -> Option<T> {
    p.as_ref().and_then(|p| p.resolve(states))
}

/// A value that depends on the control's states. A plain value works wherever one is asked for: it is the same in
/// every state.
///
/// ```
/// use pebbles_widgets::{WidgetState, WidgetStateProperty, WidgetStates};
/// let elevation = WidgetStateProperty::all(1.0).when(WidgetState::Hovered, 4.0).when(WidgetState::Pressed, 0.0);
/// let hovered = WidgetStates::NONE.with(WidgetState::Hovered, true);
/// assert_eq!(elevation.resolve(WidgetStates::NONE), Some(1.0));
/// assert_eq!(elevation.resolve(hovered), Some(4.0));
/// assert_eq!(elevation.resolve(hovered.with(WidgetState::Pressed, true)), Some(0.0));
/// ```
pub struct WidgetStateProperty<T>(Values<T>);

enum Values<T> {
    Map { any: Option<T>, states: Vec<(WidgetState, T)> },
    With(Rc<dyn Fn(WidgetStates) -> Option<T>>),
}

impl<T: Clone> Clone for WidgetStateProperty<T> {
    fn clone(&self) -> Self {
        Self(match &self.0 {
            Values::Map { any, states } => Values::Map { any: any.clone(), states: states.clone() },
            Values::With(f) => Values::With(f.clone()),
        })
    }
}

impl<T: Clone + 'static> WidgetStateProperty<T> {
    /// The same in every state.
    pub fn all(value: T) -> Self {
        Self(Values::Map { any: Some(value), states: Vec::new() })
    }
    /// Nothing yet; add states with [`when`](Self::when). At rest the control keeps its own look.
    pub fn new() -> Self {
        Self(Values::Map { any: None, states: Vec::new() })
    }
    /// `value` in `state`. When several apply the one added last wins, so go from the weakest to the strongest:
    /// focused, hovered, pressed, disabled.
    #[must_use]
    pub fn when(self, state: WidgetState, value: T) -> Self {
        Self(match self.0 {
            Values::Map { any, mut states } => {
                states.push((state, value));
                Values::Map { any, states }
            }
            Values::With(f) => {
                Values::With(Rc::new(move |s| if s.contains(state) { Some(value.clone()) } else { f(s) }))
            }
        })
    }
    /// The value worked out from the states; `None` keeps the control's own.
    pub fn resolve_with(f: impl Fn(WidgetStates) -> Option<T> + 'static) -> Self {
        Self(Values::With(Rc::new(f)))
    }
    pub fn resolve(&self, states: WidgetStates) -> Option<T> {
        match &self.0 {
            Values::Map { any, states: own } => {
                own.iter().rev().find(|(s, _)| states.contains(*s)).map(|(_, v)| v).or(any.as_ref()).cloned()
            }
            Values::With(f) => f(states),
        }
    }
}

impl<T: Clone + 'static> Default for WidgetStateProperty<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone + 'static> From<T> for WidgetStateProperty<T> {
    fn from(value: T) -> Self {
        Self::all(value)
    }
}
