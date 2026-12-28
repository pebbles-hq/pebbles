//! Windows that belong together, without a screen: owner, blocking, placement, the size of the content, the answer, and the messages
//! between a window and the one that opened it.

use std::cell::RefCell;
use std::rc::Rc;

use pebbles_core::widget::AnyWidget;
use pebbles_core::{
    IntoWidget, Port, Signal, channel, component, component_props, create_root_signal, ports,
};
use pebbles_foundation::{CrossAxisAlignment, EdgeInsets, MainAxisSize, Offset, Rect, Size};
use pebbles_testing::{Harness, TestWindows};
use pebbles_widgets::window::{
    self as w, Blocks, MAIN_WINDOW, Placement, WindowBounds, WindowButtons, WindowKind, answer, blocked_by,
    owned_windows, place_window, this_window, window, window_bounds,
};
use pebbles_widgets::{MonitorInfo, button, column, container, row, sized_box, spacer, text, text_field};

/// The main window at 100, 100, 800 x 600 large, on a screen of 1920 x 1080.
fn desktop() -> TestWindows {
    w::set_window_bounds(MAIN_WINDOW, WindowBounds { x: 100, y: 100, width: 800, height: 600 });
    pebbles_widgets::set_monitors(vec![MonitorInfo {
        name: "one".into(),
        position: (0, 0),
        size: (1920, 1080),
        scale: 1.0,
        primary: true,
    }]);
    TestWindows::new()
}

fn boxed(width: f64, height: f64) -> impl IntoWidget {
    sized_box(spacer()).width(width).height(height)
}

#[derive(Clone, Debug, PartialEq)]
enum Choice {
    Save,
    Discard,
}

fn question() -> AnyWidget {
    column(vec![
        button("Save").on_pressed(|| answer(Choice::Save)).into_widget(),
        button("Discard").on_pressed(|| answer(Choice::Discard)).into_widget(),
        button("Number").on_pressed(|| answer(7u8)).into_widget(),
    ])
    .into_widget()
}

#[test]
fn a_dialog_window_gives_its_answer_to_the_one_that_opened_it() {
    let mut windows = desktop();
    let got: Rc<RefCell<Vec<Option<Choice>>>> = Rc::default();
    let ask = || {
        let g = got.clone();
        window(component(question))
            .title("Save changes?")
            .kind(WindowKind::Dialog)
            .blocks(Blocks::Owner)
            .size(300, 200)
            .open_for(move |c: Option<Choice>| g.borrow_mut().push(c))
    };
    for name in ["Save", "Discard", "Number"] {
        let id = ask();
        windows.pump();
        let win = windows.get(id).unwrap();
        assert_eq!((win.owner, win.in_taskbar, win.position), (Some(MAIN_WINDOW), false, Some((350, 300))));
        assert_eq!(blocked_by(MAIN_WINDOW), Some(id));
        win.harness.ui.make_current();
        assert_eq!(this_window(), id);
        win.harness.draw();
        let at = win.harness.find_all_text(name)[0];
        let at = win.harness.rect_of(at).center();
        win.harness.click(Offset::new(at.x, at.y));
        windows.pump();
        assert!(windows.windows.is_empty() && blocked_by(MAIN_WINDOW).is_none());
    }
    let id = ask();
    windows.pump();
    windows.request_close(id);
    let wanted = [Some(Choice::Save), Some(Choice::Discard), None, None];
    assert_eq!(*got.borrow(), wanted, "another type and no answer are None");
}

#[test]
fn a_blocked_window_takes_no_click_and_the_last_dialog_of_the_line_comes_to_the_front() {
    let mut windows = desktop();
    let open = |blocks, owner| window(boxed(50.0, 50.0)).blocks(blocks).owner(owner).open();
    let beside = window(boxed(50.0, 50.0)).open();
    let first = open(Blocks::Owner, MAIN_WINDOW);
    windows.pump();
    let second = open(Blocks::Owner, first);
    windows.pump();
    assert_eq!(
        (blocked_by(MAIN_WINDOW), blocked_by(first), blocked_by(second)),
        (Some(second), Some(second), None)
    );
    assert_eq!(blocked_by(beside), None, "a window beside them goes on");
    assert!(!windows.click_into(MAIN_WINDOW, None) && windows.focused == second);
    windows.request_close(first);
    assert_eq!(windows.windows.len(), 3, "a blocked window can't be closed by its button either");
    // One that blocks the app: all but itself and what belongs to it.
    let app = open(Blocks::App, MAIN_WINDOW);
    windows.pump();
    let of_app = open(Blocks::Nothing, app);
    windows.pump();
    for id in [MAIN_WINDOW, beside, first, second] {
        assert_eq!(blocked_by(id), Some(app), "{id}");
    }
    assert_eq!((blocked_by(app), blocked_by(of_app)), (None, None));
    // A newer one that blocks the app wins, without the two blocking each other.
    let newer = open(Blocks::App, MAIN_WINDOW);
    windows.pump();
    assert_eq!((blocked_by(newer), blocked_by(app), blocked_by(beside)), (None, Some(newer), Some(newer)));
    windows.quit();
    assert_eq!(blocked_by(MAIN_WINDOW), None);
}

