//! Ready-made dialogs in a window of their own: a question with an answer of any type, and on top of it the usual ones: a message, a
//! confirmation, a prompt, a choice, and progress.
//!
//! ```ignore
//! dialog_window::<Choice>("Save the changes to Report.md?")
//!     .text("They are lost when you don't.")
//!     .default_button("Save", || Choice::Save)
//!     .destructive_button("Don't save", || Choice::Discard)
//!     .cancel_button("Cancel")
//!     .open(|answer| match answer { Some(c) => .., None => .. });
//! ```
//!
//! On the desktop it is a [`window`](crate::window::window) that belongs to the one it is opened from and blocks it. In a browser it is
//! drawn in the page, on a phone it is a sheet ([`ShowIn`] to decide otherwise): the code stays the same. Everything in it can be
//! replaced: [`content`](DialogWindow::content) takes any widget, and a window that should look nothing like this is made with `window`
//! and [`answer`](crate::window::answer) directly.
//!
//! Enter presses the default button, Escape cancels, the buttons stand in the order of the system, and with
//! [`changed`](DialogWindow::changed) it asks before it throws something away.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use pebbles_core::reactive::{create_cleanup, create_signal};
use pebbles_core::widget::{AnyWidget, IntoWidget};
use pebbles_core::{Signal, component_props, create_shortcut, create_shortcut_if};
use pebbles_foundation::platform::Platform;
use pebbles_foundation::{CrossAxisAlignment, EdgeInsets, MainAxisAlignment, MainAxisSize, platform};
use pebbles_render::{BorderRadius, BorderSide, BoxDecoration, IconData, SemanticsRole, tabler};

use crate::components::{ButtonVariant, button, checkbox, icon, progress, text_field};
use crate::theme::theme;
use crate::widgets::{
    Container, GestureDetector, SingleChildScrollView, column, expanded, gap_h, gap_w, row, semantics, text,
};
use crate::window::{Blocks, ExitResponse, WindowId, WindowKind, close_window, window};

/// Where a [`DialogWindow`] is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShowIn {
    /// A window on the desktop, in the page of a browser, a sheet on a phone (and in a narrow browser).
    #[default]
    Auto,
    /// A window of its own, in a browser too.
    Window,
    /// In the window it is opened from, over its content.
    Page,
    /// A sheet from the bottom of the window it is opened from.
    Sheet,
}

impl ShowIn {
    /// What `Auto` stands for on `platform` in a window `width` wide.
    fn resolve(self, platform: Platform, width: f64) -> Self {
        match self {
            ShowIn::Auto if platform.is_mobile() || (platform.is_web() && width > 0.0 && width < 600.0) => {
                ShowIn::Sheet
            }
            ShowIn::Auto if platform.is_web() => ShowIn::Page,
            ShowIn::Auto => ShowIn::Window,
            other => other,
        }
    }
}

/// What a dialog is about: the picture beside its heading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogIcon {
    Info,
    Question,
    Success,
    Warning,
    Error,
}

impl DialogIcon {
    fn look(self) -> (IconData, pebbles_foundation::Color) {
        let c = theme().colors;
        match self {
            DialogIcon::Info => (tabler::INFO_CIRCLE, c.primary),
            DialogIcon::Question => (tabler::HELP_CIRCLE, c.primary),
            DialogIcon::Success => (tabler::CIRCLE_CHECK, c.success),
            DialogIcon::Warning => (tabler::ALERT_TRIANGLE, c.warning),
            DialogIcon::Error => (tabler::CIRCLE_X, c.destructive_text()),
        }
    }
}

/// What a button of a dialog is for. Decides its place, its look and its key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonRole {
    /// One of the answers.
    Normal,
    /// The answer that is meant: Enter gives it.
    Default,
    /// An answer that throws something away.
    Destructive,
    /// No answer: Escape and the window's close button do the same.
    Cancel,
}

/// Where the buttons stand, from left to right. Windows and KDE put the answer first and Cancel last; macOS and GNOME (and Material, and
/// the web) put the answer at the right end, macOS with Cancel beside it.
fn button_order(roles: &[ButtonRole], platform: Platform) -> Vec<usize> {
    let of = |r: ButtonRole| roles.iter().enumerate().filter(move |(_, x)| **x == r).map(|(i, _)| i);
    let rest = || {
        roles
            .iter()
            .enumerate()
            .filter(|(_, r)| matches!(r, ButtonRole::Normal | ButtonRole::Destructive))
            .map(|(i, _)| i)
    };
    let (yes, no) = (of(ButtonRole::Default), of(ButtonRole::Cancel));
    match platform {
        Platform::Windows => yes.chain(rest()).chain(no).collect(),
        Platform::MacOS | Platform::Ios => rest().chain(no).chain(yes).collect(),
        _ => no.chain(rest()).chain(yes).collect(),
    }
}

/// Hands a dialog its answer, from anything in it.
pub struct Done<T: 'static>(Rc<Run<T>>);

