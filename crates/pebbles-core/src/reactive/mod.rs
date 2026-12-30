//! SolidJS-style reactivity: [`create_signal`], [`create_memo`], [`create_effect`],
//! and [`create_store`]. The **same** `create_signal` primitive serves local state
//! (called inside a component) and global state (called at app scope) — that is the
//! Solid model.
//!
//! ## How it maps onto the engine
//! A thread-local reactive runtime tracks, per signal, which **components** (and
//! effects) read it. Writing a signal schedules those components for re-render; the
//! engine re-runs them and reconciles — so only the render objects that actually
//! changed are updated. Reads that happen while a component runs auto-subscribe
//! (no `setState`, no dependency arrays).
//!
//! Signals are `Copy` handles into the runtime, so they are trivially captured by
//! the plain-closure event handlers (`on_pressed(move || count.update(|c| *c += 1))`).

// The measuring instruments for this runtime (grouped with it).
#[cfg(test)]
mod bench;
pub mod stats;

// SolidJS-parity primitives built on the core below (each its own file so the core
// runtime stays one cohesive machine).
mod error_scope;
mod ids;
mod lifecycle;
mod root;
mod selector;
pub use error_scope::{ErrorBoundaryHandle, clear_render_panic_handler, set_render_panic_handler};
pub(crate) use error_scope::{handle_uncaught_render_panic, trip_nearest_error_boundary};
pub use ids::create_unique_id;
pub use lifecycle::on_mount;
pub use root::{RootDisposer, create_root};
pub use selector::create_selector;

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashSet;
use std::marker::PhantomData;
use std::rc::Rc;

use slotmap::{SlotMap, new_key_type};
use smallvec::SmallVec;

/// Effect subscribers of a signal — narrow fan-out (a signal is usually read by
/// 0-2 effects), so an inline `SmallVec` beats a `HashSet`: no heap for the common
/// case, no hashing. `component_subs` stays a `HashSet` because a few signals (the
/// theme) are read by hundreds of components, where `HashSet`'s O(1) removal wins.
type EffectSubs = SmallVec<[EffectId; 2]>;
/// Memo subscribers of a signal — likewise narrow fan-out. Uniqueness is
/// maintained by the recompute source-diff, so no dedup structure is needed.
type MemoSubs = SmallVec<[MemoId; 2]>;

/// Push `id` if absent (dedup for a narrow inline list).
fn push_unique<A: smallvec::Array>(v: &mut SmallVec<A>, id: A::Item)
where
    A::Item: PartialEq + Copy,
{
    if !v.contains(&id) {
        v.push(id);
    }
}

/// Remove `id` (swap-remove; order does not matter for a subscriber list).
fn remove_first<A: smallvec::Array>(v: &mut SmallVec<A>, id: A::Item)
where
    A::Item: PartialEq + Copy,
{
    if let Some(i) = v.iter().position(|&x| x == id) {
        v.swap_remove(i);
    }
}

use crate::element::ElementId;

new_key_type! {
    /// Handle to a reactive value in the runtime.
    pub struct SignalId;
}
new_key_type! {
    struct EffectId;
}
new_key_type! {
    /// A derived (memo) node — lazy, three-color. Its value lives in a
    /// [`SignalSlot`] (so it reuses the read API + subscriber sets); the node
    /// carries the compute closure, its state, and the sources it read.
    struct MemoId;
}
new_key_type! {
    /// A reactive ownership scope created by [`create_root`] — collects the signals,
    /// effects, and cleanups made inside it so they dispose together.
    struct RootId;
}

/// The three-color state of a lazy memo (Reactively/Leptos/Svelte model):
/// `Clean` = value is current; `Dirty` = a source definitely changed, must
/// recompute; `Check` = a source *might* have changed — pull the sources on read
/// and recompute only if one actually did. `Ord` so `mark` never downgrades.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum NodeState {
    Clean = 0,
    Check = 1,
    Dirty = 2,
}

/// A component instance's identity across the runtime: which **window** (`Ui`) it
/// lives in, plus its element id. Each window has an independent element arena, so
/// element ids collide between windows — the window number disambiguates them. The
/// single-window case is simply window `0`.
pub(crate) type CompKey = (u32, ElementId);

/// Whatever is currently "reading" signals: a component instance, an effect, or a
/// memo recomputing (which tracks the sources it reads).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Observer {
    Component(CompKey),
    Effect(EffectId),
    Memo(MemoId),
}

struct SignalSlot {
    value: Box<dyn Any>,
    component_subs: HashSet<CompKey>,
    effect_subs: EffectSubs,
    /// Memos that read this signal (they re-subscribe when they recompute, so this
    /// is NOT drained on write — only the memo's own recompute-diff manages it).
    memo_subs: MemoSubs,
    /// If this signal IS a memo's output, its backing memo — reading the signal
    /// pulls the memo first (lazy evaluation).
    memo: Option<MemoId>,
    /// Write-version this value last actually changed at — the Check-resolution
    /// test is `source.wv > memo.wv` (Svelte 5's `wv`; cheaper than a per-edge
    /// changed-handshake and trivially correct across diamonds).
    wv: u64,
}

impl SignalSlot {
    fn new(value: Box<dyn Any>) -> Self {
        SignalSlot {
            value,
            component_subs: HashSet::new(),
            effect_subs: SmallVec::new(),
            memo_subs: SmallVec::new(),
            memo: None,
            wv: 0,
        }
    }
}

/// A lazy derived node. The value lives in `output`'s [`SignalSlot`]; this carries
/// the compute closure, the current state, the sources it read (to walk on a
/// `Check` pull), and the write-version its value last changed at.
struct MemoNode {
    /// Recomputes under `observer = Memo(id)`: runs the user fn (rebuilding
    /// `sources` + the sources' `memo_subs`), compares to the stored value, writes
    /// it back only if changed, and returns whether it changed. Runs OUTSIDE any
    /// runtime borrow (it does its own reads), exactly like an effect.
    recompute: Rc<dyn Fn(MemoId) -> bool>,
    /// The signal holding this memo's value; its `wv` IS the memo's write-version
    /// (single source of truth), so a recompute bumps exactly one place.
    output: SignalId,
    state: NodeState,
    /// The signals this memo read, in READ ORDER. Ordered (not a set) so a
    /// recompute that reads the same sources in the same order is detected as
    /// unchanged and touches no subscription edges (zero-churn — Reactively/
    /// Svelte's same-order reuse).
    sources: Vec<SignalId>,
}

/// One entry on the render-time context stack — a value provided by a component
/// that stays visible while ITS subtree reconciles, then is popped when the
/// component's render completes. The basis for scoped theme overrides and focus
/// scopes (see [`provide_context`] / [`consume_context`]).
struct ContextEntry {
    owner: CompKey,
    value: Rc<dyn Any>,
}

struct EffectSlot {
    func: Rc<dyn Fn()>,
}

/// The reactive nodes collected while a [`create_root`] scope is active — disposed
/// together by its [`RootDisposer`]. Disposing a scope's signals also tears down any
/// memos they back (see [`dispose_signal`]).
#[derive(Default)]
struct RootScope {
    signals: Vec<SignalId>,
    effects: Vec<EffectId>,
    cleanups: Vec<Box<dyn FnOnce()>>,
}

