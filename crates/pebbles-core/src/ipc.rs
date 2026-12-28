//! Cross-window IPC — but with **no serialization**, because every window runs on
//! the one thread sharing the one reactive runtime. A [`Channel`] is just a global
//! signal holding the latest message; send from any window, react in any other.
//!
//! ```ignore
//! // At app scope (so it's shared, not owned by a component):
//! static SELECTION: Channel<u32> = ...;  // e.g. via a global accessor
//!
//! // In the inspector window's component — re-renders on every send:
//! let picked = SELECTION.latest();
//!
//! // From the main window, on click:
//! SELECTION.send(42);
//! ```
//!
//! Create channels at **app scope** (like a route signal), not inside a component —
//! a channel made inside a component would be local to that window.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::reactive::{Signal, create_cleanup, create_signal};

/// Who listens to a channel, each with a number to take it away by.
type Listeners<T> = Rc<RefCell<Vec<(u64, Rc<dyn Fn(T)>)>>>;

/// A typed cross-window channel: the latest message sent on it, read reactively, and handlers that get every one.
/// `Copy` (it's a signal handle), so capture it freely into window closures.
pub struct Channel<T: 'static> {
    signal: Signal<Option<T>>,
    listeners: Signal<Listeners<T>>,
}

impl<T: 'static> Clone for Channel<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: 'static> Copy for Channel<T> {}

/// Create a cross-window [`Channel`]. Call at app scope so every window shares it.
pub fn channel<T: 'static + Clone>() -> Channel<T> {
    Channel { signal: create_signal(None), listeners: create_signal(Rc::default()) }
}

impl<T: 'static + Clone> Channel<T> {
    /// Send a message. Every [`on`](Channel::on) handler gets it at once, in the order they were
    /// registered, and every window reading [`latest`](Channel::latest) re-renders.
    pub fn send(&self, message: T) {
        self.signal.set(Some(message.clone()));
        let Some(listeners) = self.listeners.try_peek() else { return };
        // A handler may send, listen or stop listening itself.
        let now = listeners.borrow().clone();
        for (_, f) in now {
            f(message.clone());
        }
    }

    /// The latest message, **subscribing** the caller — read it in a component's
    /// render and that window re-renders whenever a new message arrives. `None`
    /// before the first send.
    pub fn latest(&self) -> Option<T> {
        self.signal.get()
    }

    /// The latest message without subscribing.
    pub fn peek(&self) -> Option<T> {
        self.signal.peek()
    }

    /// Run `handler` for the latest message, if there is one already, and then for each one that
    /// comes, none left out however quickly they do. Register it once,
    /// at app scope or, for as long as a component is there, at its top level.
    pub fn on(&self, handler: impl Fn(T) + 'static) {
        thread_local!(static NEXT: Cell<u64> = const { Cell::new(0) });
        let Some(listeners) = self.listeners.try_peek() else { return };
        // A component registers again on each render, in the same place: the handler of the last render is the one that counts.
        let id = create_signal(NEXT.with(|n| n.replace(n.get() + 1))).peek();
        let handler: Rc<dyn Fn(T)> = Rc::new(handler);
        let is_new = {
            let mut all = listeners.borrow_mut();
            let slot = all.iter_mut().find(|(i, _)| *i == id);
            let is_new = slot.is_none();
            match slot {
                Some(slot) => slot.1 = handler.clone(),
                None => all.push((id, handler.clone())),
            }
            is_new
        };
        create_cleanup(move || listeners.borrow_mut().retain(|(i, _)| *i != id));
        if is_new && let Some(message) = self.signal.peek() {
            handler(message);
        }
    }
}

/// One end of a connection of two: what this side sends the other one hears, and the other way round.
pub struct Port<Out: 'static, In: 'static> {
    out: Channel<Out>,
    into: Channel<In>,
}

impl<Out: 'static, In: 'static> Clone for Port<Out, In> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<Out: 'static, In: 'static> Copy for Port<Out, In> {}

/// The two ends of a connection between a window and the one that opens it: keep one, hand the other to its content.
///
/// ```ignore
/// let (mine, theirs) = ports::<Command, Event>();
/// mine.on(|event| …);
/// window(palette(theirs)).title("Palette").open();
/// mine.send(Command::Refresh);
/// ```
pub fn ports<A: 'static + Clone, B: 'static + Clone>() -> (Port<A, B>, Port<B, A>) {
    let (a, b) = (channel(), channel());
    (Port { out: a, into: b }, Port { out: b, into: a })
}

impl<Out: 'static + Clone, In: 'static + Clone> Port<Out, In> {
    /// Send to the other end.
    pub fn send(&self, message: Out) {
        self.out.send(message);
    }
    /// Run `handler` for each message of the other end ([`Channel::on`]).
    pub fn on(&self, handler: impl Fn(In) + 'static) {
        self.into.on(handler);
    }
    /// The latest message of the other end, reactively ([`Channel::latest`]).
    pub fn latest(&self) -> Option<In> {
        self.into.latest()
    }
}