impl<T> Clone for Done<T> {
    fn clone(&self) -> Self {
        Done(self.0.clone())
    }
}

impl<T: 'static> Done<T> {
    /// Close the dialog with this answer.
    pub fn answer(&self, value: T) {
        *self.0.answer.borrow_mut() = Some(value);
        self.0.close();
    }
    /// Close it without one, as its Cancel button does: it asks first when something was changed.
    pub fn cancel(&self) {
        if self.0.may_go() {
            self.0.close();
        }
    }
}

#[derive(Clone, Copy)]
enum Place {
    Nowhere,
    Window(WindowId),
    Page(crate::dialog::DialogId),
    Sheet(crate::sheet::SheetId),
}

/// An open dialog.
struct Run<T> {
    place: Cell<Place>,
    answer: RefCell<Option<T>>,
    changed: Option<Rc<dyn Fn() -> bool>>,
    /// Must be answered: it can't be cancelled.
    must_answer: bool,
    /// It asks whether to throw the changes away. Belongs to its content.
    asking: Cell<Option<Signal<bool>>>,
}

impl<T> Run<T> {
    fn close(&self) {
        match self.place.replace(Place::Nowhere) {
            Place::Nowhere => {}
            Place::Window(id) => close_window(id),
            Place::Page(id) => crate::dialog::close_dialog(id),
            Place::Sheet(id) => crate::sheet::close_sheet(id),
        }
    }

    /// Whether it can close without an answer. If something would be lost, it asks in the dialog first.
    fn may_go(&self) -> bool {
        if self.must_answer {
            return false;
        }
        let Some(asking) = self.asking.get().filter(|a| a.alive()) else { return true };
        // It is asking already: then it is "no".
        if asking.peek() {
            asking.set(false);
            return false;
        }
        if self.changed.as_ref().is_some_and(|c| c()) {
            asking.set(true);
            return false;
        }
        true
    }
}

type Value<T> = Rc<dyn Fn() -> Option<T>>;

struct DialogButton<T> {
    label: String,
    role: ButtonRole,
    /// `None` cancels.
    value: Option<Value<T>>,
    enabled: Option<Rc<dyn Fn() -> bool>>,
}

/// A dialog to open: see [`dialog_window`].
pub struct DialogWindow<T: 'static> {
    heading: String,
    text: String,
    title: Option<String>,
    icon: Option<DialogIcon>,
    content: Option<Rc<dyn Fn(Done<T>) -> AnyWidget>>,
    buttons: Vec<DialogButton<T>>,
    width: f64,
    show: ShowIn,
    blocks: Blocks,
    changed: Option<Rc<dyn Fn() -> bool>>,
    discard: (String, String, String),
    must_answer: bool,
}

/// A dialog with this heading that is answered with a `T`. Add what it needs, then [`open`](DialogWindow::open) it.
pub fn dialog_window<T: 'static>(heading: impl Into<String>) -> DialogWindow<T> {
    DialogWindow {
        heading: heading.into(),
        text: String::new(),
        title: None,
        icon: None,
        content: None,
        buttons: Vec::new(),
        width: 440.0,
        show: ShowIn::Auto,
        blocks: Blocks::Owner,
        changed: None,
        discard: ("Discard the changes?".into(), "Keep editing".into(), "Discard".into()),
        must_answer: false,
    }
}