#[derive(Default)]
struct Runtime {
    signals: SlotMap<SignalId, SignalSlot>,
    effects: SlotMap<EffectId, EffectSlot>,
    /// Lazy derived nodes (memos). Their values live in `signals`; these carry the
    /// compute + dependency state.
    memos: SlotMap<MemoId, MemoNode>,
    /// Global write-version, bumped on every value change (signal set or memo
    /// recompute-that-changed) and stamped onto the changed signal's `wv`.
    write_version: u64,
    /// Demanded memos (a component/effect reads them) that went non-clean and must
    /// be settled BEFORE render so the equality cut can decide whether to schedule
    /// their readers. Undemanded/intermediate memos stay lazy (never queued).
    pending_memos: Vec<MemoId>,
    pending_memos_set: HashSet<MemoId>,
    /// A stack of source-collection buffers, one per memo currently recomputing
    /// (nested when a memo pulls another). A read under `Observer::Memo` appends
    /// to the top; the recompute diffs it against the memo's old sources so a
    /// stable-dependency recompute changes no edges. Buffers cycle through
    /// `source_pool` so the memo path is allocation-free.
    source_stack: Vec<Vec<SignalId>>,
    source_pool: Vec<Vec<SignalId>>,
    /// Reusable worklist for the iterative, allocation-free memo-mark walk.
    mark_worklist: Vec<(MemoId, NodeState)>,
    /// The observer currently running (for auto-subscription).
    observer: Option<Observer>,
    /// The component currently rendering (owns the local signals it creates).
    owner: Option<CompKey>,
    /// Render-time context stack: values a component provides to its own subtree
    /// while it renders. Popped in `end_component` once the subtree has reconciled.
    contexts: Vec<ContextEntry>,
    /// The window (`Ui`) currently rendering — folded into each `CompKey` so two
    /// windows' components never alias. Set by the `Ui` before it builds/reconciles.
    current_window: u32,
    /// Per-component ordered signal ids, for persisting local signals across
    /// re-renders (create signals at the top level of a component — the React rule).
    hooks: std::collections::HashMap<CompKey, Vec<SignalId>>,
    /// Parallel to `hooks`: the `TypeId` created at each position, for the debug-only
    /// hooks-order guardrail (empty in release).
    hook_types: std::collections::HashMap<CompKey, Vec<std::any::TypeId>>,
    hook_cursor: usize,
    /// Per-component unmount callbacks (registry cleanup, etc). Re-registered each
    /// render (cleared in `begin_component`); run in `dispose_component`.
    cleanups: std::collections::HashMap<CompKey, Vec<Box<dyn FnOnce()>>>,
    /// Per-component render-time contexts it PROVIDED, kept PERSISTENTLY (not just on
    /// the transient stack). Re-populated each render (cleared in `begin_component`),
    /// removed on unmount. Lets an independently re-rendering component restore its
    /// ancestors' contexts (theme overrides / focus scopes) — see
    /// [`push_ancestor_contexts`] — so `consume_context` resolves the same as in a
    /// top-down render (fixes e.g. a themed button reverting on hover).
    provided: std::collections::HashMap<CompKey, Vec<Rc<dyn Any>>>,
    /// Per-component snapshot of the render-time context stack as it stood when the
    /// component last rendered (its ancestors' contexts, before its own provides).
    /// Holding the `Rc`s keeps their addresses from being reused, so a pointer
    /// comparison is exact. Lets the reconciler skip re-running a component handed
    /// back unchanged by its parent only when every context it can see is unchanged
    /// (see [`contexts_unchanged_since_render`]).
    render_contexts: std::collections::HashMap<CompKey, Vec<Rc<dyn Any>>>,
    /// A globally-unique u64 per component instance — the id the render-side
    /// registries (text-edit layout, scroll) key by, so they never collide across
    /// windows even though raw element ids do.
    instances: std::collections::HashMap<CompKey, u64>,
    /// The other way round: the component an instance id belongs to.
    instance_keys: std::collections::HashMap<u64, CompKey>,
    next_instance: u64,
    /// Reverse index: which signals each component is subscribed to. Lets
    /// `begin_component`/`dispose_component` clear a component's subscriptions in
    /// O(its own subs) instead of O(all signals in the app).
    subs_of: std::collections::HashMap<CompKey, HashSet<SignalId>>,
    /// Per-component ordered effect ids — the effect equivalent of `hooks`. An effect
    /// created in a component body is created ONCE (first render at its position) and
    /// persists across re-renders (it re-runs itself when its signal deps change, not
    /// on every owner re-render), then is disposed with the component. Without this an
    /// effect was recreated every render — leaking a slot per render and, for effects
    /// that write a signal the component reads (create_resource / ImageView), spinning
    /// forever (set → re-render → new effect → new fetch → set → …).
    effect_hooks: std::collections::HashMap<CompKey, Vec<EffectId>>,
    /// Cursor into the current component's `effect_hooks`, reset each render (parallel
    /// to `hook_cursor` for signals).
    effect_cursor: usize,
    /// Components scheduled to re-render (drain order).
    pending_components: Vec<CompKey>,
    /// O(1) membership guard mirroring `pending_components` (E1) — replaces the linear
    /// `contains` on every schedule; kept in lockstep with the Vec.
    pending_components_set: HashSet<CompKey>,
    /// Effects scheduled to re-run.
    pending_effects: Vec<EffectId>,
    /// O(1) membership guard mirroring `pending_effects` (T1.4) — parity with the
    /// component set; replaces the linear `contains` on every schedule.
    pending_effects_set: HashSet<EffectId>,
    /// Reusable scratch buffers for the subscriber drain in `schedule_subscribers`
    /// (T1.5): a write moves the subscriber snapshot through these instead of
    /// allocating a fresh `Vec` each time. Kept at peak capacity, cleared not dropped.
    scratch_comps: Vec<CompKey>,
    scratch_effects: Vec<EffectId>,
    /// Set when a write happened; the shell polls this to request a frame.
    frame_requested: bool,
    /// Reactive-ownership scopes ([`create_root`]). A signal/effect/cleanup created
    /// while a scope id is on `active_roots` registers into it, so
    /// [`RootDisposer::dispose`] frees the whole graph at once. Scopes persist in
    /// `roots` until disposed.
    roots: SlotMap<RootId, RootScope>,
    active_roots: Vec<RootId>,
}

thread_local! {
    static RT: RefCell<Runtime> = RefCell::new(Runtime::default());
}

fn with_rt<R>(f: impl FnOnce(&mut Runtime) -> R) -> R {
    RT.with(|rt| f(&mut rt.borrow_mut()))
}

// ---------------------------------------------------------------------------
// Signal
// ---------------------------------------------------------------------------

/// A reactive value. Cheap `Copy` handle; clone it freely into closures.
pub struct Signal<T> {
    id: SignalId,
    _marker: PhantomData<T>,
}

impl<T> Clone for Signal<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Signal<T> {}

impl<T> PartialEq for Signal<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl<T> Eq for Signal<T> {}

// Id-based `Debug` (the value isn't read here — that would need the runtime borrow). Lets a
// handle be printed in app logs without reaching for `raw_id()`.
impl<T> std::fmt::Debug for Signal<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Signal({:?})", self.id)
    }
}

thread_local! {
    /// Signals currently lent out by `with` / `peek_with` (their value box is held by that call's
    /// frame, unmoved and unmutated until it returns): nested READS of the same signal borrow it
    /// through the pointer instead of finding the slot empty.
    static LENT: RefCell<Vec<(SignalId, *const ())>> = const { RefCell::new(Vec::new()) };
}

/// The value of `id` lent out by an enclosing `with`, if any.
fn lent<T: 'static>(id: SignalId) -> Option<*const T> {
    LENT.with(|l| l.borrow().iter().rev().find(|(i, _)| *i == id).map(|(_, p)| p.cast::<T>()))
}

/// Clone the value in `slot`, or the one lent out by an enclosing `with`.
fn read_clone<T: 'static + Clone>(slot: &SignalSlot, id: SignalId) -> Option<T> {
    match slot.value.downcast_ref::<T>() {
        Some(v) => Some(v.clone()),
        // SAFETY: the pointer targets the box an enclosing `with` frame keeps alive and does not
        // mutate until it returns (pushed after taking the box, popped before restoring it).
        None => lent::<T>(id).map(|p| unsafe { (*p).clone() }),
    }
}

/// Panic message when a signal's value fails to downcast on read. In practice the only
/// way this fires is a **re-entrant read inside `update`**: `update` temporarily swaps the
/// value box for a zero-sized placeholder while it runs the mutator (see [`Signal::update`]),
/// so reading the *same* signal via `get`/`peek` inside that closure finds the placeholder,
/// not a `T`. Read a different signal, or capture the value before the `update`.
const REENTRANT_READ_MSG: &str = "signal value missing on read — a signal was read inside its own \
     update() closure (its value is temporarily taken out during update); read it before update() \
     or use a separate signal";

/// Create a reactive value. Inside a component it is **local** state (persisted
/// across re-renders); at app scope it is **global** state shared by capture.
pub fn create_signal<T: 'static + Clone>(value: T) -> Signal<T> {
    with_rt(|rt| {
        // Local (owned by the current component): persist by creation order.
        if let Some(owner) = rt.owner {
            let index = rt.hook_cursor;
            rt.hook_cursor += 1;
            if let Some(existing) = rt.hooks.get(&owner).and_then(|v| v.get(index)).copied() {
                // Hooks-rule guardrail (debug only): the signal reused at this position
                // must have the SAME type as last render. A different type here means
                // create_signal was called conditionally / in a different order, which
                // silently aliases the wrong slot. (Same-type positional reuse — incl.
                // a conditionally-created *trailing* signal — is safe and never trips.)
                #[cfg(debug_assertions)]
                {
                    let stored = rt.hook_types.get(&owner).and_then(|v| v.get(index)).copied();
                    debug_assert_eq!(
                        stored,
                        Some(std::any::TypeId::of::<T>()),
                        "Pebbles hooks rule: create_signal at position {index} of component \
                         {owner:?} changed type between renders. Never create signals \
                         conditionally or in a variable order — create them unconditionally at \
                         the top of the component."
                    );
                }
                return Signal { id: existing, _marker: PhantomData };
            }
            let id = rt.signals.insert(SignalSlot::new(Box::new(value)));
            rt.hooks.entry(owner).or_default().push(id);
            #[cfg(debug_assertions)]
            rt.hook_types.entry(owner).or_default().push(std::any::TypeId::of::<T>());
            Signal { id, _marker: PhantomData }
        } else {
            let id = rt.signals.insert(SignalSlot::new(Box::new(value)));
            register_in_active_root_signal(rt, id);
            Signal { id, _marker: PhantomData }
        }
    })
}

/// If a [`create_root`] scope is collecting, register `id` so the scope disposes it.
fn register_in_active_root_signal(rt: &mut Runtime, id: SignalId) {
    if let Some(&rid) = rt.active_roots.last() {
        rt.roots[rid].signals.push(id);
    }
}

