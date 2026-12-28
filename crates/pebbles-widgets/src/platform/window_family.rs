//! What ties windows to each other: a window belongs to the one it was opened from (its **owner**), can **block** it until it is closed,
//! is **placed** over it, takes the **size of its content**, and hands an **answer** back.
//!
//! ```ignore
//! window(save_question())
//!     .title("Save changes?")
//!     .kind(WindowKind::Dialog)            // over its owner, no entry of its own in the taskbar
//!     .blocks(Blocks::Owner)
//!     .fit_content()
//!     .open_for(|choice: Option<Choice>| …);  // None: closed without one
//! // in the content, on a button:
//! answer(Choice::Save);
//! ```
//!
//! None of it says what a window looks like: the content, the frame and the title bar are the app's.

use std::any::Any;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use pebbles_foundation::{Rect, Size};

use super::window::{MAIN_WINDOW, WindowBounds, WindowId, close_window, window_bounds};

/// What a window keeps from being used while it is open. A press on a blocked window brings the blocking one to the front.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Blocks {
    /// Nothing: a window beside the others (an inspector, a second document).
    #[default]
    Nothing,
    /// The window it belongs to, until it is closed (a dialog).
    Owner,
    /// Every other window of the app, but the ones that belong to it.
    App,
}

/// What a window is to the system: how it is framed, listed and stacked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WindowKind {
    #[default]
    Normal,
    /// Belongs to its owner: over it, only a close button, no entry of its own in the taskbar.
    Dialog,
    /// A palette: as a dialog, with the small frame of a tool window where the system has one.
    Tool,
}

/// The buttons in the system's title bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowButtons {
    pub minimize: bool,
    pub maximize: bool,
    pub close: bool,
}

impl WindowButtons {
    pub const ALL: Self = WindowButtons { minimize: true, maximize: true, close: true };
    pub const CLOSE: Self = WindowButtons { minimize: false, maximize: false, close: true };
    pub const NONE: Self = WindowButtons { minimize: false, maximize: false, close: false };
}

/// Where a window opens. It is always wholly on a screen, if it fits on one. (On Wayland the compositor decides; it puts a window that
/// has an owner over it.)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Placement {
    /// Where the system puts it.
    #[default]
    System,
    /// In the middle of its owner.
    OverOwner,
    /// In the middle of the screen its owner is on.
    MiddleOfScreen,
    /// The top left corner, in logical pixels of the desktop.
    At(i32, i32),
    /// Below this rectangle of its owner (a button's, from `use_bounds`), or above it where there is no room.
    Beside(Rect),
}

/// How a window is tied to the others.
struct Member {
    owner: Option<WindowId>,
    blocks: Blocks,
    /// Under which name its place is kept when it closes.
    remember: Option<String>,
}

/// A content size, and whether the window has it.
type Fit = ((u32, u32), bool);

thread_local! {
    static FAMILY: RefCell<BTreeMap<WindowId, Member>> = const { RefCell::new(BTreeMap::new()) };
    /// The window each `Ui` is in (by `Ui::window_id`); the main one isn't listed.
    static OF_UI: RefCell<HashMap<u32, WindowId>> = RefCell::new(HashMap::new());
    static ANSWERS: RefCell<HashMap<WindowId, Box<dyn Any>>> = RefCell::new(HashMap::new());
    static PLACES: RefCell<BTreeMap<String, WindowBounds>> = const { RefCell::new(BTreeMap::new()) };
    /// What the content of a window that fits it wants, and whether the window is there to take it.
    static FITS: RefCell<HashMap<WindowId, Fit>> = RefCell::new(HashMap::new());
}

/// The window this code runs in: in an event handler and while a component renders. [`MAIN_WINDOW`] in the main one.
pub fn this_window() -> WindowId {
    let ui = pebbles_core::reactive::current_window();
    OF_UI.with(|m| m.borrow().get(&ui).copied()).unwrap_or(MAIN_WINDOW)
}