impl<T: 'static> DialogWindow<T> {
    /// What there is to know, under the heading.
    pub fn text(mut self, s: impl Into<String>) -> Self {
        self.text = s.into();
        self
    }
    /// What the title bar of the window says (default: the heading).
    pub fn title(mut self, s: impl Into<String>) -> Self {
        self.title = Some(s.into());
        self
    }
    pub fn icon(mut self, icon: DialogIcon) -> Self {
        self.icon = Some(icon);
        self
    }
    /// Any widget between the text and the buttons. `f` gets a [`Done`] to answer or cancel with, and runs as a component does: it can
    /// create signals and read them.
    pub fn content<W: IntoWidget>(mut self, f: impl Fn(Done<T>) -> W + 'static) -> Self {
        self.content = Some(Rc::new(move |d| f(d).into_widget()));
        self
    }
    fn add(mut self, label: String, role: ButtonRole, value: Option<Value<T>>) -> Self {
        self.buttons.push(DialogButton { label, role, value, enabled: None });
        self
    }
    /// One of the answers.
    pub fn button(self, label: impl Into<String>, value: impl Fn() -> T + 'static) -> Self {
        self.add(label.into(), ButtonRole::Normal, Some(Rc::new(move || Some(value()))))
    }
    /// The answer that is meant; Enter gives it too.
    pub fn default_button(self, label: impl Into<String>, value: impl Fn() -> T + 'static) -> Self {
        self.add(label.into(), ButtonRole::Default, Some(Rc::new(move || Some(value()))))
    }
    /// An answer that throws something away.
    pub fn destructive_button(self, label: impl Into<String>, value: impl Fn() -> T + 'static) -> Self {
        self.add(label.into(), ButtonRole::Destructive, Some(Rc::new(move || Some(value()))))
    }
    /// Closes it without an answer, as Escape does.
    pub fn cancel_button(self, label: impl Into<String>) -> Self {
        self.add(label.into(), ButtonRole::Cancel, None)
    }
    /// The button added last can only be pressed while `f` says so. What `f` reads is followed.
    pub fn enabled_when(mut self, f: impl Fn() -> bool + 'static) -> Self {
        if let Some(b) = self.buttons.last_mut() {
            b.enabled = Some(Rc::new(f));
        }
        self
    }
    /// How wide it is (default 440); the height follows from what is in it.
    pub fn width(mut self, width: f64) -> Self {
        self.width = width;
        self
    }
    pub fn show_in(mut self, show: ShowIn) -> Self {
        self.show = show;
        self
    }
    /// What can't be used while it is open (default: the window it belongs to). Only for a window of its own.
    pub fn blocks(mut self, blocks: Blocks) -> Self {
        self.blocks = blocks;
        self
    }
    /// Ask before it closes without an answer while `f` says that there is something to lose.
    pub fn changed(mut self, f: impl Fn() -> bool + 'static) -> Self {
        self.changed = Some(Rc::new(f));
        self
    }
    /// The words of that question: the question, the button that stays, the button that throws away.
    pub fn discard_words(
        mut self,
        ask: impl Into<String>,
        stay: impl Into<String>,
        discard: impl Into<String>,
    ) -> Self {
        self.discard = (ask.into(), stay.into(), discard.into());
        self
    }
    /// It can't be closed without an answer: no close button, and Escape does nothing.
    pub fn must_answer(mut self) -> Self {
        self.must_answer = true;
        self
    }

    /// Show it, and call `f` when it has closed: with the answer, or `None` without one. The [`Done`] closes it from outside.
    pub fn open(self, f: impl Fn(Option<T>) + 'static) -> Done<T> {
        let run = Rc::new(Run {
            place: Cell::new(Place::Nowhere),
            answer: RefCell::new(None),
            changed: self.changed.clone(),
            must_answer: self.must_answer,
            asking: Cell::new(None),
        });
        let closed = {
            let run = run.clone();
            move || {
                run.place.set(Place::Nowhere);
                // Not while it is borrowed: `f` may open the next dialog.
                let answer = run.answer.borrow_mut().take();
                f(answer);
            }
        };
        let (width, blocks, must) = (self.width, self.blocks, self.must_answer);
        let title = self.title.clone().unwrap_or_else(|| self.heading.clone());
        let show = self.show.resolve(platform::current(), crate::overlay::window_size().0);
        let body = component_props(dialog_body::<T>, Rc::new(Body { dialog: self, run: run.clone(), show }));
        let place = match show {
            ShowIn::Page => {
                let r = run.clone();
                let d = crate::dialog::dialog(body).title(title).width(width);
                Place::Page(
                    d.close_on_outside_click(false)
                        .on_dismiss_requested(move || r.may_go())
                        .on_close(closed)
                        .open(),
                )
            }
            ShowIn::Sheet => {
                let r = run.clone();
                let s = crate::sheet::sheet(body).side(crate::side::Side::Bottom).fit_content();
                Place::Sheet(
                    s.padding(EdgeInsets::ZERO)
                        .on_dismiss_requested(move || r.may_go())
                        .on_close(closed)
                        .open(),
                )
            }
            ShowIn::Auto | ShowIn::Window => {
                let r = run.clone();
                let w = window(body).title(title).kind(WindowKind::Dialog).blocks(blocks).resizable(false);
                let w = w.size(width.max(1.0) as u32, MOST).fit_content();
                let w = if must { w.buttons(crate::window::WindowButtons::NONE) } else { w };
                let w =
                    w.on_close_requested(
                        move || if r.may_go() { ExitResponse::Exit } else { ExitResponse::Cancel },
                    );
                Place::Window(w.on_close(closed).open())
            }
        };
        run.place.set(place);
        Done(run)
    }
}

/// How wide a dialog is at least, however little is in it.
const LEAST: f64 = 320.0;

/// How high a dialog gets before it scrolls.
const MOST: u32 = 720;

struct Body<T: 'static> {
    dialog: DialogWindow<T>,
    run: Rc<Run<T>>,
    show: ShowIn,
}

fn press<T: 'static>(run: &Rc<Run<T>>, b: &DialogButton<T>) {
    if b.enabled.as_ref().is_some_and(|e| !e()) {
        return;
    }
    match &b.value {
        Some(value) => {
            if let Some(v) = value() {
                Done(run.clone()).answer(v);
            }
        }
        None => Done(run.clone()).cancel(),
    }
}

/// What Enter and Escape do in a dialog.
struct Keys {
    enter: Rc<dyn Fn() -> bool>,
    escape: Rc<dyn Fn()>,
}

thread_local! {
    /// By the `Ui` the dialog is in.
    static KEYS: RefCell<HashMap<u32, Keys>> = RefCell::new(HashMap::new());
}

