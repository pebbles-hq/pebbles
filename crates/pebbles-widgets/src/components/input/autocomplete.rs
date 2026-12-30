//! [`Autocomplete`] — a text field that suggests as you type (Flutter's `Autocomplete`). Any text is allowed; a suggestion is a shortcut.
//! (To choose one of a fixed list: [`combobox`](crate::combobox).)

use std::cell::Cell;
use std::rc::Rc;

use pebbles_foundation::MainAxisSize;

use super::input_decoration::InputDecoration;
use super::list_nav::{ListNav, list_nav};
use super::menu::{ActionRowProps, action_row};
use super::popover::{anchor_below, popover_surface};
use super::text_field::{TextField, text_field};
use crate::overlay::{hide_overlay, is_open as overlay_is_open, show_overlay_guarded};
use crate::widgets::{Container, SingleChildScrollView, column, position_probe};
use pebbles_core::widget::{AnyWidget, IntoWidget};
use pebbles_core::{Signal, component_props, create_signal, create_signal_with};

type Texts = Rc<dyn Fn(&str) -> Vec<String>>;
type Told = Rc<dyn Fn(&str)>;

/// A text field with suggestions below it.
#[derive(Clone)]
pub struct Autocomplete {
    suggest: Texts,
    value: Option<Signal<String>>,
    placeholder: String,
    width: f64,
    decoration: InputDecoration,
    on_changed: Option<Told>,
    on_selected: Option<Told>,
}

/// See [`Autocomplete`]. Suggests the options that contain what is typed, whatever the case; `.suggestions(…)` for a rule of your own.
///
/// ```ignore
/// autocomplete(["Lisbon", "London", "Lyon"]).placeholder("City").on_selected(move |city| go_to(city))
/// ```
pub fn autocomplete<I, S>(options: I) -> Autocomplete
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let options: Vec<String> = options.into_iter().map(Into::into).collect();
    Autocomplete {
        suggest: Rc::new(move |typed| {
            let typed = typed.trim().to_lowercase();
            if typed.is_empty() {
                return Vec::new();
            }
            options.iter().filter(|o| o.to_lowercase().contains(&typed)).cloned().collect()
        }),
        value: None,
        placeholder: String::new(),
        width: 240.0,
        decoration: InputDecoration::default(),
        on_changed: None,
        on_selected: None,
    }
}

impl Autocomplete {
    /// What to suggest for a text (Flutter's `optionsBuilder`).
    pub fn suggestions(mut self, f: impl Fn(&str) -> Vec<String> + 'static) -> Self {
        self.suggest = Rc::new(f);
        self
    }
    /// Keep the text in a signal of yours.
    pub fn bind(mut self, value: Signal<String>) -> Self {
        self.value = Some(value);
        self
    }
    pub fn placeholder(mut self, s: impl Into<String>) -> Self {
        self.placeholder = s.into();
        self
    }
    pub fn width(mut self, px: f64) -> Self {
        self.width = px;
        self
    }
    /// What surrounds the field: label, fill, lines, icons.
    pub fn decoration(mut self, decoration: InputDecoration) -> Self {
        self.decoration = decoration;
        self
    }
    /// Told every change of the text.
    pub fn on_changed(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.on_changed = Some(Rc::new(f));
        self
    }
    /// Told the suggestion that was taken.
    pub fn on_selected(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.on_selected = Some(Rc::new(f));
        self
    }
}

impl IntoWidget for Autocomplete {
    fn into_widget(self) -> AnyWidget {
        component_props(render_autocomplete, self).into_widget()
    }
}

const ROW: f64 = 34.0;

struct Suggestions {
    rows: Signal<Vec<String>>,
    nav: ListNav,
    width: f64,
    pick: Rc<dyn Fn(usize)>,
}

fn render_suggestions(p: &Suggestions) -> AnyWidget {
    let rows = p.rows.get();
    let active = p.nav.active();
    let inner = p.width - 8.0;
    let many = rows.len() > 6;
    let items: Vec<AnyWidget> = rows
        .into_iter()
        .enumerate()
        .map(|(i, label)| {
            let pick = p.pick.clone();
            action_row(ActionRowProps {
                label,
                icon: None,
                image: None,
                shortcut: None,
                leading_check: None,
                reserve_gutter: false,
                destructive: false,
                disabled: false,
                highlighted: active == Some(i),
                width: inner,
                on_select: Rc::new(move || pick(i)),
            })
        })
        .collect();
    let list = column(items).main_axis_size(MainAxisSize::Min);
    let list: AnyWidget = if many {
        Container::new()
            .height(6.0 * ROW)
            .child(SingleChildScrollView::vertical(list).scrollbar_thickness(6.0))
            .into_widget()
    } else {
        list.into_widget()
    };
    popover_surface(p.width, 4.0, list)
}

fn render_autocomplete(p: &Autocomplete) -> AnyWidget {
    let own = create_signal(String::new());
    let value = p.value.unwrap_or(own);
    let rows = create_signal(Vec::<String>::new());
    let nav = list_nav();
    let to_end = create_signal(false);
    let rect = create_signal_with(|| Rc::new(Cell::new(None::<(f64, f64, f64, f64)>))).peek();
    let width = p.width;

    let (told, chosen) = (p.on_changed.clone(), p.on_selected.clone());
    let pick: Rc<dyn Fn(usize)> = Rc::new(move |i| {
        let Some(text) = rows.peek().get(i).cloned() else { return };
        value.set(text.clone());
        to_end.set(true);
        hide_overlay();
        if let Some(f) = &told {
            f(&text);
        }
        if let Some(f) = &chosen {
            f(&text);
        }
    });

    let (suggest, told, open_at, by_mouse) =
        (p.suggest.clone(), p.on_changed.clone(), rect.clone(), pick.clone());
    let typed = move |text: &str| {
        let found = suggest(text);
        nav.set_active(None);
        // The same single text says nothing new.
        let found = if found.len() == 1 && found[0] == text { Vec::new() } else { found };
        let none = found.is_empty();
        let lines = found.len();
        rows.set(found);
        if none {
            if overlay_is_open() {
                hide_overlay();
            }
        } else if !overlay_is_open()
            && let Some((left, top, _, height)) = open_at.get()
        {
            let est = lines.min(6) as f64 * ROW + 16.0;
            let (left, top) = anchor_below(left, top, height, width, est);
            let list =
                component_props(render_suggestions, Suggestions { rows, nav, width, pick: by_mouse.clone() });
            show_overlay_guarded(list.into_widget(), left, top, width, est, move || rows.alive());
        }
        if let Some(f) = &told {
            f(text);
        }
    };

    let count = rows.get().len();
    let keys = nav.handler(count, move |i| pick(i), hide_overlay);
    let field: TextField = text_field()
        .placeholder(p.placeholder.clone())
        .width(width)
        .decoration(p.decoration.clone())
        .bind(value)
        .caret_to_end(to_end)
        .on_nav(move |k| overlay_is_open() && keys(k))
        .on_changed(typed);
    position_probe(move |o, s| rect.set(Some((o.x, o.y, s.width, s.height))), field).into_widget()
}