#[test]
fn what_belongs_to_a_window_closes_with_it_first() {
    let mut windows = desktop();
    let order: Rc<RefCell<Vec<&str>>> = Rc::default();
    let open = |name: &'static str, owner| {
        let o = order.clone();
        window(spacer()).owner(owner).on_close(move || o.borrow_mut().push(name)).open()
    };
    let a = open("a", MAIN_WINDOW);
    let b = open("b", a);
    let _c = open("c", b);
    let d = open("d", MAIN_WINDOW);
    windows.pump();
    assert_eq!((owned_windows(MAIN_WINDOW), owned_windows(a)), (vec![a, d], vec![b]));
    w::close_window(a);
    windows.pump();
    assert_eq!((order.borrow().clone(), windows.windows.len()), (vec!["c", "b", "a"], 1));
    windows.quit();
}

#[test]
fn a_window_opens_where_it_should_and_always_on_a_screen() {
    let screens = [Rect::new(0.0, 0.0, 1000.0, 800.0), Rect::new(1000.0, 0.0, 3000.0, 1000.0)];
    let owner = Some(Rect::new(1200.0, 100.0, 1800.0, 500.0));
    let at = |p, size| place_window(p, owner, &screens, size);
    let size = Size::new(200.0, 100.0);
    assert_eq!(at(Placement::System, size), None);
    assert_eq!(at(Placement::OverOwner, size), Some((1400, 250)));
    assert_eq!(at(Placement::MiddleOfScreen, size), Some((1900, 450)), "of the screen the owner is on");
    let beside = |y: f64| Placement::Beside(Rect::new(20.0, y, 120.0, y + 30.0));
    assert_eq!(at(beside(10.0), size), Some((1220, 144)), "below it");
    assert_eq!(at(beside(840.0), size), Some((1220, 836)), "above it at the bottom of the screen");
    assert_eq!(at(Placement::At(2950, 990), size), Some((2800, 900)), "pushed onto the screen");
    assert_eq!(at(Placement::At(-5000, 40), size), Some((0, 40)), "a screen that is gone: the first");
    let large = Size::new(5000.0, 5000.0);
    assert_eq!(at(Placement::OverOwner, large), Some((1000, 0)), "too large: its title bar is there");
    let unknown = place_window(Placement::OverOwner, None, &[], size);
    assert_eq!(unknown, None, "nothing is known: the system's choice");
}

thread_local! {
    static LINES: Signal<usize> = create_root_signal(1);
}

fn growing() -> AnyWidget {
    let n = LINES.with(|l| l.get());
    column((0..n).map(|_| boxed(120.0, 30.0).into_widget()).collect::<Vec<_>>())
        .main_axis_size(MainAxisSize::Min)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .into_widget()
}

#[test]
fn a_window_is_as_large_as_its_content_and_grows_with_it_up_to_its_size() {
    let mut windows = desktop();
    let id = window(component(growing)).kind(WindowKind::Dialog).size(400, 200).fit_content().open();
    windows.pump();
    let win = windows.get(id).unwrap();
    assert_eq!((win.size, win.position), ((120, 30), Some((440, 385))));
    for (lines, height) in [(3, 90), (20, 200), (2, 60)] {
        LINES.with(|l| l.set(lines));
        windows.get(id).unwrap().harness.draw();
        windows.pump();
        assert_eq!(windows.get(id).unwrap().size, (120, height), "{lines} lines");
    }
    windows.quit();
}

/// A text field takes any width it is given, so it has to say how wide it is by itself, or a small form is as wide as the window may be.
#[test]
fn a_form_in_a_window_that_fits_its_content_is_as_wide_as_the_form() {
    let mut windows = desktop();
    struct Field(fn() -> AnyWidget);
    fn form(field: &Field) -> impl IntoWidget + use<> {
        container().padding(EdgeInsets::all(16.0)).child(
            column(vec![
                text("Delete Ada?").into_widget(),
                (field.0)(),
                row(vec![button("Keep it").into_widget(), button("Delete").into_widget()]).into_widget(),
            ])
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .main_axis_size(MainAxisSize::Min),
        )
    }
    let mut width = |field: fn() -> AnyWidget| {
        let id = window(component_props(form, Field(field))).size(1200, 800).fit_content().open();
        windows.pump();
        let size = windows.get(id).unwrap().size;
        w::close_window(id);
        windows.pump();
        size.0
    };
    let empty = width(|| text_field().label("Why?").into_widget());
    assert!((170..260).contains(&empty), "about twenty characters and the padding: {empty}");
    let hint = width(|| {
        text_field().placeholder("A placeholder that needs more room than twenty characters").into_widget()
    });
    assert!((300..500).contains(&hint) && hint > empty, "as wide as its placeholder: {hint}");
    windows.quit();
}