/// Enter in a field that does nothing with it itself: as in a form, it presses the default button.
pub(crate) fn enter() -> bool {
    let f = KEYS.with(|k| k.borrow().get(&pebbles_core::reactive::current_window()).map(|k| k.enter.clone()));
    f.is_some_and(|f| f())
}

/// Whether the current window has a dialog that Escape cancels.
pub(crate) fn takes_escape() -> bool {
    KEYS.with(|k| k.borrow().contains_key(&pebbles_core::reactive::current_window()))
}

pub(crate) fn escape() {
    let f =
        KEYS.with(|k| k.borrow().get(&pebbles_core::reactive::current_window()).map(|k| k.escape.clone()));
    if let Some(f) = f {
        f();
    }
}

fn dialog_body<T: 'static>(p: &Rc<Body<T>>) -> AnyWidget {
    let (d, run) = (&p.dialog, &p.run);
    let asking = create_signal(false);
    run.asking.set(Some(asking));
    let c = theme().colors;

    // The keys. A button that has the focus takes Enter itself, a field of one line hands it on (`enter`).
    let (q, r) = (p.clone(), run.clone());
    let enter: Rc<dyn Fn() -> bool> = Rc::new(move || {
        let default = q.dialog.buttons.iter().find(|b| b.role == ButtonRole::Default);
        let Some(b) = default.filter(|_| !asking.peek()) else { return false };
        press(&q.run, b);
        true
    });
    let keys = Keys { enter: enter.clone(), escape: Rc::new(move || Done(r.clone()).cancel()) };
    let here = pebbles_core::reactive::current_window();
    KEYS.with(|k| k.borrow_mut().insert(here, keys));
    create_cleanup(move || {
        KEYS.with(|k| k.borrow_mut().remove(&here));
    });
    create_shortcut_if("Enter", move || pebbles_core::focus::enter_is_free() && enter());

    let mut words = vec![
        text(d.heading.clone())
            .size(if theme().m3() { 22.0 } else { 16.0 })
            .weight(if theme().m3() { 400.0 } else { 600.0 })
            .color(c.foreground)
            .into_widget(),
    ];
    if !d.text.is_empty() {
        words.push(gap_h(6.0).into_widget());
        words.push(text(d.text.clone()).size(13.5).line_height(1.45).color(c.muted_foreground).into_widget());
    }
    let words =
        column(words).cross_axis_alignment(CrossAxisAlignment::Start).main_axis_size(MainAxisSize::Min);
    let head = match d.icon {
        Some(i) => {
            let (shape, color) = i.look();
            row(vec![
                icon(shape).size(28.0).color(color).into_widget(),
                gap_w(14.0).into_widget(),
                expanded(words).into_widget(),
            ])
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .into_widget()
        }
        None => words.into_widget(),
    };
    let mut kids = vec![head];
    if let Some(content) = &d.content {
        kids.push(gap_h(16.0).into_widget());
        kids.push(content(Done(run.clone())));
    }
    if !d.buttons.is_empty() {
        kids.push(gap_h(20.0).into_widget());
        kids.push(if asking.get() { discard_row(p, asking) } else { button_row(p) });
    }
    let content =
        column(kids).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min);
    // Short words don't make a sliver of it.
    let least = pebbles_render::BoxConstraints {
        min_width: LEAST.min(d.width),
        max_width: f64::INFINITY,
        min_height: 0.0,
        max_height: f64::INFINITY,
    };
    let inside = Container::new().padding(theme().pad(24.0, 20.0)).constraints(least).child(content);
    // In the page the surface around it says so already.
    if p.show != ShowIn::Page {
        semantics(SemanticsRole::Dialog, d.heading.clone(), inside).into_widget()
    } else {
        inside.into_widget()
    }
}

fn button_row<T: 'static>(p: &Rc<Body<T>>) -> AnyWidget {
    let buttons = &p.dialog.buttons;
    let roles: Vec<_> = buttons.iter().map(|b| b.role).collect();
    // Enter must not throw something away: without a default button Cancel has the focus.
    let first =
        [ButtonRole::Default, ButtonRole::Cancel, ButtonRole::Normal].into_iter().find(|r| roles.contains(r));
    let row_of = button_order(&roles, platform::current()).into_iter().map(|i| {
        let b = &buttons[i];
        let q = p.clone();
        let mut w = button(b.label.clone()).on_pressed(move || press(&q.run, &q.dialog.buttons[i]));
        w = w.disabled(b.enabled.as_ref().is_some_and(|e| !e()));
        w = look_of(w, b.role);
        if first == Some(b.role) { w.autofocus() } else { w }.into_widget()
    });
    line(row_of.collect())
}

fn look_of(b: crate::components::Button, role: ButtonRole) -> crate::components::Button {
    let c = theme().colors;
    // Material 3: buttons of text.
    if theme().m3() {
        let color = if role == ButtonRole::Destructive { c.destructive_text() } else { c.primary };
        return b.variant(ButtonVariant::Ghost).text_color(color).padding(EdgeInsets::symmetric(12.0, 0.0));
    }
    b.variant(match role {
        ButtonRole::Default => ButtonVariant::Primary,
        ButtonRole::Destructive => ButtonVariant::Destructive,
        ButtonRole::Normal | ButtonRole::Cancel => ButtonVariant::Outline,
    })
}