/// Like [`create_signal`], but the initial value is produced **lazily**: `init` runs only
/// when a fresh slot is actually allocated, NOT on the re-renders that reuse the
/// position-stable slot. This is what lets `create_memo`/`create_unique_id` honor their
/// laziness contract — the (possibly expensive) initial expression is no longer evaluated
/// and discarded on every render. `init` runs OUTSIDE the runtime borrow, so it may read
/// other signals (e.g. via `untrack`).
pub fn create_signal_with<T: 'static + Clone>(init: impl FnOnce() -> T) -> Signal<T> {
    // Reuse path: if a slot already exists at this hook position, return it WITHOUT running
    // `init`. Otherwise reserve the position and fall through to allocate below.
    enum Decision {
        Reuse(SignalId),
        FreshLocal(CompKey),
        FreshGlobal,
    }
    let decision = with_rt(|rt| {
        if let Some(owner) = rt.owner {
            let index = rt.hook_cursor;
            rt.hook_cursor += 1;
            if let Some(existing) = rt.hooks.get(&owner).and_then(|v| v.get(index)).copied() {
                #[cfg(debug_assertions)]
                {
                    let stored = rt.hook_types.get(&owner).and_then(|v| v.get(index)).copied();
                    debug_assert_eq!(
                        stored,
                        Some(std::any::TypeId::of::<T>()),
                        "Pebbles hooks rule: a hook at position {index} of component {owner:?} \
                         changed type between renders. Never create signals/memos conditionally \
                         or in a variable order — create them at the top of the component."
                    );
                }
                return Decision::Reuse(existing);
            }
            Decision::FreshLocal(owner)
        } else {
            Decision::FreshGlobal
        }
    });
    match decision {
        Decision::Reuse(id) => Signal { id, _marker: PhantomData },
        // Compute the initial value outside the borrow (it may itself touch the runtime).
        Decision::FreshLocal(owner) => {
            let value = init();
            with_rt(|rt| {
                let id = rt.signals.insert(SignalSlot::new(Box::new(value)));
                rt.hooks.entry(owner).or_default().push(id);
                #[cfg(debug_assertions)]
                rt.hook_types.entry(owner).or_default().push(std::any::TypeId::of::<T>());
                Signal { id, _marker: PhantomData }
            })
        }
        Decision::FreshGlobal => {
            let value = init();
            with_rt(|rt| {
                let id = rt.signals.insert(SignalSlot::new(Box::new(value)));
                register_in_active_root_signal(rt, id);
                Signal { id, _marker: PhantomData }
            })
        }
    }
}

/// Create an **app-owned** signal even when called from inside a component render.
///
/// Unlike [`create_signal`] — which, inside a component, creates a *local* signal
/// that counts against the hooks order and is disposed when that component unmounts —
/// this always creates a global signal owned by the app root. Use it to lazily
/// initialize global state (theme, overlay host, focus) on first touch, so a stray
/// early `theme()`/`show_overlay()` call from within a render can't accidentally bind
/// the global to a component (the hooks-order footgun). Never counts against hooks.
pub fn create_root_signal<T: 'static + Clone>(value: T) -> Signal<T> {
    with_rt(|rt| {
        let id = rt.signals.insert(SignalSlot::new(Box::new(value)));
        // Inside a `create_root` scope this signal is owned by that scope (disposed
        // with it); outside one it stays app-global, as before.
        register_in_active_root_signal(rt, id);
        Signal { id, _marker: PhantomData }
    })
}

/// Free an app-scoped signal created with [`create_root_signal`]: its arena slot
/// (and any lingering subscriptions) are dropped. Call it only when the signal's
/// last reader is unmounting — reading a freed signal is a bug. Registry-keyed
/// primitives (e.g. `use_bounds`) use this to return to baseline on unmount
/// instead of leaking one root signal per remount.
pub fn dispose_root_signal<T: 'static + Clone>(sig: Signal<T>) {
    with_rt(|rt| dispose_signal(rt, sig.id));
}

/// Remove a signal slot and, if it backs a memo, the memo node too — detaching
/// that memo from every source it subscribed to and from the pending-settle queue.
fn dispose_signal(rt: &mut Runtime, sid: SignalId) {
    if let Some(mid) = rt.signals.get(sid).and_then(|s| s.memo) {
        if let Some(node) = rt.memos.remove(mid) {
            for src in node.sources {
                if let Some(s) = rt.signals.get_mut(src) {
                    remove_first(&mut s.memo_subs, mid);
                }
            }
        }
        if rt.pending_memos_set.remove(&mid) {
            rt.pending_memos.retain(|&m| m != mid);
        }
    }
    rt.signals.remove(sid);
}

impl<T: 'static + Clone> Signal<T> {
    /// Read the value, subscribing the current component/effect/memo to changes.
    ///
    /// # Panics
    /// Panics if the signal has been disposed (its owning component unmounted) — this
    /// catches a callback that outlived its component. Use [`try_peek`](Self::try_peek) in
    /// timers/closures that can fire after unmount. Also panics on a **reentrant read** —
    /// reading a signal inside its own [`update`](Self::update) closure, where the value is
    /// temporarily moved out; read it before `update()` or use a separate signal.
    pub fn get(&self) -> T {
        // If this signal is a memo's output, PULL it first (lazy evaluation) —
        // done outside the read borrow, since a recompute runs user code.
        self.pull_if_memo();
        with_rt(|rt| {
            assert!(
                rt.signals.contains_key(self.id),
                "signal read after dispose — a callback outlived its component; \
                 use try_peek() in timers/closures that can fire after unmount"
            );
            self.track_read(rt);
            read_clone::<T>(&rt.signals[self.id], self.id).expect(REENTRANT_READ_MSG)
        })
    }

    /// Subscribe the current observer (component, effect or recomputing memo) to this signal.
    fn track_read(self, rt: &mut Runtime) {
        if let Some(observer) = rt.observer {
            match observer {
                Observer::Component(key) => {
                    rt.signals[self.id].component_subs.insert(key);
                    // Record the reverse edge so we can clear this component's
                    // subscriptions later without walking every signal.
                    rt.subs_of.entry(key).or_default().insert(self.id);
                }
                Observer::Effect(id) => {
                    // Prune ids of disposed effects before growing past the inline
                    // capacity: a signal nobody writes never drains its list, so dead
                    // ids would pile up per remount. O(len) like `push_unique`'s scan.
                    let (effects, subs) = (&rt.effects, &mut rt.signals[self.id].effect_subs);
                    if subs.len() >= 2 && !subs.contains(&id) {
                        subs.retain(|e| effects.contains_key(*e));
                    }
                    push_unique(subs, id);
                }
                Observer::Memo(_mid) => {
                    // A recomputing memo COLLECTS this signal into its source
                    // buffer (the top of the stack). The subscription edges are
                    // reconciled by the diff at the end of the recompute, so a
                    // stable-dependency recompute touches no edges at all.
                    if let Some(buf) = rt.source_stack.last_mut()
                        && !buf.contains(&self.id)
                    {
                        buf.push(self.id);
                    }
                }
            }
        }
    }

    /// Read without subscribing (but still pulls a stale memo so the value is
    /// current).
    ///
    /// # Panics
    /// Panics if the signal has been disposed, or on a reentrant read inside its own
    /// [`update`](Self::update) closure — same contract as [`get`](Self::get). Use
    /// [`try_peek`](Self::try_peek) where the signal may already be gone.
    pub fn peek(&self) -> T {
        self.pull_if_memo();
        with_rt(|rt| {
            let slot = rt.signals.get(self.id).unwrap_or_else(|| {
                panic!(
                    "signal read after dispose — a callback outlived its component; \
                     use try_peek() in timers/closures that can fire after unmount"
                )
            });
            read_clone::<T>(slot, self.id).expect(REENTRANT_READ_MSG)
        })
    }

    /// Read without subscribing; `None` once the owning component unmounted.
    /// THE safe read for timer callbacks and any closure that can outlive its
    /// component (mirrors how [`set`](Self::set)/[`update`](Self::update) no-op
    /// after dispose).
    ///
    /// # Panics
    /// The dispose case is handled (returns `None`), but this still panics on a reentrant
    /// read — calling it on a signal from inside that same signal's [`update`](Self::update)
    /// closure, where the value is temporarily moved out.
    pub fn try_peek(&self) -> Option<T> {
        self.pull_if_memo();
        with_rt(|rt| rt.signals.get(self.id).map(|s| read_clone::<T>(s, self.id).expect(REENTRANT_READ_MSG)))
    }

    /// If this signal backs a memo, bring it up to date (Reactively's
    /// `updateIfNecessary`) BEFORE any read borrow — a no-op for a plain signal.
    fn pull_if_memo(self) {
        let memo = with_rt(|rt| rt.signals.get(self.id).and_then(|s| s.memo));
        if let Some(mid) = memo {
            update_if_necessary(mid);
        }
    }

    /// This signal's stable id as a `u64` — for keying per-signal registries (e.g. a
    /// scroll controller keys its viewport by its offset signal).
    pub fn raw_id(&self) -> u64 {
        use slotmap::Key;
        self.id.data().as_ffi()
    }

    /// Whether this signal still exists (false once its owning component unmounted).
    /// Long-lived holders (the animation driver) check this to drop stale references.
    pub fn alive(&self) -> bool {
        with_rt(|rt| rt.signals.contains_key(self.id))
    }

    /// Replace the value and schedule dependents. A no-op if the signal was already
    /// disposed (e.g. a lingering animation writing to an unmounted component).
    pub fn set(&self, value: T) {
        with_rt(|rt| {
            if let Some(slot) = rt.signals.get_mut(self.id) {
                stats::bump_write();
                write_value(slot, value);
                mark_written(rt, self.id);
            }
        });
    }

    /// Replace the value WITHOUT notifying anyone (Leptos' `set_untracked`): no reader
    /// re-runs and no frame is requested. For bookkeeping state that is only ever
    /// [`peek`](Self::peek)ed (request tickets, fingerprints) — a plain `set` there wakes
    /// an idle window to draw an unchanged frame.
    pub fn set_untracked(&self, value: T) {
        with_rt(|rt| {
            if let Some(slot) = rt.signals.get_mut(self.id) {
                write_value(slot, value);
            }
        });
    }

    /// Mutate the value in place and schedule dependents. The closure must not touch
    /// the runtime (don't read/write *this* signal inside it). A no-op if the signal
    /// was already disposed (mirrors [`set`](Self::set)), so a lingering handler on an
    /// unmounted component can never use-after-free.
    pub fn update(&self, f: impl FnOnce(&mut T)) {
        // Take the value box OUT — replaced by a zero-sized placeholder that never
        // allocates — run `f` OUTSIDE the runtime borrow (so it may still touch
        // OTHER signals, as before), then put the SAME box back. No clone of `T`,
        // no re-box. If `f` unmounts this signal's owner, the slot is gone on the
        // way back and we simply drop the box (the no-op-after-dispose contract).
        let taken: Option<Box<dyn Any>> =
            with_rt(|rt| rt.signals.get_mut(self.id).map(|s| std::mem::replace(&mut s.value, Box::new(()))));
        let Some(mut boxed) = taken else { return };
        stats::bump_write();
        f(boxed.downcast_mut::<T>().expect("Signal<T> slot always holds a T"));
        with_rt(|rt| {
            if let Some(s) = rt.signals.get_mut(self.id) {
                s.value = boxed;
                mark_written(rt, self.id);
            }
        });
    }

    /// Read via a borrow, subscribing — without cloning `T` (the value is moved out of the
    /// runtime for the call, like [`update`](Self::update), so `f` may freely read and write
    /// OTHER signals).
    ///
    /// Reading THIS signal inside `f` (a nested `with` / `get` / `peek`) works: it borrows the
    /// same value. Writing it inside `f` works too: the write wins over the value `f` borrowed.
    /// Only inside an `update` closure of the signal is a read an error (the value is out).
    ///
    /// # Panics
    /// Same as [`get`](Self::get): panics if the signal has been disposed or is read
    /// reentrantly inside its own [`update`](Self::update) / `with` closure.
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        self.with_inner(true, f)
    }

    /// [`with`](Self::with) without subscribing — a borrowing [`peek`](Self::peek) (no clone of
    /// `T`). Same contract: do not read this signal inside `f`.
    pub fn peek_with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        self.with_inner(false, f)
    }

    fn with_inner<R>(self, track: bool, f: impl FnOnce(&T) -> R) -> R {
        self.pull_if_memo();
        let taken = with_rt(|rt| {
            assert!(
                rt.signals.contains_key(self.id),
                "signal read after dispose — a callback outlived its component; \
                 use try_peek() in timers/closures that can fire after unmount"
            );
            if track {
                self.track_read(rt);
            }
            std::mem::replace(&mut rt.signals[self.id].value, Box::new(()))
        });
        // Nested read of a signal an enclosing `with` already lent out: borrow through it.
        if !taken.is::<T>()
            && let Some(p) = lent::<T>(self.id)
        {
            // SAFETY: see `read_clone`.
            return f(unsafe { &*p });
        }
        // Put the value back even if `f` panics (a caught panic must not leave a hole).
        struct Restore<'a, T: 'static> {
            id: SignalId,
            boxed: &'a mut Option<Box<dyn Any>>,
            _t: PhantomData<T>,
        }
        impl<T: 'static> Drop for Restore<'_, T> {
            fn drop(&mut self) {
                LENT.with(|l| {
                    l.borrow_mut().pop();
                });
                if let Some(b) = self.boxed.take() {
                    with_rt(|rt| {
                        if let Some(s) = rt.signals.get_mut(self.id)
                            && !s.value.is::<T>()
                        {
                            s.value = b; // not rewritten meanwhile: restore ours
                        }
                    });
                }
            }
        }
        let mut slot = Some(taken);
        let value = slot.as_ref().expect("held").downcast_ref::<T>().expect(REENTRANT_READ_MSG) as *const T;
        LENT.with(|l| l.borrow_mut().push((self.id, value.cast::<()>())));
        let guard = Restore::<T> { id: self.id, boxed: &mut slot, _t: PhantomData };
        let r = {
            // SAFETY: the box lives in `slot` (held by `guard`) until after `f` returns.
            f(unsafe { &*value })
        };
        drop(guard);
        r
    }
}