#[test]
fn a_window_opens_again_where_the_user_left_it() {
    let mut windows = desktop();
    let open = || window(spacer()).size(300, 200).remember("inspector").open();
    let id = open();
    windows.pump();
    let left = WindowBounds { x: 700, y: 500, width: 420, height: 310 };
    w::set_window_bounds(id, left);
    w::close_window(id);
    windows.pump();
    let saved = w::remembered_windows();
    assert_eq!(saved["inspector"], left);
    w::set_remembered_windows(saved);
    let id = open();
    windows.pump();
    assert_eq!(window_bounds(id), Some(left));
    windows.quit();
}

#[test]
fn a_normal_window_is_what_it_was() {
    window(spacer()).open();
    let spec = w::take_open_requests().remove(0);
    assert_eq!(
        (spec.owner, spec.blocks, spec.kind, spec.placement),
        (None, Blocks::Nothing, WindowKind::Normal, Placement::System)
    );
    assert!(spec.in_taskbar && !spec.on_top && spec.buttons == WindowButtons::ALL);
    assert!(spec.place((9, 9)).is_none());
}

#[test]
fn no_message_is_lost_between_two_windows() {
    let numbers = channel::<u32>();
    let seen: Rc<RefCell<Vec<u32>>> = Rc::default();
    let s = seen.clone();
    numbers.on(move |n| s.borrow_mut().push(n));
    (0..5).for_each(|n| numbers.send(n));
    assert_eq!((seen.borrow().clone(), numbers.peek()), (vec![0, 1, 2, 3, 4], Some(4)));

    // Two ends: each hears the other, not itself.
    let (mine, theirs): (Port<&str, u32>, Port<u32, &str>) = ports();
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    let (a, b) = (log.clone(), log.clone());
    mine.on(move |n| a.borrow_mut().push(format!("got {n}")));
    // It answers while it is being told.
    theirs.on(move |s| {
        b.borrow_mut().push(format!("told {s}"));
        theirs.send(s.len() as u32);
    });
    mine.send("hello");
    mine.send("hi");
    assert_eq!(*log.borrow(), ["told hello", "got 5", "told hi", "got 2"]);
    assert_eq!(mine.latest(), Some(2));
}

type Heard = Rc<RefCell<Vec<u32>>>;

fn listener(p: &(Port<u32, u32>, Signal<u32>, Heard)) -> AnyWidget {
    let (seen, turn) = (p.2.clone(), p.1.get());
    p.0.on(move |n| seen.borrow_mut().push(n * 10 + turn));
    text(format!("turn {turn}")).into_widget()
}

#[test]
fn a_window_stops_listening_when_it_closes_and_hears_once_however_often_it_renders() {
    let mut windows = desktop();
    let (mine, theirs) = ports::<u32, u32>();
    let (turn, seen) = (create_root_signal(0u32), Heard::default());
    let id = window(component_props(listener, (theirs, turn, seen.clone()))).open();
    windows.pump();
    let win = windows.get(id).unwrap();
    win.harness.draw();
    mine.send(1);
    turn.set(2);
    win.harness.draw();
    assert!(win.harness.find_text("turn 2"));
    mine.send(3);
    assert_eq!(*seen.borrow(), [10, 32]);
    w::close_window(id);
    windows.pump();
    mine.send(4);
    assert_eq!(seen.borrow().len(), 2, "gone with its window");
}

thread_local! { static ASKED: RefCell<Vec<Option<Choice>>> = const { RefCell::new(Vec::new()) }; }

fn asks() -> AnyWidget {
    let ask = || {
        window(component(asked)).kind(WindowKind::Dialog).open_for(|c: Option<Choice>| {
            ASKED.with(|a| a.borrow_mut().push(c));
        });
    };
    column(vec![
        button("Other").on_pressed(|| {}).into_widget(),
        button("Ask").autofocus().on_pressed(ask).into_widget(),
    ])
    .into_widget()
}

fn asked() -> AnyWidget {
    column(vec![
        button("Discard").on_pressed(|| answer(Choice::Discard)).into_widget(),
        button("Save").autofocus().on_pressed(|| answer(Choice::Save)).into_widget(),
    ])
    .into_widget()
}

#[test]
fn each_window_keeps_its_own_focus() {
    let mut windows = desktop();
    let mut main = Harness::new().window(300.0, 200.0);
    main.mount_widget(component(asks).into_widget());
    main.draw();
    for (round, keys) in [&["Enter"][..], &["Tab", "Enter"][..]].into_iter().enumerate() {
        // From the keyboard each time: what had focus here before the question has it again.
        main.press("Enter");
        windows.pump();
        assert_eq!(windows.windows.len(), 1, "round {round}: one question");
        let id = windows.focused;
        let question = &mut windows.get(id).unwrap().harness;
        question.draw();
        for k in keys {
            question.press(k);
        }
        windows.pump();
        assert!(windows.windows.is_empty(), "round {round}: Enter answers it and doesn't ask again");
    }
    assert_eq!(ASKED.with(|a| a.borrow().clone()), [Some(Choice::Save), Some(Choice::Discard)]);
}