fn line(buttons: Vec<AnyWidget>) -> AnyWidget {
    crate::widgets::wrap(buttons)
        .spacing(8.0)
        .run_spacing(8.0)
        .alignment(pebbles_foundation::WrapAlignment::End)
        .into_widget()
}

/// In place of the buttons: whether to throw the changes away.
fn discard_row<T: 'static>(p: &Rc<Body<T>>, asking: Signal<bool>) -> AnyWidget {
    let (ask, stay, discard) = &p.dialog.discard;
    let run = p.run.clone();
    let stay =
        look_of(button(stay.clone()).on_pressed(move || asking.set(false)).autofocus(), ButtonRole::Cancel);
    let discard = look_of(button(discard.clone()).on_pressed(move || run.close()), ButtonRole::Destructive);
    let line = row(vec![
        expanded(semantics(SemanticsRole::Alert, ask.clone(), text(ask.clone()).size(13.5).weight(600.0)))
            .into_widget(),
        gap_w(12.0).into_widget(),
        stay.into_widget(),
        gap_w(8.0).into_widget(),
        discard.into_widget(),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Center);
    // The focus goes to it, and back to where it was afterwards.
    crate::widgets::focus_scope(line).into_widget()
}

// ---------------------------------------------------------------------------------------------------------------------------------------
// Message
// ---------------------------------------------------------------------------------------------------------------------------------------

/// Tell the user something: one button.
///
/// ```ignore
/// message_window("The report was sent").icon(DialogIcon::Success).open(|| ..);
/// ```
pub struct MessageWindow(DialogWindow<()>, String);

pub fn message_window(heading: impl Into<String>) -> MessageWindow {
    MessageWindow(dialog_window(heading).icon(DialogIcon::Info), "OK".into())
}