impl<T: 'static + Clone + PartialEq> Signal<T> {
    /// Replace the value, but only wake dependents if it actually changed. Returns
    /// whether it changed. This is how [`create_memo`] avoids re-rendering downstream
    /// on a recompute that lands on the same value; use it directly to swallow no-op
    /// writes (e.g. a slider snapping to a value it already held).
    pub fn set_if_changed(&self, value: T) -> bool {
        with_rt(|rt| {
            if !rt.signals.contains_key(self.id) {
                return false;
            }
            if rt.signals[self.id].value.downcast_ref::<T>().unwrap() == &value {
                return false; // unchanged — no write, no reschedule
            }
            stats::bump_write();
            write_value(&mut rt.signals[self.id], value);
            mark_written(rt, self.id);
            true
        })
    }
}

/// Overwrite a signal slot's value, reusing the existing `Box` when the concrete
/// type matches (T1.2) — which it always does for a well-typed `Signal<T>`, so no
/// heap allocation. The re-box branch is defensive and never fires in practice.
fn write_value<T: 'static>(slot: &mut SignalSlot, value: T) {
    if let Some(existing) = slot.value.downcast_mut::<T>() {
        *existing = value; // reuse the allocation
    } else {
        stats::bump_box_alloc();
        slot.value = Box::new(value);
    }
}

/// A signal's value changed: stamp the write-version, then notify subscribers.
fn mark_written(rt: &mut Runtime, id: SignalId) {
    rt.write_version += 1;
    let wv = rt.write_version;
    rt.signals[id].wv = wv;
    schedule_subscribers(rt, id);
}

/// Notify every kind of subscriber of a changed signal: schedule its leaf readers
/// (components/effects) and mark its memo readers stale (they're pulled lazily).
fn schedule_subscribers(rt: &mut Runtime, id: SignalId) {
    schedule_leaf_subscribers(rt, id);
    // Memo subscribers: a DIRECT source changed, so they are definitely Dirty; the
    // iterative mark walk propagates Check to their transitive readers.
    if !rt.signals[id].memo_subs.is_empty() {
        let mut work = std::mem::take(&mut rt.mark_worklist);
        work.extend(rt.signals[id].memo_subs.iter().map(|&m| (m, NodeState::Dirty)));
        mark_memos(rt, &mut work);
        rt.mark_worklist = work; // capacity-retaining, empty after mark_memos drains it
    }
    if !rt.frame_requested {
        trace_wake("signal write");
    }
    rt.frame_requested = true;
}

/// `PEBBLES_TRACE_WAKE=1`: print a backtrace for every write/request that wakes an idle
/// window (the first per frame) — finds what keeps an idle app drawing.
#[doc(hidden)]
pub fn trace_wake(what: &str) {
    use std::sync::OnceLock;
    static ON: OnceLock<bool> = OnceLock::new();
    if *ON.get_or_init(|| std::env::var("PEBBLES_TRACE_WAKE").is_ok_and(|v| v == "1")) {
        eprintln!("[pebbles wake] {what}\n{}", std::backtrace::Backtrace::force_capture());
    }
}

/// Schedule only the LEAF readers (components/effects) of a signal — the settle
/// phase uses this to wake the readers of a memo that actually changed, without
/// re-marking the memo graph. Drains the sub sets (leaves re-subscribe on render).
fn schedule_leaf_subscribers(rt: &mut Runtime, id: SignalId) {
    // Move the subscriber snapshot through reusable scratch buffers (T1.5) instead
    // of allocating a fresh `Vec` per write. `HashSet::drain` keeps the set's own
    // capacity, and the scratch buffers keep theirs — steady-state zero-alloc.
    let mut comps = std::mem::take(&mut rt.scratch_comps);
    let mut effs = std::mem::take(&mut rt.scratch_effects);
    let (cap_c, cap_e) = (comps.capacity(), effs.capacity());
    comps.extend(rt.signals[id].component_subs.drain());
    effs.extend(rt.signals[id].effect_subs.drain(..));
    if comps.capacity() > cap_c || effs.capacity() > cap_e {
        stats::bump_vec_alloc();
    }
    for c in comps.drain(..) {
        stats::bump_notify();
        if rt.pending_components_set.insert(c) {
            stats::bump_component_schedule();
            rt.pending_components.push(c);
        }
    }
    for e in effs.drain(..) {
        stats::bump_notify();
        if rt.pending_effects_set.insert(e) {
            rt.pending_effects.push(e);
        }
    }
    rt.scratch_comps = comps;
    rt.scratch_effects = effs;
}

/// Propagate staleness through the memo graph (Reactively's `stale`), iteratively
/// over a worklist so there are no per-level allocations. Each entry marks a memo:
/// a direct source change is `Dirty`, transitive changes are `Check`. The
/// `state >= state` guard makes marking idempotent (never revisits a subgraph). NO
/// computation happens — pure flag-flipping. A memo with a leaf reader (demanded)
/// is queued for the settle phase, which pulls it before render so the equality cut
/// can decide whether to wake that reader; undemanded memos stay lazy (pulled on read).
fn mark_memos(rt: &mut Runtime, work: &mut Vec<(MemoId, NodeState)>) {
    while let Some((mid, state)) = work.pop() {
        let Some(node) = rt.memos.get_mut(mid) else { continue };
        if node.state >= state {
            continue; // already at least this stale — its readers were already marked
        }
        node.state = state;
        let output = node.output;
        let demanded = {
            let out = &rt.signals[output];
            !out.component_subs.is_empty() || !out.effect_subs.is_empty()
        };
        if demanded && rt.pending_memos_set.insert(mid) {
            rt.pending_memos.push(mid);
        }
        // Enqueue downstream memos as Check (they *might* change).
        work.extend(rt.signals[output].memo_subs.iter().map(|&d| (d, NodeState::Check)));
    }
}