/// Shell (and tests): the window `id` shows the `Ui` with this `Ui::window_id`.
pub fn set_window_ui(id: WindowId, ui: u32) {
    OF_UI.with(|m| m.borrow_mut().insert(ui, id));
}

/// The window `id` belongs to.
pub fn window_owner(id: WindowId) -> Option<WindowId> {
    FAMILY.with(|f| f.borrow().get(&id).and_then(|m| m.owner))
}

/// The open windows that belong to `id`, oldest first. They close with it.
pub fn owned_windows(id: WindowId) -> Vec<WindowId> {
    FAMILY.with(|f| f.borrow().iter().filter(|(_, m)| m.owner == Some(id)).map(|(w, _)| *w).collect())
}

/// Whether `id` is `of` or belongs to it, directly or through others.
fn belongs_to(family: &BTreeMap<WindowId, Member>, id: WindowId, of: WindowId) -> bool {
    let mut at = Some(id);
    // An owner is older than what it owns, so this ends.
    while let Some(w) = at {
        if w == of {
            return true;
        }
        at = family.get(&w).and_then(|m| m.owner);
    }
    false
}

/// The window that has to be closed first before `id` can be used, or `None`: it can be used now. When that one is blocked as well (a
/// dialog of a dialog), the one at the end of the line.
pub fn blocked_by(id: WindowId) -> Option<WindowId> {
    FAMILY.with(|f| {
        let f = f.borrow();
        let blocks = |by: WindowId, m: &Member, at: WindowId| {
            by != at
                && match m.blocks {
                    Blocks::Nothing => false,
                    Blocks::Owner => m.owner == Some(at),
                    // Of two that block the app the newer one counts.
                    Blocks::App => {
                        !belongs_to(&f, at, by)
                            && (at < by || f.get(&at).is_none_or(|a| a.blocks != Blocks::App))
                    }
                }
        };
        let mut last = None;
        let mut at = id;
        for _ in 0..f.len() {
            let Some((by, _)) = f.iter().rev().find(|(by, m)| blocks(**by, m, at)) else { break };
            last = Some(*by);
            at = *by;
        }
        last
    })
}

/// Close the window this runs in and hand `value` to whoever opened it with [`Window::open_for`](super::window::Window::open_for). It
/// closes at once, without `on_close_requested`.
pub fn answer<T: 'static>(value: T) {
    let id = this_window();
    if id == MAIN_WINDOW {
        pebbles_core::log::warn(
            pebbles_core::log::Cat::General,
            "answer() in the main window: nobody opened it for an answer".to_string(),
        );
        return;
    }
    ANSWERS.with(|a| a.borrow_mut().insert(id, Box::new(value)));
    close_window(id);
}

/// The answer given in `id`, if it is a `T`.
pub(super) fn take_answer<T: 'static>(id: WindowId) -> Option<T> {
    let value = ANSWERS.with(|a| a.borrow_mut().remove(&id))?;
    match value.downcast::<T>() {
        Ok(v) => Some(*v),
        Err(_) => {
            pebbles_core::log::warn(
                pebbles_core::log::Cat::General,
                format!(
                    "the answer of window {id} is not the {} that was asked for",
                    std::any::type_name::<T>()
                ),
            );
            None
        }
    }
}

/// A window opens with these ties.
pub(super) fn join(id: WindowId, owner: Option<WindowId>, blocks: Blocks, remember: Option<String>) {
    FAMILY.with(|f| f.borrow_mut().insert(id, Member { owner, blocks, remember }));
}

/// A window is gone.
pub(super) fn leave(id: WindowId) {
    let member = FAMILY.with(|f| f.borrow_mut().remove(&id));
    if let Some(name) = member.and_then(|m| m.remember)
        && let Some(at) = window_bounds(id)
    {
        PLACES.with(|p| p.borrow_mut().insert(name, at));
    }
    OF_UI.with(|m| m.borrow_mut().retain(|_, w| *w != id));
    ANSWERS.with(|a| a.borrow_mut().remove(&id));
    FITS.with(|f| f.borrow_mut().remove(&id));
}