impl MessageWindow {
    pub fn text(self, s: impl Into<String>) -> Self {
        MessageWindow(self.0.text(s), self.1)
    }
    pub fn icon(self, icon: DialogIcon) -> Self {
        MessageWindow(self.0.icon(icon), self.1)
    }
    pub fn show_in(self, show: ShowIn) -> Self {
        MessageWindow(self.0.show_in(show), self.1)
    }
    /// What the button says (default "OK").
    pub fn ok(self, label: impl Into<String>) -> Self {
        MessageWindow(self.0, label.into())
    }
    pub fn open(self, f: impl Fn() + 'static) {
        self.0.default_button(self.1, || ()).open(move |_| f());
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------------
// Confirm
// ---------------------------------------------------------------------------------------------------------------------------------------

thread_local! {
    static ANSWERS: RefCell<BTreeMap<String, bool>> = const { RefCell::new(BTreeMap::new()) };
}

/// The answers of confirmations that aren't asked again, by their name: to save them with the app's settings.
pub fn remembered_answers() -> BTreeMap<String, bool> {
    ANSWERS.with(|a| a.borrow().clone())
}
/// Take over the answers that were saved.
pub fn set_remembered_answers(answers: BTreeMap<String, bool>) {
    ANSWERS.with(|a| *a.borrow_mut() = answers);
}
/// Ask this one again.
pub fn forget_remembered_answer(name: &str) {
    ANSWERS.with(|a| a.borrow_mut().remove(name));
}

/// Ask whether to do something.
///
/// ```ignore
/// confirm_window("Delete 3 files?").destructive("Delete").dont_ask_again("delete files").open(|yes| ..);
/// ```
pub struct ConfirmWindow {
    dialog: DialogWindow<bool>,
    yes: String,
    no: Option<String>,
    cancel: String,
    destructive: bool,
    remember: Option<(String, String)>,
}

pub fn confirm_window(heading: impl Into<String>) -> ConfirmWindow {
    ConfirmWindow {
        dialog: dialog_window(heading).icon(DialogIcon::Question),
        yes: "OK".into(),
        no: None,
        cancel: "Cancel".into(),
        destructive: false,
        remember: None,
    }
}

impl ConfirmWindow {
    pub fn text(mut self, s: impl Into<String>) -> Self {
        self.dialog = self.dialog.text(s);
        self
    }
    pub fn icon(mut self, icon: DialogIcon) -> Self {
        self.dialog = self.dialog.icon(icon);
        self
    }
    pub fn show_in(mut self, show: ShowIn) -> Self {
        self.dialog = self.dialog.show_in(show);
        self
    }
    /// What the button that does it says (default "OK"): best the thing itself, "Send", "Save".
    pub fn yes(mut self, label: impl Into<String>) -> Self {
        self.yes = label.into();
        self
    }
    /// It throws something away: the button says so, and Enter doesn't press it.
    pub fn destructive(mut self, label: impl Into<String>) -> Self {
        self.destructive = true;
        self.dialog = self.dialog.icon(DialogIcon::Warning);
        self.yes(label)
    }
    /// A button for "no" beside Cancel, which then is no answer at all.
    pub fn no(mut self, label: impl Into<String>) -> Self {
        self.no = Some(label.into());
        self
    }
    pub fn cancel(mut self, label: impl Into<String>) -> Self {
        self.cancel = label.into();
        self
    }
    /// A box to tick so that it isn't asked again. The answer is kept under `name` ([`remembered_answers`] to save it) and is given at
    /// once from then on. Cancel is never kept.
    pub fn dont_ask_again(self, name: impl Into<String>) -> Self {
        self.dont_ask_again_as(name, "Don't ask again")
    }
    pub fn dont_ask_again_as(mut self, name: impl Into<String>, label: impl Into<String>) -> Self {
        self.remember = Some((name.into(), label.into()));
        self
    }
    /// `f` gets the answer; `None` when it was cancelled.
    pub fn open(self, f: impl Fn(Option<bool>) + 'static) {
        let mut d = self.dialog;
        let ticked: Rc<Cell<bool>> = Rc::default();
        let name = self.remember;
        if let Some((name, label)) = &name {
            if let Some(answer) = ANSWERS.with(|a| a.borrow().get(name).copied()) {
                f(Some(answer));
                return;
            }
            let (ticked, label) = (ticked.clone(), label.clone());
            d = d.content(move |_| {
                let on = create_signal(false);
                let ticked = ticked.clone();
                checkbox(on.get()).label(label.clone()).on_changed(move |v| {
                    on.set(v);
                    ticked.set(v);
                })
            });
        }
        d = if self.destructive {
            d.destructive_button(self.yes, || true)
        } else {
            d.default_button(self.yes, || true)
        };
        if let Some(no) = self.no {
            d = d.button(no, || false);
        }
        d.cancel_button(self.cancel).open(move |answer| {
            if let (Some(a), Some((name, _)), true) = (answer, &name, ticked.get()) {
                ANSWERS.with(|m| m.borrow_mut().insert(name.clone(), a));
            }
            f(answer);
        });
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------------
// Prompt
// ---------------------------------------------------------------------------------------------------------------------------------------

type Check = Rc<dyn Fn(&str) -> Option<String>>;

/// Ask for a line of text.
///
/// ```ignore
/// prompt_window("Rename").value("Report.md").validate(|s| s.is_empty().then(|| "A name is needed".into())).open(|name| ..);
/// ```
pub struct PromptWindow {
    dialog: DialogWindow<String>,
    label: String,
    value: String,
    placeholder: String,
    password: bool,
    check: Option<Check>,
    ok: String,
    cancel: String,
}

pub fn prompt_window(heading: impl Into<String>) -> PromptWindow {
    PromptWindow {
        dialog: dialog_window(heading),
        label: String::new(),
        value: String::new(),
        placeholder: String::new(),
        password: false,
        check: None,
        ok: "OK".into(),
        cancel: "Cancel".into(),
    }
}

impl PromptWindow {
    pub fn text(mut self, s: impl Into<String>) -> Self {
        self.dialog = self.dialog.text(s);
        self
    }
    pub fn show_in(mut self, show: ShowIn) -> Self {
        self.dialog = self.dialog.show_in(show);
        self
    }
    /// Over the field.
    pub fn label(mut self, s: impl Into<String>) -> Self {
        self.label = s.into();
        self
    }
    /// What it begins with.
    pub fn value(mut self, s: impl Into<String>) -> Self {
        self.value = s.into();
        self
    }
    pub fn placeholder(mut self, s: impl Into<String>) -> Self {
        self.placeholder = s.into();
        self
    }
    /// Show dots instead of the letters.
    pub fn password(mut self) -> Self {
        self.password = true;
        self
    }
    /// What is wrong with a text; `None`: nothing. With something wrong OK can't be pressed, and it is said once the text was changed.
    pub fn validate(mut self, f: impl Fn(&str) -> Option<String> + 'static) -> Self {
        self.check = Some(Rc::new(f));
        self
    }
    pub fn ok(mut self, label: impl Into<String>) -> Self {
        self.ok = label.into();
        self
    }
    pub fn cancel(mut self, label: impl Into<String>) -> Self {
        self.cancel = label.into();
        self
    }
    /// `f` gets the text; `None` when it was cancelled.
    pub fn open(self, f: impl Fn(Option<String>) + 'static) {
        // The field's text belongs to the content, the button reads it.
        let typed: Rc<Cell<Option<Signal<String>>>> = Rc::default();
        let first = self.value;
        let wrong = {
            let check = self.check;
            move |s: &str| check.as_ref().and_then(|c| c(s))
        };
        let (t, w, v) = (typed.clone(), wrong.clone(), first.clone());
        let (label, placeholder, password) = (self.label, self.placeholder, self.password);
        let d = self.dialog.content(move |_| {
            let s = create_signal(v.clone());
            t.set(Some(s));
            let mut field = text_field().bind(s).autofocus().placeholder(placeholder.clone());
            if !label.is_empty() {
                field = field.label(label.clone());
            }
            if password {
                field = field.password();
            }
            let now = s.get();
            field.error_opt(if now == v { None } else { w(&now) })
        });
        let now = {
            let typed = typed.clone();
            move || typed.get().map_or_else(|| first.clone(), |s| s.get())
        };
        d.default_button(self.ok, move || typed.get().map(|s| s.peek()).unwrap_or_default())
            .enabled_when(move || wrong(&now()).is_none())
            .cancel_button(self.cancel)
            .open(f);
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------------
// Choice
// ---------------------------------------------------------------------------------------------------------------------------------------

/// Let the user take one of a list.
///
/// ```ignore
/// choice_window("Open with", ["Editor", "Browser"]).open(|which| ..);
/// ```
pub struct ChoiceWindow {
    dialog: DialogWindow<usize>,
    options: Vec<String>,
    chosen: usize,
    ok: String,
    cancel: String,
}

pub fn choice_window<S: Into<String>>(
    heading: impl Into<String>,
    options: impl IntoIterator<Item = S>,
) -> ChoiceWindow {
    ChoiceWindow {
        dialog: dialog_window(heading),
        options: options.into_iter().map(Into::into).collect(),
        chosen: 0,
        ok: "OK".into(),
        cancel: "Cancel".into(),
    }
}

impl ChoiceWindow {
    pub fn text(mut self, s: impl Into<String>) -> Self {
        self.dialog = self.dialog.text(s);
        self
    }
    pub fn show_in(mut self, show: ShowIn) -> Self {
        self.dialog = self.dialog.show_in(show);
        self
    }
    /// Which one is chosen at first (default: the first).
    pub fn chosen(mut self, i: usize) -> Self {
        self.chosen = i;
        self
    }
    pub fn ok(mut self, label: impl Into<String>) -> Self {
        self.ok = label.into();
        self
    }
    pub fn cancel(mut self, label: impl Into<String>) -> Self {
        self.cancel = label.into();
        self
    }
    /// `f` gets which one it is; `None` when it was cancelled.
    pub fn open(self, f: impl Fn(Option<usize>) + 'static) {
        let options = Rc::new(self.options);
        let last = options.len().saturating_sub(1);
        let now = Rc::new(Cell::new(self.chosen.min(last)));
        let (o, n) = (options.clone(), now.clone());
        self.dialog
            .content(move |done| choice_list(&o, &n, &done))
            .default_button(self.ok, move || now.get())
            .enabled_when(move || !options.is_empty())
            .cancel_button(self.cancel)
            .open(f);
    }
}

fn choice_list(options: &Rc<Vec<String>>, now: &Rc<Cell<usize>>, done: &Done<usize>) -> AnyWidget {
    let chosen = create_signal(now.get());
    let c = theme().colors;
    let choose = {
        let now = now.clone();
        move |i: usize| {
            now.set(i);
            chosen.set(i);
        }
    };
    let last = options.len().saturating_sub(1);
    let step = |key: &'static str, to: Rc<dyn Fn(usize) -> usize>| {
        let choose = choose.clone();
        create_shortcut(key, move || choose(to(chosen.peek())));
    };
    step("Up", Rc::new(|i| i.saturating_sub(1)));
    step("Down", Rc::new(move |i| (i + 1).min(last)));
    step("Home", Rc::new(|_| 0));
    step("End", Rc::new(move |_| last));
    let rows = options.iter().enumerate().map(|(i, name)| {
        let on = chosen.get() == i;
        let look = BoxDecoration::new().radius(BorderRadius::all(theme().radius));
        let look = if on { look.color(c.accent) } else { look };
        let line = text(name.clone()).size(13.5).color(if on { c.accent_foreground } else { c.foreground });
        let (one, two, done) = (choose.clone(), choose.clone(), done.clone());
        let row = Container::new().padding(theme().pad(10.0, 7.0)).decoration(look).child(line);
        let row = GestureDetector::new(row).on_tap(move || one(i)).on_double_tap(move || {
            two(i);
            done.answer(i);
        });
        semantics(SemanticsRole::ListBoxOption, name.clone(), row).checked(on).into_widget()
    });
    let list = column(rows.collect::<Vec<_>>())
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .main_axis_size(MainAxisSize::Min)
        .main_axis_alignment(MainAxisAlignment::Start);
    let edge = pebbles_render::Border::all(BorderSide::new(c.border, 1.0));
    let around = BoxDecoration::new().border(edge).radius(BorderRadius::all(theme().radius + 3.0));
    let list = Container::new().padding(EdgeInsets::all(4.0)).decoration(around).child(list);
    // A long list scrolls by itself, so that the buttons stay in sight.
    let list = if options.len() > 9 {
        Container::new().height(320.0).child(SingleChildScrollView::vertical(list)).into_widget()
    } else {
        list.into_widget()
    };
    semantics(SemanticsRole::ListBox, "", list).into_widget()
}

// ---------------------------------------------------------------------------------------------------------------------------------------
// Progress
// ---------------------------------------------------------------------------------------------------------------------------------------

/// Show how far something is, while nothing else can be done.
///
/// ```ignore
/// let p = progress_window("Copying").on_cancel(|| ..).open();
/// p.set(0.4);
/// p.say("Report.md");
/// p.close();
/// ```
pub struct ProgressWindow {
    dialog: DialogWindow<()>,
    cancel: String,
    on_cancel: Option<Rc<dyn Fn()>>,
}

pub fn progress_window(heading: impl Into<String>) -> ProgressWindow {
    ProgressWindow { dialog: dialog_window(heading), cancel: "Cancel".into(), on_cancel: None }
}

impl ProgressWindow {
    pub fn text(mut self, s: impl Into<String>) -> Self {
        self.dialog = self.dialog.text(s);
        self
    }
    pub fn show_in(mut self, show: ShowIn) -> Self {
        self.dialog = self.dialog.show_in(show);
        self
    }
    /// It can be stopped: with a button, and by closing it. Without this it stays until it is closed by the program.
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }
    pub fn cancel(mut self, label: impl Into<String>) -> Self {
        self.cancel = label.into();
        self
    }
    pub fn open(self) -> ProgressHandle {
        let state: Rc<ProgressState> = Rc::default();
        let (s, width) = (state.clone(), self.dialog.width - 48.0 * theme().density);
        let mut d = self.dialog.content(move |_| {
            let turn = create_signal(0u32);
            s.turn.set(Some(turn));
            let _ = turn.get();
            let bar = match s.value.get() {
                Some(v) => progress(v, width),
                None => progress(0.0, width).indeterminate(),
            };
            let mut kids = vec![bar.into_widget()];
            let say = s.say.borrow().clone();
            if !say.is_empty() {
                kids.push(gap_h(8.0).into_widget());
                let grey = theme().colors.muted_foreground;
                kids.push(text(say).size(12.5).color(grey).max_lines(1).into_widget());
            }
            column(kids).cross_axis_alignment(CrossAxisAlignment::Start).main_axis_size(MainAxisSize::Min)
        });
        d = if self.on_cancel.is_some() { d.cancel_button(self.cancel) } else { d.must_answer() };
        let on_cancel = self.on_cancel;
        let done = d.open(move |finished| {
            if let (None, Some(f)) = (finished, &on_cancel) {
                f();
            }
        });
        ProgressHandle { state, done }
    }
}

#[derive(Default)]
struct ProgressState {
    value: Cell<Option<f64>>,
    say: RefCell<String>,
    turn: Cell<Option<Signal<u32>>>,
}

/// An open [`ProgressWindow`]. Nothing happens to one that was closed.
#[derive(Clone)]
pub struct ProgressHandle {
    state: Rc<ProgressState>,
    done: Done<()>,
}

impl ProgressHandle {
    fn changed(&self) {
        if let Some(t) = self.state.turn.get().filter(|t| t.alive()) {
            t.update(|n| *n = n.wrapping_add(1));
        }
    }
    /// How far it is, from 0 to 1. Until the first time the bar only shows that something is going on.
    pub fn set(&self, value: f64) {
        if self.state.value.replace(Some(value)) != Some(value) {
            self.changed();
        }
    }
    /// What it is at, under the bar.
    pub fn say(&self, s: impl Into<String>) {
        let s = s.into();
        if *self.state.say.borrow() != s {
            *self.state.say.borrow_mut() = s;
            self.changed();
        }
    }
    /// It is finished. `on_cancel` isn't called.
    pub fn close(&self) {
        self.done.answer(());
    }
}

#[cfg(test)]
mod tests {
    use super::ButtonRole::{Cancel, Default, Destructive, Normal};
    use super::*;

    #[test]
    fn the_buttons_stand_as_the_system_has_them() {
        // Save, Don't save, Cancel.
        let roles = [Default, Destructive, Cancel];
        assert_eq!(button_order(&roles, Platform::Windows), [0, 1, 2]);
        assert_eq!(button_order(&roles, Platform::MacOS), [1, 2, 0]);
        assert_eq!(button_order(&roles, Platform::Linux), [2, 1, 0]);
        assert_eq!(button_order(&[Cancel, Normal, Normal, Default], Platform::Windows), [3, 1, 2, 0]);
        assert_eq!(button_order(&[], Platform::Web), Vec::<usize>::new());
    }

    #[test]
    fn a_window_on_the_desktop_the_page_on_the_web_a_sheet_on_a_phone() {
        let at = |p, w| ShowIn::Auto.resolve(p, w);
        assert_eq!(at(Platform::Linux, 300.0), ShowIn::Window);
        assert_eq!((at(Platform::Web, 1200.0), at(Platform::Web, 390.0)), (ShowIn::Page, ShowIn::Sheet));
        assert_eq!(at(Platform::Android, 1200.0), ShowIn::Sheet);
        assert_eq!(ShowIn::Window.resolve(Platform::Web, 390.0), ShowIn::Window);
    }
}