// ---------------------------------------------------------------------------
// Effects & memos
// ---------------------------------------------------------------------------

/// Run `f` now, and re-run it whenever a signal it read changes.
///
/// **Inside a component** the effect is *position-stable*, exactly like
/// [`create_signal`]: it is created once (the first render that reaches this call) and
/// persists across re-renders — it re-runs on its own when a signal it read changes,
/// **not** on every re-render of the owning component — and is disposed when the
/// component unmounts. (Recreating it per render would leak an effect slot each render,
/// and an effect that writes a signal its component reads — `create_resource`,
/// `ImageView` — would spin forever.) Create effects at the top level of a component,
/// unconditionally, like any hook. **At app scope** (no owning component) the effect
/// lives for the process, as before.
pub fn create_effect(f: impl Fn() + 'static) {
    let owner = with_rt(|rt| rt.owner);
    let Some(key) = owner else {
        // App scope (e.g. `Channel::on`): untracked, lives for the app — unless a
        // `create_root` scope is collecting, which then owns/disposes it.
        let id = with_rt(|rt| {
            let id = rt.effects.insert(EffectSlot { func: Rc::new(f) });
            if let Some(&rid) = rt.active_roots.last() {
                rt.roots[rid].effects.push(id);
            }
            id
        });
        run_effect(id);
        return;
    };
    // Position-stable within the component: reuse the effect created at this position
    // on a prior render (it's already live + reactive — do nothing), else create it.
    let index = with_rt(|rt| {
        let i = rt.effect_cursor;
        rt.effect_cursor += 1;
        i
    });
    let existing = with_rt(|rt| rt.effect_hooks.get(&key).and_then(|v| v.get(index)).copied());
    if existing.is_some() {
        return;
    }
    let id = with_rt(|rt| {
        let id = rt.effects.insert(EffectSlot { func: Rc::new(f) });
        rt.effect_hooks.entry(key).or_default().push(id);
        id
    });
    run_effect(id);
}

/// Restores `rt.observer` on drop, so a panic in observed user code (an effect body, an
/// `untrack` closure) unwinds without leaving the runtime's observer pointing at a disposed
/// node — the render-time error boundary can then catch the panic and resume on an intact
/// runtime instead of one whose invariants were skipped by the unwind.
struct ObserverGuard(Option<Observer>);
impl Drop for ObserverGuard {
    fn drop(&mut self) {
        with_rt(|rt| rt.observer = self.0);
    }
}

/// Panic-only cleanup for a memo recompute: on unwind it restores the observer AND recycles
/// the source-collection buffer that `recompute_memo` pushed, so a panicking memo body leaks
/// neither a dangling observer nor a pooled buffer. Disarmed on the success path, which pops
/// the buffer itself for edge-diffing.
struct MemoRecomputeGuard {
    prev: Option<Observer>,
    armed: bool,
}
impl Drop for MemoRecomputeGuard {
    fn drop(&mut self) {
        if self.armed {
            with_rt(|rt| {
                rt.observer = self.prev;
                if let Some(mut buf) = rt.source_stack.pop() {
                    buf.clear();
                    rt.source_pool.push(buf);
                }
            });
        }
    }
}

fn run_effect(id: EffectId) {
    let func = with_rt(|rt| rt.effects.get(id).map(|e| e.func.clone()));
    let Some(func) = func else { return };
    stats::bump_effect_run();
    let _obs = with_rt(|rt| {
        let p = rt.observer;
        rt.observer = Some(Observer::Effect(id));
        ObserverGuard(p)
    });
    func();
}

/// A cached derived value — **lazy** (push-pull, three-color): a write to an input
/// marks the memo stale (a flag flip, no computation); the memo recomputes only
/// when something that is actually rendered pulls it. Because `T: PartialEq`, a
/// recompute that lands on the same value does NOT wake the memo's readers (the
/// equality-cut firewall), and a memo that nothing reads this frame does not
/// recompute at all. Create it once, at a stable position (app scope or the top of
/// a component, like any signal). Reads (`get`/`peek`) go through the returned
/// `Signal<T>` exactly as before — the laziness is invisible at the call site.
pub fn create_memo<T: 'static + Clone + PartialEq>(f: impl Fn() -> T + 'static) -> Signal<T> {
    create_memo_with(f, |a, b| a == b)
}

/// A [`create_memo`] with a **custom equality policy** (Compose's
/// `SnapshotMutationPolicy`): `equals(old, new)` decides when the memo's value is
/// "unchanged" and the propagation is cut. Use it for values that aren't
/// `PartialEq`, or to cut on a cheaper notion of equality — e.g. an
/// `Rc<BigThing>` memo that cuts on pointer identity so a recompute producing the
/// same `Rc` never wakes readers, without a deep compare:
///
/// ```no_run
/// use std::rc::Rc;
/// use pebbles_core::{create_memo_with, create_signal};
///
/// let src = create_signal(0u32);
/// let doc = create_memo_with(move || Rc::new(src.get()), |a, b| Rc::ptr_eq(a, b));
/// ```
pub fn create_memo_with<T: 'static + Clone>(
    f: impl Fn() -> T + 'static,
    equals: impl Fn(&T, &T) -> bool + 'static,
) -> Signal<T> {
    // The output value lives in an ordinary signal (reusing the read API + the
    // subscriber sets). The initial value is computed UNTRACKED and **lazily** — only on
    // the first render (a re-render reuses the position-stable slot and does NOT re-run `f`,
    // which is the whole point of a memo). The tracked recompute below wires the sources.
    let signal = create_signal_with(|| untrack(&f));
    let already_linked = with_rt(|rt| rt.signals[signal.id].memo.is_some());
    if already_linked {
        return signal; // re-render: the memo node already exists
    }

    let output = signal.id;
    // The type-erased recompute: runs the user fn under `observer = Memo(id)`
    // (set by the caller), compares to the stored value via the policy, writes it
    // back and bumps the write-version only when it changed, and reports whether it
    // changed.
    let recompute: Rc<dyn Fn(MemoId) -> bool> = Rc::new(move |_mid| {
        stats::bump_memo_recompute();
        let value = f(); // reads its inputs (observer is Memo(mid)); done outside any borrow
        with_rt(|rt| {
            let Some(slot) = rt.signals.get_mut(output) else { return false };
            let changed = slot.value.downcast_ref::<T>().is_none_or(|old| !equals(old, &value));
            if changed {
                write_value(slot, value);
                rt.write_version += 1;
                let wv = rt.write_version;
                rt.signals[output].wv = wv;
            }
            changed
        })
    });

    let mid = with_rt(|rt| {
        let mid = rt.memos.insert(MemoNode {
            recompute,
            output,
            // Born Dirty with the initial value already stored: the first pull below
            // wires the sources (a tracked run) and settles to Clean without waking
            // anyone (the value equals the untracked initial).
            state: NodeState::Dirty,
            sources: Vec::new(),
        });
        rt.signals[output].memo = Some(mid);
        mid
    });
    // Wire the source subscriptions now (a tracked recompute) so a later input
    // write can find this memo. The value is unchanged, so no one is scheduled.
    update_if_necessary(mid);
    signal
}

/// An effect with **explicit dependencies** (Solid's `on`): `deps` is read
/// *tracked* (so the effect re-runs when it changes), then `f(dep)` runs
/// *untracked* — reads inside `f` never subscribe. Use it when the body touches
/// signals it must NOT react to, or to state the trigger precisely:
///
/// ```no_run
/// use pebbles_core::{create_signal, on};
///
/// let query = create_signal(String::new());
/// on(move || query.get(), move |q| { let _ = &q; }); // re-runs on `query` only
/// ```
pub fn on<D: 'static, F: Fn(D) + 'static>(deps: impl Fn() -> D + 'static, f: F) {
    create_effect(move || {
        let d = deps(); // tracked — this is what the effect subscribes to
        untrack(|| f(d)); // body runs untracked
    });
}

/// Like [`on`], but SKIPS the first (mount) run — the effect fires only on
/// *subsequent* changes to `deps` (Solid's `on(..., { defer: true })`). The first
/// evaluation still subscribes to `deps`; it just doesn't call `f`.
pub fn on_defer<D: 'static, F: Fn(D) + 'static>(deps: impl Fn() -> D + 'static, f: F) {
    let first = std::cell::Cell::new(true);
    create_effect(move || {
        let d = deps(); // tracked
        if first.replace(false) {
            return; // skip the mount run
        }
        untrack(|| f(d));
    });
}

