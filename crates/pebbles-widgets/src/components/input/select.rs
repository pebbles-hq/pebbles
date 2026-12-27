//! [`Select`] — a dropdown picker. Clicking the trigger pops a menu into the
//! global overlay layer (so it escapes clipping and scrolling); picking an option
//! sets the value and dismisses. `on_changed` reports the chosen index + label.
//!
//! Options are [`SelectItem`]s — a label with an optional leading icon — so both
//! the trigger and the menu rows can carry icons (Flutter's `DropdownMenuEntry`
//! style). A bare `&str`/`String` converts to an icon-less item, so
//! `select(["A", "B"])` still works. Items can be grouped
//! ([`.group(..)`](SelectItem::group) / [`select_group`]) and individually
//! [disabled](SelectItem::disabled). The open menu is keyboard-navigable
//! (Up/Down move, Enter picks, Escape closes — the SI-4 list model).

use std::rc::Rc;

use super::input_decoration::{InputDecoration, input_states};
use pebbles_foundation::{Alignment, Color, MainAxisSize, Offset};
use pebbles_render::{
    Border, BorderRadius, BorderSide, BoxDecoration, BoxShadow, Cursor, IconData, IconKind, PointerEvent,
    SemanticsRole,
};

use super::list_nav::list_nav;
use crate::components::{BadgeVariant, badge, icon};
use crate::overlay::{hide_overlay, is_open as overlay_is_open, show_overlay_guarded, window_size};
use crate::theme::{mix, theme};
use crate::widgets::{
    Container, GestureDetector, SingleChildScrollView, column, expanded, gap_h, gap_w, row, semantics,
    spacer, text,
};
use pebbles_core::focus::create_focus;
use pebbles_core::keyboard::{KeyInput, Motion};
use pebbles_core::widget::{AnyWidget, IntoWidget};
use pebbles_core::{Signal, action_event, animated, component_props, create_signal, create_signal_with};
use std::cell::Cell;

type ChangedCb = Rc<dyn Fn(usize, &str)>;

// ---------------------------------------------------------------------------
// Options
// ---------------------------------------------------------------------------

/// One option in a [`Select`] — a label with an optional leading icon, an optional
/// group header, and an optional disabled state.
#[derive(Clone)]
pub struct SelectItem {
    label: String,
    icon: Option<IconData>,
    group: Option<String>,
    disabled: bool,
    tag: Option<String>,
}

/// Create a [`SelectItem`]. Chain [`icon`](SelectItem::icon) to add a glyph.
pub fn select_item(label: impl Into<String>) -> SelectItem {
    SelectItem { label: label.into(), icon: None, group: None, disabled: false, tag: None }
}

impl SelectItem {
    /// A leading icon, shown before the label in the menu — and in the trigger
    /// when this item is the selected one.
    pub fn icon(mut self, icon: impl Into<IconData>) -> Self {
        self.icon = Some(icon.into());
        self
    }
    /// Render a section header above this item (and the items after it, until the
    /// next group). [`select_group`] is the bulk form.
    pub fn group(mut self, label: impl Into<String>) -> Self {
        self.group = Some(label.into());
        self
    }
    /// A quiet tag ("Preview", "Soon") at the row's right edge; it keeps its full contrast on a disabled row.
    pub fn tag(mut self, label: impl Into<String>) -> Self {
        self.tag = Some(label.into());
        self
    }
    /// Dim the option and make it unpickable (muted row, not-allowed cursor, and
    /// keyboard navigation skips it).
    pub fn disabled(mut self, yes: bool) -> Self {
        self.disabled = yes;
        self
    }
}

/// A labelled group of options: builds `items` with the group header on the first
/// one, so `select(select_group("Fruits", [...]).into_iter().chain(…))` renders a
/// labelled section.
pub fn select_group<I>(label: impl Into<String>, items: I) -> Vec<SelectItem>
where
    I: IntoIterator<Item = SelectItem>,
{
    let label = label.into();
    let mut out: Vec<SelectItem> = items.into_iter().collect();
    if let Some(first) = out.first_mut() {
        first.group = Some(label);
    }
    out
}