/// The places of the windows opened with [`remember`](super::window::Window::remember), by their names: save them when the app quits, and
/// hand them to [`set_remembered_windows`] when it starts.
pub fn remembered_windows() -> BTreeMap<String, WindowBounds> {
    PLACES.with(|p| p.borrow().clone())
}

/// The places [`remembered_windows`] gave the last time.
pub fn set_remembered_windows(places: BTreeMap<String, WindowBounds>) {
    PLACES.with(|p| *p.borrow_mut() = places);
}

pub(super) fn remembered(name: &str) -> Option<WindowBounds> {
    PLACES.with(|p| p.borrow().get(name).copied())
}

/// The top left corner for a window of `size`, all in logical pixels of the desktop. `None`: the system's choice.
pub fn place_window(
    placement: Placement,
    owner: Option<Rect>,
    screens: &[Rect],
    size: Size,
) -> Option<(i32, i32)> {
    let common = |a: Rect, b: Rect| {
        (a.x1.min(b.x1) - a.x0.max(b.x0)).max(0.0) * (a.y1.min(b.y1) - a.y0.max(b.y0)).max(0.0)
    };
    // The screen that shows most of `r`, else the first.
    let screen_of = |r: Rect| {
        let most = |a: &&Rect, b: &&Rect| common(**a, r).total_cmp(&common(**b, r));
        screens
            .iter()
            .rev()
            .max_by(most)
            .filter(|s| common(**s, r) > 0.0)
            .or_else(|| screens.first())
            .copied()
    };
    let home = owner.and_then(screen_of).or_else(|| screens.first().copied());
    let middle = |r: Rect| (r.center().x - size.width / 2.0, r.center().y - size.height / 2.0);
    let (x, y) = match placement {
        Placement::System => return None,
        Placement::At(x, y) => (f64::from(x), f64::from(y)),
        Placement::OverOwner => middle(owner.or(home)?),
        Placement::MiddleOfScreen => middle(home?),
        Placement::Beside(r) => {
            let o = owner?;
            let (x, below, above) = (o.x0 + r.x0, o.y0 + r.y1 + BESIDE, o.y0 + r.y0 - BESIDE - size.height);
            let room = home.is_none_or(|s| below + size.height <= s.y1);
            (x, if room || home.is_some_and(|s| above < s.y0) { below } else { above })
        }
    };
    let at = Rect::new(x, y, x + size.width, y + size.height);
    // Onto the screen; what is larger than it begins at its top left, where the title bar is.
    let into = |a: f64, long: f64, from: f64, to: f64| a.min(to - long).max(from);
    let (x, y) = match screen_of(at) {
        Some(s) => (into(x, size.width, s.x0, s.x1), into(y, size.height, s.y0, s.y1)),
        None => (x, y),
    };
    Some((x.round() as i32, y.round() as i32))
}

/// Between a widget and the window beside it.
const BESIDE: f64 = 4.0;

/// The content of the window `id` is this large. Resizes the window when it is open already.
pub(super) fn content_size(id: WindowId, size: Size) {
    let wanted = (size.width.ceil().max(1.0) as u32, size.height.ceil().max(1.0) as u32);
    let resize = FITS.with(|f| {
        let mut f = f.borrow_mut();
        let entry = f.entry(id).or_insert((wanted, false));
        let changed = entry.0 != wanted;
        entry.0 = wanted;
        changed && entry.1
    });
    if resize {
        super::window::set_window_size(id, wanted.0, wanted.1);
    }
}

/// Shell (and tests): what the content of `id` measured before the window is made, if the window fits its content. From now on it is
/// resized when that changes.
pub fn take_content_size(id: WindowId) -> Option<(u32, u32)> {
    FITS.with(|f| {
        f.borrow_mut().get_mut(&id).map(|e| {
            e.1 = true;
            e.0
        })
    })
}