/// Bring a memo up to date if a source might have changed (Reactively's
/// `updateIfNecessary`). Runs OUTSIDE any runtime borrow (a recompute runs user
/// code). Clean → nothing; Dirty → recompute; Check → pull each source (recursing
/// into source memos), recompute only if a source's write-version moved past ours.
fn update_if_necessary(mid: MemoId) {
    let state = with_rt(|rt| rt.memos.get(mid).map(|n| n.state));
    match state {
        None | Some(NodeState::Clean) => {}
        Some(NodeState::Dirty) => {
            recompute_memo(mid);
        }
        Some(NodeState::Check) => {
            // Pull sources; a source whose value changed past our last-seen version
            // makes us Dirty. Early-out on the first such source (Reactively's break).
            // Our version IS our output signal's `wv`. Indexed (no clone of the
            // source list) — a source recompute never mutates THIS memo's sources.
            let (len, my_wv) = with_rt(|rt| {
                let node = &rt.memos[mid];
                let wv = rt.signals.get(node.output).map(|s| s.wv).unwrap_or(0);
                (node.sources.len(), wv)
            });
            let mut dirty = false;
            for i in 0..len {
                let src = with_rt(|rt| rt.memos.get(mid).and_then(|n| n.sources.get(i).copied()));
                let Some(src) = src else { break };
                // If the source is itself a memo, settle it first (recursive pull).
                let inner = with_rt(|rt| rt.signals.get(src).and_then(|s| s.memo));
                if let Some(inner) = inner {
                    update_if_necessary(inner);
                }
                let src_wv = with_rt(|rt| rt.signals.get(src).map(|s| s.wv).unwrap_or(0));
                if src_wv > my_wv {
                    dirty = true;
                    break;
                }
            }
            if dirty {
                recompute_memo(mid);
            } else {
                with_rt(|rt| {
                    if let Some(n) = rt.memos.get_mut(mid) {
                        n.state = NodeState::Clean;
                    }
                });
            }
        }
    }
}

/// Recompute a memo: collect the sources it reads into a pooled buffer, then
/// reconcile against the old sources. A recompute that reads the SAME sources in
/// the SAME order changes no subscription edges (zero-churn); only added/removed
/// sources touch the signals' `memo_subs`. Allocation-free — the buffers cycle
/// through the pool.
fn recompute_memo(mid: MemoId) {
    // Push a fresh (recycled) collection buffer, set the observer, get the fn.
    let recompute = with_rt(|rt| {
        let f = rt.memos.get(mid)?.recompute.clone();
        let buf = rt.source_pool.pop().unwrap_or_default();
        rt.source_stack.push(buf);
        Some(f)
    });
    let Some(recompute) = recompute else { return };
    let prev = with_rt(|rt| {
        let p = rt.observer;
        rt.observer = Some(Observer::Memo(mid));
        p
    });
    let mut guard = MemoRecomputeGuard { prev, armed: true };
    recompute(mid); // reads collect into the top buffer; writes the value + bumps wv if changed
    guard.armed = false; // success — the block below owns the observer restore + buffer pop
    with_rt(|rt| {
        rt.observer = prev;
        let mut new_sources = rt.source_stack.pop().unwrap_or_default();
        let old_sources = rt.memos.get_mut(mid).map(|n| std::mem::take(&mut n.sources)).unwrap_or_default();
        if old_sources == new_sources {
            // Stable dependencies: no edge changes at all. Keep old, recycle new.
            if let Some(n) = rt.memos.get_mut(mid) {
                n.sources = old_sources;
            }
            new_sources.clear();
            rt.source_pool.push(new_sources);
        } else {
            // Unsubscribe from dropped sources, subscribe to new ones (fan-in is
            // tiny, so the membership scans are cheaper than hashing every source).
            for sid in &old_sources {
                if !new_sources.contains(sid)
                    && let Some(s) = rt.signals.get_mut(*sid)
                {
                    remove_first(&mut s.memo_subs, mid);
                }
            }
            for sid in &new_sources {
                if !old_sources.contains(sid)
                    && let Some(s) = rt.signals.get_mut(*sid)
                {
                    push_unique(&mut s.memo_subs, mid);
                }
            }
            if let Some(n) = rt.memos.get_mut(mid) {
                n.sources = new_sources;
            }
            let mut recycled = old_sources;
            recycled.clear();
            rt.source_pool.push(recycled);
        }
        if let Some(n) = rt.memos.get_mut(mid) {
            n.state = NodeState::Clean;
        }
    });
}

/// Settle every demanded memo before render (the equality-cut phase): pull each,
/// and if its value actually changed, wake its leaf readers (components/effects).
/// Undemanded memos are never queued, so they never recompute here — that is the
/// lazy win. Loops because waking effects can, in turn, dirty more demanded memos.
fn settle_memos() {
    #[cfg(debug_assertions)]
    let mut rounds = 0u32;
    loop {
        // Debug-only runaway guard: a memo that keeps re-dirtying itself (e.g. a write inside
        // a recompute) would spin forever and silently hang the frame. Fail loudly in debug.
        #[cfg(debug_assertions)]
        {
            rounds += 1;
            assert!(
                rounds < 1000,
                "reactive: memo settle did not converge in 1000 rounds — a memo/effect is likely writing a dependency it reads (cycle)"
            );
        }
        let pending = with_rt(|rt| {
            rt.pending_memos_set.clear();
            std::mem::take(&mut rt.pending_memos)
        });
        if pending.is_empty() {
            break;
        }
        for mid in pending {
            // The memo's version is its output signal's `wv`. Snapshot it, pull, and
            // if it moved the value changed → wake exactly its leaf readers (its memo
            // readers were already marked Check during the write and pulled if demanded).
            let output = with_rt(|rt| rt.memos.get(mid).map(|n| n.output));
            let Some(output) = output else { continue };
            let before = with_rt(|rt| rt.signals.get(output).map(|s| s.wv).unwrap_or(0));
            update_if_necessary(mid);
            let after = with_rt(|rt| rt.signals.get(output).map(|s| s.wv).unwrap_or(0));
            if after != before {
                with_rt(|rt| schedule_leaf_subscribers(rt, output));
            }
        }
    }
}

/// Run `f` with dependency tracking suspended: signal reads inside do NOT
/// subscribe the current component/effect (Solid's `untrack`). Use it to peek
/// at reactive state from inside a render without re-rendering on its changes.
pub fn untrack<T>(f: impl FnOnce() -> T) -> T {
    let _obs = with_rt(|rt| {
        let p = rt.observer;
        rt.observer = None;
        ObserverGuard(p)
    });
    f()
}

// ---------------------------------------------------------------------------
// Store (nested global state, Solid `createStore` flavor)
// ---------------------------------------------------------------------------

/// A global store: a single signal holding a `Clone` state value, read reactively
/// and updated with `set`/`update`. For a Redux flavor, pair it with your own
/// action enum + reducer inside `update`.
///
/// **Granularity — read this.** A `Store` is deliberately *coarse*: it is one signal,
/// so **any** `update` wakes **every** component that read the store, even ones that
/// only used an untouched field. That's the simple, predictable model. When you want a
/// field to re-render its readers *independently*, reach for one of the two blessed
/// finer-grained patterns instead of a big store:
///
/// 1. **Many small signals** (the default) — hold each independent piece of state in
///    its own `create_signal`. Writing one wakes only its readers. This is the Solid
///    way and what most app state should be.
/// 2. **A deduped memo slice** — derive a field with [`create_memo`], which only wakes
///    downstream when that slice's value actually changes:
///    ```ignore
///    let name = create_memo(move || store.select(|s| s.user.name.clone()));
///    // reading `name` re-renders only when `user.name` changes, not on any store write
///    ```
///    Create the memo once (app scope or a stable position), like any signal.
#[derive(Clone, Copy)]
pub struct Store<S: 'static + Clone> {
    signal: Signal<S>,
}

// Id-based `Debug`, mirroring `Signal` (the value isn't read here — that would need the
// runtime borrow). Prints the backing signal's id so a store can be logged without `get()`.
impl<S: 'static + Clone> std::fmt::Debug for Store<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Store({:?})", self.signal.id)
    }
}

/// Create a global [`Store`].
pub fn create_store<S: 'static + Clone>(initial: S) -> Store<S> {
    Store { signal: create_signal(initial) }
}

impl<S: 'static + Clone> Store<S> {
    /// Read the whole state (subscribing).
    ///
    /// # Panics
    /// Inherits [`Signal::get`]'s contract: panics if the store was disposed, or if read
    /// reentrantly inside its own [`update`](Self::update) closure.
    pub fn get(&self) -> S {
        self.signal.get()
    }
    /// Select a slice of the state (subscribing).
    ///
    /// # Panics
    /// Same as [`get`](Self::get) — panics if the store was disposed or read reentrantly
    /// inside its own [`update`](Self::update) closure.
    pub fn select<R>(&self, f: impl FnOnce(&S) -> R) -> R {
        self.signal.with(f)
    }
    /// A deduped, field-scoped selector: returns a `Signal<R>` whose readers
    /// re-render only when the selected slice actually changes (`PartialEq`). It is
    /// a **lazy** memo (see [`create_memo`]) — a store write it doesn't affect does
    /// not recompute it, and the equality cut stops the re-render cascade at the
    /// slice boundary. This is the blessed answer to the coarse `Store`: a write to
    /// one field wakes only that field's selectors. Sugar for
    /// `create_memo(move || store.select(&f))` — call it once, at a stable position.
    ///
    /// ```ignore
    /// let name = store.select_memo(|s| s.user.name.clone()); // re-renders only when the name changes
    /// ```
    pub fn select_memo<R: 'static + Clone + PartialEq>(&self, f: impl Fn(&S) -> R + 'static) -> Signal<R> {
        let signal = self.signal;
        create_memo(move || signal.with(&f))
    }
    /// Replace the state.
    pub fn set(&self, state: S) {
        self.signal.set(state);
    }
    /// Mutate the state in place (a reducer step).
    pub fn update(&self, f: impl FnOnce(&mut S)) {
        self.signal.update(f);
    }
}