impl From<String> for SelectItem {
    fn from(label: String) -> Self {
        SelectItem { label, icon: None, group: None, disabled: false, tag: None }
    }
}
impl From<&str> for SelectItem {
    fn from(label: &str) -> Self {
        SelectItem { label: label.to_string(), icon: None, group: None, disabled: false, tag: None }
    }
}

// ---------------------------------------------------------------------------
// Select
// ---------------------------------------------------------------------------

/// A dropdown select. Build with [`select`].
#[derive(Clone, Default)]
pub struct Select {
    options: Vec<SelectItem>,
    initial: Option<usize>,
    placeholder: String,
    width: f64,
    leading: Option<IconData>,
    trailing: Option<IconData>,
    clearable: bool,
    on_changed: Option<ChangedCb>,
    on_cleared: Option<Rc<dyn Fn()>>,
    decoration: InputDecoration,
    style: Option<crate::style::Style>,
    size: crate::theme::ControlSize,
    autofocus: bool,
    arrows_open: Option<bool>,
    on_focus_change: Option<Rc<dyn Fn(bool)>>,
}

/// Create a [`Select`] over `options` — any mix of `&str`/`String` (icon-less) and
/// [`select_item(..).icon(..)`](select_item).
pub fn select<I, S>(options: I) -> Select
where
    I: IntoIterator<Item = S>,
    S: Into<SelectItem>,
{
    Select {
        options: options.into_iter().map(Into::into).collect(),
        placeholder: "Select…".to_string(),
        width: 220.0,
        ..Default::default()
    }
}

impl Select {
    pub fn value(mut self, index: usize) -> Self {
        self.initial = Some(index);
        self
    }
    pub fn placeholder(mut self, s: impl Into<String>) -> Self {
        self.placeholder = s.into();
        self
    }
    pub fn width(mut self, w: f64) -> Self {
        self.width = w;
        self
    }
    /// A fixed leading icon on the trigger. When unset, the trigger shows the
    /// selected option's own icon (if it has one).
    pub fn leading(mut self, icon: impl Into<IconData>) -> Self {
        self.leading = Some(icon.into());
        self
    }
    /// Override the trigger's trailing indicator (defaults to a chevron).
    pub fn trailing(mut self, icon: impl Into<IconData>) -> Self {
        self.trailing = Some(icon.into());
        self
    }
    /// Show a ✕ in place of the chevron while a value is selected; clicking it
    /// resets to the placeholder and fires [`on_cleared`](Select::on_cleared).
    pub fn clearable(mut self, yes: bool) -> Self {
        self.clearable = yes;
        self
    }
    pub fn on_changed(mut self, f: impl Fn(usize, &str) + 'static) -> Self {
        self.on_changed = Some(Rc::new(f));
        self
    }
    /// Reports a clear-button click (only fires when [`clearable`](Select::clearable)).
    pub fn on_cleared(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cleared = Some(Rc::new(f));
        self
    }
    /// Merge a [`Style`](crate::Style) onto the trigger box (bg / border / radius …).
    /// The control size (shared [`ControlSize`](crate::theme::ControlSize) scale): the
    /// trigger is exactly as tall as a button of the same size.
    pub fn size(mut self, size: crate::theme::ControlSize) -> Self {
        self.size = size;
        self
    }
    /// What surrounds the field, as Flutter's [`InputDecoration`]: fill, line per state, room, icons, texts and
    /// their styles.
    pub fn decoration(mut self, decoration: InputDecoration) -> Self {
        self.decoration = decoration;
        self
    }
    pub fn style(mut self, s: crate::style::Style) -> Self {
        self.style = Some(s);
        self
    }
    /// Grab keyboard focus on mount (like `text_field(..).autofocus()`).
    pub fn autofocus(mut self) -> Self {
        self.autofocus = true;
        self
    }
    /// Fired with `true` / `false` when the trigger gains / loses keyboard focus.
    pub fn on_focus_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_focus_change = Some(Rc::new(f));
        self
    }
    /// Whether Up / Down open the list while it is closed (default `true`). With `false`
    /// only Enter / Space / a click open it, and a closed select leaves Up / Down to the
    /// app (row navigation in a form). An open list always keeps Up / Down.
    pub fn arrows_open(mut self, yes: bool) -> Self {
        self.arrows_open = Some(yes);
        self
    }
}

struct Props {
    options: Vec<SelectItem>,
    initial: Option<usize>,
    placeholder: String,
    width: f64,
    leading: Option<IconData>,
    trailing: Option<IconData>,
    clearable: bool,
    on_changed: Option<ChangedCb>,
    on_cleared: Option<Rc<dyn Fn()>>,
    decoration: InputDecoration,
    style: Option<crate::style::Style>,
    size: crate::theme::ControlSize,
    autofocus: bool,
    arrows_open: bool,
    on_focus_change: Option<Rc<dyn Fn(bool)>>,
}

impl IntoWidget for Select {
    fn into_widget(self) -> AnyWidget {
        component_props(
            render_select,
            Props {
                options: self.options,
                initial: self.initial,
                placeholder: self.placeholder,
                width: self.width,
                leading: self.leading,
                trailing: self.trailing,
                clearable: self.clearable,
                on_changed: self.on_changed,
                on_cleared: self.on_cleared,
                style: self.style,
                decoration: self.decoration,
                size: self.size,
                autofocus: self.autofocus,
                arrows_open: self.arrows_open.unwrap_or(true),
                on_focus_change: self.on_focus_change,
            },
        )
        .into_widget()
    }
}

/// Props for the open menu — a component so the keyboard highlight re-renders
/// reactively as the [`ListNav`] active row changes.
struct MenuProps {
    options: Rc<Vec<SelectItem>>,
    width: f64,
    selected: Signal<Option<usize>>,
    on_changed: Option<ChangedCb>,
    max_height: Option<f64>,
    nav: super::list_nav::ListNav,
}

/// The open menu: optional group headers, disabled rows (dimmed, unpickable),
/// and the active keyboard row highlighted.
fn render_select_menu(p: &MenuProps) -> AnyWidget {
    // The owning select was disposed (theme/window rebuild) before the overlay GC ran: draw nothing instead of reading its dead signals.
    if !p.nav.is_alive() || !p.selected.alive() {
        return Container::new().into_widget();
    }
    let c = theme().colors;
    let active = p.nav.active();
    // Row index for each option (None when disabled — not navigable).
    let mut row_of: Vec<Option<usize>> = vec![None; p.options.len()];
    {
        let mut row = 0usize;
        for (i, opt) in p.options.iter().enumerate() {
            if !opt.disabled {
                row_of[i] = Some(row);
                row += 1;
            }
        }
    }

    let mut items: Vec<AnyWidget> = Vec::new();
    for (i, opt) in p.options.iter().enumerate() {
        if let Some(group) = &opt.group {
            items.push(
                Container::new()
                    .padding(theme().pad(8.0, 6.0))
                    .alignment(Alignment::CENTER_LEFT)
                    .child(text(group.clone()).size(11.5).semibold().color(c.muted_foreground))
                    .into_widget(),
            );
        }
        let label = opt.label.clone();
        let oc = p.on_changed.clone();
        let selected = p.selected;
        let nav = p.nav;
        let is_sel = selected.peek() == Some(i);
        let pick: Rc<dyn Fn()> = Rc::new(move || {
            selected.set(Some(i));
            if let Some(cb) = &oc {
                cb(i, &label);
            }
            nav.set_active(None);
            hide_overlay();
        });
        items.push(menu_item(
            opt.label.clone(),
            opt.icon,
            is_sel,
            p.width - 8.0,
            opt.disabled,
            opt.tag.clone(),
            matches!((active, row_of[i]), (Some(a), Some(r)) if r == a),
            pick,
        ));
    }

    // `main_axis_min` so the popover shrink-wraps its rows instead of filling the
    // overlay to the window's bottom edge.
    let list = column(items).main_axis_size(MainAxisSize::Min);
    let body: AnyWidget = match p.max_height {
        Some(h) => Container::new()
            .height(h)
            .child(SingleChildScrollView::vertical(list).scrollbar_thickness(6.0))
            .into_widget(),
        None => list.into_widget(),
    };

    // Raised: a lighter surface and a deeper shadow in dark, where a shadow alone barely shows.
    let dark = theme().dark;
    let (surface, shadow) = (menu_surface(), if dark { 150 } else { 45 });
    let own = theme().m3().then(|| theme().surface(crate::design::look::Part::Menu, c.popover));
    let panel = Container::new()
        .width(p.width)
        .decoration(own.unwrap_or_else(|| {
            BoxDecoration::new()
                .color(surface)
                .border(Border::new(if dark { c.input } else { c.border }, theme().border_width))
                .radius(BorderRadius::all(theme().corner(crate::design::look::Part::Menu)))
                .shadow(BoxShadow::new(Color::from_rgba8(0, 0, 0, shadow), Offset::new(0.0, 8.0), 22.0, -4.0))
        }))
        .padding(theme().pad_all(4.0))
        .child(body);
    semantics(SemanticsRole::ListBox, "", panel).into_widget()
}