// ---------------------------------------------------------------------------
// Engine hooks (used by the element tree + shell)
// ---------------------------------------------------------------------------

/// Opaque save-state returned by [`begin_component`].
pub(crate) struct ComponentGuard {
    /// This component's own key — so [`end_component`] can pop exactly the
    /// contexts this render provided (after its subtree has reconciled).
    key: CompKey,
    owner: Option<CompKey>,
    observer: Option<Observer>,
    cursor: usize,
    effect_cursor: usize,
}

/// Begin rendering component `id` (in the current window): it becomes the signal
/// owner + read observer, and its local-signal cursor resets. Returns a guard to
/// restore afterwards. The guard must stay in scope until the component's child
/// widget has been reconciled, so render-time contexts (theme overrides, focus
/// scopes) remain visible to the whole subtree.
pub(crate) fn begin_component(id: ElementId) -> ComponentGuard {
    with_rt(|rt| {
        let key = (rt.current_window, id);
        let guard = ComponentGuard {
            key,
            owner: rt.owner,
            observer: rt.observer,
            cursor: rt.hook_cursor,
            effect_cursor: rt.effect_cursor,
        };
        rt.owner = Some(key);
        rt.observer = Some(Observer::Component(key));
        rt.hook_cursor = 0;
        rt.effect_cursor = 0;
        // Assign a stable, globally-unique instance id on first render.
        if !rt.instances.contains_key(&key) {
            rt.next_instance += 1;
            let iid = rt.next_instance;
            rt.instances.insert(key, iid);
            rt.instance_keys.insert(iid, key);
        }
        // Cleanups are re-registered fresh each render (they only run on unmount).
        rt.cleanups.remove(&key);
        // Provided contexts are re-declared each render; drop the previous set so a
        // component that stops providing a context doesn't keep a stale entry.
        rt.provided.remove(&key);
        let snapshot: Vec<Rc<dyn Any>> = rt.contexts.iter().map(|e| e.value.clone()).collect();
        rt.render_contexts.insert(key, snapshot);
        // Clear this component's old subscriptions so tracking is fresh each run —
        // touching only the signals it actually read (via the reverse index).
        if let Some(sids) = rt.subs_of.remove(&key) {
            for sid in sids {
                if let Some(slot) = rt.signals.get_mut(sid) {
                    slot.component_subs.remove(&key);
                }
            }
        }
        guard
    })
}

/// Restore the observer/owner state saved by [`begin_component`], and pop the
/// render-time contexts this component provided — its subtree has reconciled by
/// now (the reconciler keeps the guard alive across the child update), so the
/// contexts are no longer visible.
///
/// Note on the "hooks rule": local signals persist by creation *order* (index), so a
/// signal created conditionally at a *stable trailing position* is safe (its slot is
/// never reused for something else). The genuinely unsafe case is an *order shift* —
/// index N mapping to a different logical signal between renders. A precise debug lint
/// for that (per-index identity tracking) is future work; a naive count check would
/// false-positive on the safe conditional-trailing pattern used across the catalog.
pub(crate) fn end_component(guard: ComponentGuard) {
    with_rt(|rt| {
        // Entries provided during this render sit on top (any descendant providers
        // already popped their own) — drop everything this component owns.
        while rt.contexts.last().is_some_and(|e| e.owner == guard.key) {
            rt.contexts.pop();
        }
        rt.owner = guard.owner;
        rt.observer = guard.observer;
        rt.hook_cursor = guard.cursor;
        rt.effect_cursor = guard.effect_cursor;
    });
}

/// Free a component's local signals when it unmounts, after running its cleanups.
pub(crate) fn dispose_component(id: ElementId) {
    let key = with_rt(|rt| (rt.current_window, id));
    // Run unmount callbacks first (outside the borrow, so they may touch signals).
    let cleanups = with_rt(|rt| rt.cleanups.remove(&key).unwrap_or_default());
    // While unwinding (a tree torn down from a `Drop` after a panic), a panicking user
    // cleanup would abort the process; skip them — the window is going away anyway.
    if !std::thread::panicking() {
        for f in cleanups {
            f();
        }
    }
    with_rt(|rt| {
        if let Some(ids) = rt.hooks.remove(&key) {
            for sid in ids {
                dispose_signal(rt, sid);
            }
        }
        rt.hook_types.remove(&key);
        // Free this component's effects (the effect equivalent of freeing its signals
        // above). A removed effect id may still linger in some surviving signal's
        // `effect_subs`, but that self-cleans: the next write to that signal drains the
        // id into `pending_effects`, and `run_effect` finds no slot and returns — so no
        // reverse index (and no O(all-signals) scan) is needed here.
        if let Some(eids) = rt.effect_hooks.remove(&key) {
            for eid in eids {
                rt.effects.remove(eid);
            }
        }
        // Drop this component's subscriptions via the reverse index (O(its own subs)).
        if let Some(sids) = rt.subs_of.remove(&key) {
            for sid in sids {
                if let Some(slot) = rt.signals.get_mut(sid) {
                    slot.component_subs.remove(&key);
                }
            }
        }
        if let Some(iid) = rt.instances.remove(&key) {
            rt.instance_keys.remove(&iid);
        }
        rt.provided.remove(&key);
        rt.render_contexts.remove(&key);
    });
}

/// `true` if the render-time context stack visible right now is identical (same
/// provided values, by `Rc` identity) to the one component `id` saw on its last
/// render. The reconciler uses this before skipping a component whose parent handed
/// back the very same instance: a re-rendered ancestor provider (new theme, new focus
/// scope) produces fresh context values, which forces the re-run.
pub(crate) fn contexts_unchanged_since_render(id: ElementId) -> bool {
    with_rt(|rt| {
        let key = (rt.current_window, id);
        let Some(prev) = rt.render_contexts.get(&key) else { return false };
        prev.len() == rt.contexts.len()
            && prev.iter().zip(rt.contexts.iter()).all(|(a, e)| Rc::ptr_eq(a, &e.value))
    })
}

/// Register a callback to run when the current component unmounts (React's
/// cleanup / Solid's `onCleanup`). Call it at the top level of a component; it is
/// re-registered each render and fires exactly once, on dispose.
pub fn create_cleanup(f: impl FnOnce() + 'static) {
    with_rt(|rt| {
        if let Some(owner) = rt.owner {
            rt.cleanups.entry(owner).or_default().push(Box::new(f));
        } else if let Some(&rid) = rt.active_roots.last() {
            // Inside a `create_root` scope (owner cleared): run on the scope's dispose.
            rt.roots[rid].cleanups.push(Box::new(f));
        }
    });
}

// ---------------------------------------------------------------------------
// Runtime census (lifecycle soak tripwire — see performance-standards.md E6c)
// ---------------------------------------------------------------------------

/// Number of live signals .
pub fn census_signals() -> usize {
    with_rt(|rt| rt.signals.len())
}

/// Number of live memo (lazy derived) nodes  — a memo that fails to
/// dispose with its component is a leak the soak catches.
pub fn census_memos() -> usize {
    with_rt(|rt| rt.memos.len())
}

/// Number of active component→signal subscription edges .
pub fn census_subscriptions() -> usize {
    with_rt(|rt| rt.subs_of.values().map(|s| s.len()).sum())
}

/// Number of pending (registered, not-yet-run) unmount cleanups .
pub fn census_cleanups() -> usize {
    with_rt(|rt| rt.cleanups.values().map(|v| v.len()).sum())
}

/// Number of components + effects + memos scheduled/queued to settle .
pub fn census_pending() -> usize {
    with_rt(|rt| rt.pending_components.len() + rt.pending_effects.len() + rt.pending_memos.len())
}

/// One line of runtime sizes for memory traces: signals, memos, effects, subscription
/// edges, cleanups, hooks, components with contexts.
pub fn census_line() -> String {
    with_rt(|rt| {
        format!(
            "signals {} memos {} effects {} subs {} cleanups {} hook-owners {} roots {} instances {}",
            rt.signals.len(),
            rt.memos.len(),
            rt.effects.len(),
            rt.subs_of.values().map(|s| s.len()).sum::<usize>(),
            rt.cleanups.values().map(|v| v.len()).sum::<usize>(),
            rt.hooks.len(),
            rt.roots.len(),
            rt.instances.len(),
        )
    })
}

/// Provide a value to the current component's **whole subtree** while it renders.
/// Call at the top of a component's render function: every component rendered
/// inside its returned widget (however deeply nested) can read the value back with
/// [`consume_context`] until this component's render completes. Inner providers
/// shadow outer ones of the same type (most-recently-provided wins). At app scope
/// (no owning component) the call is a no-op.
pub fn provide_context<T: 'static>(value: T) {
    with_rt(|rt| {
        if let Some(owner) = rt.owner {
            let value: Rc<dyn Any> = Rc::new(value);
            // On the transient stack (visible to this render's subtree) AND persisted
            // per-owner so an independent re-render can restore it (see
            // `push_ancestor_contexts`).
            rt.contexts.push(ContextEntry { owner, value: value.clone() });
            rt.provided.entry(owner).or_default().push(value);
        }
    });
}