// ---------------------------------------------------------------------------
// Menu item — a hover-highlighting row (check gutter · optional icon · label).
// ---------------------------------------------------------------------------

/// The open list's surface: the popover colour, lifted a step in dark where a shadow alone barely raises it.
fn menu_surface() -> Color {
    let c = theme().colors;
    if theme().dark { mix(c.popover, Color::WHITE, 0.05) } else { c.popover }
}

struct MenuItemProps {
    label: String,
    icon: Option<IconData>,
    selected: bool,
    width: f64,
    disabled: bool,
    tag: Option<String>,
    active: bool,
    pick: Rc<dyn Fn()>,
}

#[allow(clippy::too_many_arguments)]
fn menu_item(
    label: String,
    icon: Option<IconData>,
    selected: bool,
    width: f64,
    disabled: bool,
    tag: Option<String>,
    active: bool,
    pick: Rc<dyn Fn()>,
) -> AnyWidget {
    component_props(
        render_menu_item,
        MenuItemProps { label, icon, selected, width, disabled, tag, active, pick },
    )
    .into_widget()
}

fn render_menu_item(p: &MenuItemProps) -> AnyWidget {
    let c = theme().colors;
    let hovered = create_signal(false);
    let highlighted = !p.disabled && (hovered.get() || p.active);
    let t = animated(if highlighted { 1.0 } else { 0.0 }, 0.1);
    // The current value keeps a soft accent tint; hover and the keyboard row deepen it toward the primary (the
    // theme's accent is too close to the dark surface to read as a row).
    let surface = menu_surface();
    let base = if p.selected { mix(surface, c.primary, 0.14) } else { surface };
    let bg = mix(base, c.primary, 0.14 * t as f32);
    let fg = if p.disabled {
        // Dimmer than an enabled label but still >= 3:1.
        mix(surface, c.muted_foreground, 0.75)
    } else {
        c.popover_foreground
    };

    // shadcn layout: a fixed left check gutter, an optional item icon, then label.
    let check: AnyWidget = if p.selected {
        icon(IconKind::Check).size(15.0).color(fg).into_widget()
    } else {
        gap_h(0.0).into_widget()
    };
    let mut kids: Vec<AnyWidget> =
        vec![Container::new().width(22.0).alignment(Alignment::CENTER_LEFT).child(check).into_widget()];
    if let Some(ic) = p.icon {
        kids.push(icon(ic).size(16.0).color(fg).into_widget());
        kids.push(gap_w(8.0).into_widget());
    }
    kids.push(text(p.label.clone()).size(14.0).color(fg).into_widget());
    if let Some(t) = &p.tag {
        kids.push(spacer().into_widget());
        kids.push(gap_w(12.0).into_widget());
        kids.push(badge(t.clone()).variant(BadgeVariant::Muted).into_widget());
    }

    let body = Container::new()
        .width(p.width)
        .decoration(
            BoxDecoration::new()
                .color(bg)
                .radius(BorderRadius::all(theme().corner(crate::design::look::Part::MenuRow))),
        )
        .padding(theme().pad(8.0, 7.0))
        .child(row(kids));

    let gesture = if p.disabled {
        GestureDetector::new(body).cursor(Cursor::NotAllowed)
    } else {
        let pick = p.pick.clone();
        GestureDetector::new(body)
            .cursor(crate::design::theme::action_cursor())
            .on_hover_enter(move || hovered.set(true))
            .on_hover_exit(move || hovered.set(false))
            .on_tap(move || pick())
    };
    // An option of the open list, with its tag as the value read after it.
    let mut option = semantics(SemanticsRole::ListBoxOption, p.label.clone(), gesture)
        .checked(p.selected)
        .disabled(p.disabled);
    if let Some(t) = &p.tag {
        option = option.value(t.clone());
    }
    option.into_widget()
}

fn render_select(p: &Props) -> AnyWidget {
    let c = theme().colors;
    let sm = p.size.metrics();
    let control_h = sm.height;
    let selected = create_signal(p.initial);
    let width = p.width;
    let options = Rc::new(p.options.clone());
    let on_changed = p.on_changed.clone();
    let node = create_focus();
    let nav = list_nav();
    // True while this select's menu is up: the trigger wears the accent border.
    let open = create_signal(false);

    // Keyboard model for the open menu: the enabled options in order; Enter picks
    // the active row, Escape dismisses.
    let enabled: Vec<usize> =
        options.iter().enumerate().filter(|(_, o)| !o.disabled).map(|(i, _)| i).collect();
    // The trigger's window-space rect (left, top, width, height), reported every paint
    // by a `position_probe` wrapping the trigger. Kept in a non-reactive `Rc<Cell>`
    // (the probe fires during paint — a signal write there would dirty the frame), so
    // keyboard-open can anchor the menu with no pointer event, even for a Tab-only user.
    let trigger_rect = create_signal_with(|| Rc::new(Cell::new(None::<(f64, f64, f64, f64)>))).peek();

    // Open the menu anchored to a trigger's window-space top-left (flip up when there
    // is no room below; shift horizontally to stay on-screen). Shared by the pointer
    // tap and the keyboard-open paths.
    let open_menu: Rc<dyn Fn(f64, f64)> = {
        let trigger_rect = trigger_rect.clone();
        let options = options.clone();
        let on_changed = on_changed.clone();
        let enabled = enabled.clone();
        Rc::new(move |trigger_left: f64, trigger_top: f64| {
            // Its own height when the decoration gives it another.
            let trigger_h = trigger_rect.get().map_or(control_h, |r| r.3);
            let (ww, wh) = window_size();
            let group_count = options.iter().filter(|o| o.group.is_some()).count();
            // A row is 14 px text + 2 x 7 padding (about 29); a group header about 26; the panel adds 4 + 4 padding and a border.
            let natural = options.len() as f64 * 29.0 + group_count as f64 * 27.0 + 10.0;
            let below = trigger_top + trigger_h + 6.0;
            // Up to what fits under the trigger (300..480): a list of a dozen rows shows whole instead of behind a scrollbar.
            let room = if wh > 0.0 { (wh - below - 12.0).clamp(300.0, 480.0) } else { 300.0 };
            let menu_h = natural.min(room);
            let scrolls = natural > menu_h + 0.5;
            let above = trigger_top - menu_h - 6.0;
            let top = if wh > 0.0 && below + menu_h > wh - 8.0 && above >= 8.0 { above } else { below };
            let left = if ww > 0.0 { trigger_left.min(ww - width - 8.0).max(8.0) } else { trigger_left };
            let menu = component_props(
                render_select_menu,
                MenuProps {
                    options: options.clone(),
                    width,
                    selected,
                    on_changed: on_changed.clone(),
                    max_height: scrolls.then_some(menu_h),
                    nav,
                },
            );
            // Guarded: tear the menu down if this select unmounts while open.
            show_overlay_guarded(menu.into_widget(), left, top, width, menu_h, move || selected.alive());
            // The keyboard row starts on the current value.
            nav.set_active(selected.peek().and_then(|s| enabled.iter().position(|&i| i == s)));
            open.set(true);
            crate::overlay::on_overlay_close(move || {
                if open.alive() {
                    open.set(false);
                }
            });
            node.request_focus();
        })
    };
    // Keyboard-open using the probe-reported trigger rect (top-left fallback only if a
    // frame hasn't painted yet — in practice the trigger is always on screen by then).
    let open_kbd: Rc<dyn Fn()> = {
        let open_menu = open_menu.clone();
        let trigger_rect = trigger_rect.clone();
        Rc::new(move || {
            let (l, t) = trigger_rect.get().map(|(l, t, _, _)| (l, t)).unwrap_or((8.0, 8.0));
            open_menu(l, t);
        })
    };

    // Enter/Space activates the trigger: open the menu when it is closed.
    node.register(
        {
            let open_kbd = open_kbd.clone();
            Rc::new(move || {
                if !overlay_is_open() {
                    open_kbd();
                }
            })
        },
        p.on_focus_change.clone(),
        p.autofocus,
    );
    {
        let pick_opt = {
            let options = options.clone();
            let on_changed = on_changed.clone();
            Rc::new(move |i: usize| {
                if let Some(opt) = options.get(i) {
                    selected.set(Some(i));
                    if let Some(cb) = &on_changed {
                        cb(i, &opt.label);
                    }
                }
                nav.set_active(None);
                hide_overlay();
            })
        };
        let pick_by_row: Rc<dyn Fn(usize)> = {
            let enabled = enabled.clone();
            let pick_opt = pick_opt.clone();
            Rc::new(move |row| {
                if let Some(&i) = enabled.get(row) {
                    pick_opt(i);
                }
            })
        };
        let handler = nav.handler(enabled.len(), move |row| pick_by_row(row), hide_overlay);
        // register_keys (NOT register_editor): while the menu is open the trigger routes
        // Up/Down/Enter/Escape to the list nav; while closed, Down/Up/Enter open it.
        // Every other key returns false so it falls through to shortcuts / Tab instead
        // of being swallowed (the register_editor bug that ate Ctrl+F/P/D while focused).
        let arrows_open = p.arrows_open;
        node.register_keys(Rc::new(move |k| {
            if overlay_is_open() {
                handler(k)
            } else {
                match k {
                    KeyInput::Move { motion: Motion::Down | Motion::Up, .. } if !arrows_open => false,
                    KeyInput::Move { motion: Motion::Down | Motion::Up, .. } | KeyInput::Enter => {
                        open_kbd();
                        true
                    }
                    _ => false,
                }
            }
        }));
    }

    // Trigger content: the selected option's label + icon (or the placeholder).
    let (label, sel_icon) = match selected.get() {
        Some(i) => {
            options.get(i).map(|o| (o.label.clone(), o.icon)).unwrap_or_else(|| (p.placeholder.clone(), None))
        }
        None => (p.placeholder.clone(), None),
    };
    let has_value = selected.get().is_some();
    let d = &p.decoration;
    let label = if has_value { label } else { d.hint_text.clone().unwrap_or(label) };
    let label_color = if has_value { c.foreground } else { c.placeholder() };
    let lead = d.prefix_icon.or(p.leading).or(sel_icon);
    // The border nudges toward the text colour while the pointer is over the trigger, as a text field's does.
    let hovered = create_signal(false);
    let states = input_states(hovered.get(), open.get(), d.error_text.is_some(), false);

    let mut trigger_kids: Vec<AnyWidget> = Vec::new();
    if let Some(li) = lead {
        let own = InputDecoration::icon_color(&d.prefix_icon_color, states, c.muted_foreground);
        trigger_kids.push(icon(li).size(sm.icon).color(own).into_widget());
        trigger_kids.push(gap_w(8.0).into_widget());
    }
    // The label takes the room the icons leave and ellipsizes, so the chevron stays inside.
    let mut shown = text(label.clone()).size(sm.font).color(label_color).ellipsis();
    if let Some(hint) = d.hint_style.as_ref().filter(|_| !has_value) {
        shown = shown.text_style(hint);
    }
    trigger_kids.push(expanded(shown).into_widget());
    trigger_kids.push(gap_w(6.0).into_widget());
    if p.clearable && has_value {
        let on_cleared = p.on_cleared.clone();
        trigger_kids.push(
            GestureDetector::new(
                icon(IconKind::Close).size((sm.icon - 1.0).max(8.0)).color(c.muted_foreground),
            )
            .cursor(crate::design::theme::action_cursor())
            .on_tap(move || {
                selected.set(None);
                nav.set_active(None);
                if let Some(f) = &on_cleared {
                    f();
                }
            })
            .into_widget(),
        );
    } else {
        let trail = d.suffix_icon.or(p.trailing).unwrap_or_else(|| IconKind::ChevronDown.into());
        let own = InputDecoration::icon_color(&d.suffix_icon_color, states, c.muted_foreground);
        trigger_kids.push(icon(trail).size(sm.icon).color(own).into_widget());
    }

    let line = if d.error_text.is_some() {
        c.destructive
    } else if open.get() {
        theme().active_line()
    } else {
        crate::design::theme::hover_border(hovered.get(), c.input, c.foreground)
    };
    let side = BorderSide::new(line, theme().border_width);
    let deco = crate::style::style()
        .background(c.input_background)
        .border(Border::all(side))
        .radius_all(theme().corner(crate::design::look::Part::Field))
        .merge(p.style.clone().unwrap_or_default())
        .decoration()
        .unwrap_or_default();
    let own_room = pebbles_foundation::EdgeInsets::symmetric(theme().field_room(&sm), 0.0);
    let trigger = d.around(
        row(trigger_kids).into_widget(),
        d.boxed(deco, None, side, side.width, states),
        own_room,
        control_h,
        Some(width),
    );

    let control = GestureDetector::new(trigger)
        .cursor(crate::design::theme::action_cursor())
        .on_hover_enter(move || hovered.set(true))
        .on_hover_exit(move || hovered.set(false))
        .on_tap(action_event(move |e: PointerEvent| {
            // Pointer open uses the live click rect (most precise); keyboard open uses
            // the probe-reported rect below.
            let trigger_left = e.global.x - e.position.x;
            let trigger_top = e.global.y - e.position.y;
            open_menu(trigger_left, trigger_top);
        }));

    // Accessibility: a combo box announcing its name + current value.
    let name = label.clone();
    let labelled = semantics(SemanticsRole::ComboBox, name.clone(), control)
        .value(if has_value { name } else { String::new() })
        .into_widget();
    // Report the trigger's window rect every paint so keyboard-open can anchor the menu.
    let sink = trigger_rect.clone();
    let probed =
        crate::widgets::position_probe(move |o, s| sink.set(Some((o.x, o.y, s.width, s.height))), labelled);
    d.with_texts(probed.into_widget())
}