/// Push the persisted render-time contexts of `ancestors` (given OUTERMOST→innermost)
/// onto the context stack, returning how many entries were pushed — pass that to
/// [`pop_pushed_contexts`]. The reconciler calls this before re-rendering a dirty
/// component so `consume_context` (theme overrides, focus scopes) sees the same
/// ancestor contexts it would in a top-down render.
pub(crate) fn push_ancestor_contexts(ancestors: &[ElementId]) -> usize {
    with_rt(|rt| {
        let win = rt.current_window;
        let mut pushed = 0;
        for &eid in ancestors {
            let key = (win, eid);
            if let Some(list) = rt.provided.get(&key) {
                for value in list.clone() {
                    rt.contexts.push(ContextEntry { owner: key, value });
                    pushed += 1;
                }
            }
        }
        pushed
    })
}

/// Pop `n` entries previously pushed by [`push_ancestor_contexts`].
pub(crate) fn pop_pushed_contexts(n: usize) {
    with_rt(|rt| {
        for _ in 0..n {
            rt.contexts.pop();
        }
    });
}

/// Read the innermost value of type `T` provided by an enclosing component (the
/// render-time equivalent of React context / Flutter's `Theme.of`). Returns `None`
/// outside a component subtree that provides `T`.
pub fn consume_context<T: 'static + Clone>() -> Option<T> {
    with_rt(|rt| rt.contexts.iter().rev().find_map(|e| e.value.downcast_ref::<T>().cloned()))
}

/// Drain the components of `window` scheduled to re-render (each `Ui` drains only
/// its own, leaving other windows' pending work untouched).
pub(crate) fn take_pending_components(window: u32) -> Vec<ElementId> {
    with_rt(|rt| {
        // Take the Vec out first so the loop can also update the membership set
        // (E1) without a second borrow of `rt`.
        let all = std::mem::take(&mut rt.pending_components);
        let mut mine = Vec::new();
        let mut keep = Vec::with_capacity(all.len());
        for (w, e) in all {
            if w == window {
                rt.pending_components_set.remove(&(w, e));
                mine.push(e);
            } else {
                keep.push((w, e));
            }
        }
        rt.pending_components = keep;
        mine
    })
}

/// Settle the reactive graph before render: pull demanded memos (waking readers of
/// those that changed), then run scheduled effects — repeating because an effect
/// can dirty more memos. Called by `rebuild_if_dirty` each frame, before it renders
/// the scheduled components (which then read already-settled memos). Named
/// `flush_effects` for continuity with the shell's call site.
pub(crate) fn flush_effects() {
    #[cfg(debug_assertions)]
    let mut rounds = 0u32;
    loop {
        // Debug-only runaway guard: an effect that writes its own dependency would re-queue
        // itself forever and livelock the frame. Fail loudly in debug instead of hanging.
        #[cfg(debug_assertions)]
        {
            rounds += 1;
            assert!(
                rounds < 1000,
                "reactive: effect flush did not converge in 1000 rounds — an effect is likely writing a signal it depends on (cycle)"
            );
        }
        // Settle demanded memos first, so the equality cut has already decided which
        // components/effects to wake before we run/render anything.
        settle_memos();
        let pending = with_rt(|rt| {
            rt.pending_effects_set.clear(); // in lockstep with the Vec (T1.4)
            std::mem::take(&mut rt.pending_effects)
        });
        if pending.is_empty() {
            break;
        }
        for id in pending {
            run_effect(id);
        }
    }
}

/// Whether a write requested a new frame; clears the flag.
pub fn frame_requested() -> bool {
    with_rt(|rt| std::mem::replace(&mut rt.frame_requested, false))
}

/// Request that the shell draw another frame. Called on the UI thread by machinery
/// that changes what should be on screen without writing a signal (e.g. registering a
/// background [`task`](crate::task) whose result will land on a later frame).
pub fn request_frame() {
    with_rt(|rt| {
        if !rt.frame_requested {
            trace_wake("request_frame");
        }
        rt.frame_requested = true;
    });
}

/// The component element currently rendering, if any. Used to give a focus node a
/// stable identity (the component's element id).
pub fn current_owner() -> Option<ElementId> {
    with_rt(|rt| rt.owner.map(|(_, e)| e))
}

/// The window (`Ui`) currently rendering — `0` is the main window.
pub fn current_window() -> u32 {
    with_rt(|rt| rt.current_window)
}

/// Set the window whose `Ui` is about to build/reconcile. Called by each `Ui`.
pub(crate) fn set_current_window(window: u32) {
    with_rt(|rt| rt.current_window = window);
}

/// The current component's globally-unique instance id (matches render-tree source
/// ids), for keying per-component registries (scroll, text-edit, …). Unique across
/// windows, unlike the raw element id.
pub fn owner_id() -> Option<u64> {
    with_rt(|rt| rt.owner.and_then(|key| rt.instances.get(&key).copied()))
}

/// The element a component instance id (from [`owner_id`]) belongs to in `window`.
pub(crate) fn element_of_instance(window: u32, instance: u64) -> Option<ElementId> {
    with_rt(|rt| rt.instance_keys.get(&instance).filter(|k| k.0 == window).map(|k| k.1))
}

/// The globally-unique instance id for `(window, element)`, assigning one if the
/// component hasn't rendered yet. Lets a focus node recover its render-registry key.
pub fn instance_id(window: u32, element: ElementId) -> u64 {
    with_rt(|rt| {
        let key = (window, element);
        if let Some(id) = rt.instances.get(&key) {
            *id
        } else {
            rt.next_instance += 1;
            let id = rt.next_instance;
            rt.instances.insert(key, id);
            rt.instance_keys.insert(id, key);
            id
        }
    })
}

#[cfg(test)]
mod unwind_safety {
    use super::*;

    /// A panic in a memo body (which the render-time error boundary may catch) must leave the
    /// runtime intact: observer cleared, no source-collection buffer leaked, and still usable.
    /// Regression for the "caught panic runs the app on a corrupted runtime" gap.
    #[test]
    fn panic_in_memo_does_not_corrupt_runtime() {
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let m = create_memo(|| -> i32 { panic!("boom in memo body") });
            m.get()
        }));
        assert!(caught.is_err(), "the memo panic should propagate");

        with_rt(|rt| {
            assert!(rt.observer.is_none(), "observer left dangling after a panicking memo");
            assert!(rt.source_stack.is_empty(), "source_stack leaked a buffer after a panicking memo");
        });

        // The runtime is still usable: a fresh signal + memo behave normally.
        let s = create_signal(3);
        let doubled = create_memo(move || s.get() * 2);
        assert_eq!(doubled.get(), 6);
        s.set(5);
        assert_eq!(doubled.get(), 10);
    }

    /// Same contract for a panicking effect body: the observer must be restored on unwind.
    #[test]
    fn panic_in_effect_does_not_corrupt_runtime() {
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            create_effect(|| panic!("boom in effect body"));
            flush_effects();
        }));
        assert!(caught.is_err(), "the effect panic should propagate");
        with_rt(|rt| assert!(rt.observer.is_none(), "observer left dangling after a panicking effect"));

        let s = create_signal(1);
        assert_eq!(s.get(), 1);
    }
}

#[cfg(test)]
mod effect_subs_residue {
    use super::*;

    /// Disposed effects must not pile up in the `effect_subs` of a signal nobody writes.
    #[test]
    fn dead_effect_ids_are_pruned_on_subscribe() {
        let s = create_root(|_| create_signal(1));
        for _ in 0..500 {
            create_root(|d| {
                create_effect(move || {
                    s.get();
                });
                d.dispose();
            });
        }
        let len = with_rt(|rt| rt.signals[s.id].effect_subs.len());
        assert!(len <= 4, "effect_subs kept {len} ids");
    }
}

#[cfg(test)]
mod with_borrows {
    use super::*;
    use std::cell::Cell;

    thread_local! { static CLONES: Cell<usize> = const { Cell::new(0) }; }

    #[derive(Debug)]
    struct Counted(Vec<u32>);
    impl Clone for Counted {
        fn clone(&self) -> Self {
            CLONES.with(|c| c.set(c.get() + 1));
            Counted(self.0.clone())
        }
    }

    #[test]
    fn with_does_not_clone_and_still_tracks() {
        let s = create_signal(Counted(vec![1, 2, 3]));
        let other = create_signal(7);
        CLONES.with(|c| c.set(0));
        // Reading other signals (and writing them) inside `with` is fine.
        let n = s.with(|v| {
            other.set(other.peek() + 1);
            v.0.len() + other.peek() as usize
        });
        assert_eq!(n, 3 + 8);
        assert_eq!(CLONES.with(Cell::get), 0, "with cloned the value");
        // It subscribes like `get`: an effect re-runs when the signal changes.
        let runs = create_signal(0);
        let seen = Rc::new(Cell::new(0usize));
        let seen2 = seen.clone();
        create_effect(move || {
            seen2.set(s.with(|v| v.0.len()));
            runs.update(|r| *r += 1);
        });
        flush_effects();
        assert_eq!(seen.get(), 3);
        s.set(Counted(vec![1]));
        flush_effects();
        assert_eq!(seen.get(), 1, "the effect did not re-run after a write");
        assert_eq!(CLONES.with(Cell::get), 0);
    }

    #[test]
    fn with_survives_a_write_to_itself_and_a_panic() {
        let s = create_signal(Counted(vec![1]));
        // A nested read of the same signal inside `with` borrows the same value.
        assert_eq!(s.with(|v| s.with(|w| w.0.len() + s.get().0.len() + v.0.len())), 3);
        s.with(|_| s.set(Counted(vec![9, 9])));
        assert_eq!(s.peek().0, vec![9, 9], "a write inside `with` wins");
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.with(|_| panic!("boom"))));
        assert!(caught.is_err());
        assert_eq!(s.peek().0, vec![9, 9], "the value is back after a panic in `with`");
    }
}
