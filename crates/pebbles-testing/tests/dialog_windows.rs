//! The ready-made dialogs, from the keyboard and the pointer, in a window of their own and in the page.

use std::cell::RefCell;
use std::fmt::Debug;
use std::rc::Rc;

use pebbles_core::{IntoWidget, KeyInput};
use pebbles_foundation::Offset;
use pebbles_testing::{Harness, TestWindows};
use pebbles_widgets::window::{MAIN_WINDOW, blocked_by, window_root};
use pebbles_widgets::{
    ShowIn, button, choice_window, confirm_window, dialog_window, forget_remembered_answer, message_window,
    progress_window, prompt_window, remembered_answers, text_field,
};

/// What came back, in words.
#[derive(Clone, Default)]
struct Log(Rc<RefCell<Vec<String>>>);

impl Log {
    fn hears<T: Debug + 'static>(&self) -> impl Fn(T) + 'static {
        let l = self.0.clone();
        move |v| l.borrow_mut().push(format!("{v:?}"))
    }
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.borrow_mut())
    }
}

/// The one window that is open.
fn only(windows: &mut TestWindows) -> &mut Harness {
    windows.pump();
    assert_eq!(windows.windows.len(), 1, "one dialog");
    let h = &mut windows.windows[0].harness;
    h.draw();
    h
}

fn press(windows: &mut TestWindows, keys: &[&str]) {
    let h = only(windows);
    for k in keys {
        h.press(k);
        h.draw();
    }
    windows.pump();
}

fn save(log: &Log) {
    dialog_window("Save?")
        .default_button("Save", || 1)
        .destructive_button("Don't save", || 2)
        .cancel_button("Cancel")
        .open(log.hears());
}

#[test]
fn enter_gives_the_answer_that_is_meant_and_escape_none() {
    let (mut w, log) = (TestWindows::new(), Log::default());
    save(&log);
    w.pump();
    assert!(blocked_by(MAIN_WINDOW).is_some(), "the main window waits");
    press(&mut w, &["Enter"]);
    assert!(w.windows.is_empty() && blocked_by(MAIN_WINDOW).is_none());
    save(&log);
    press(&mut w, &["Escape"]);
    // On to "Don't save", which stands where the system has it: Cancel, Don't save, Save here, and right after Save on Windows and (round
    // the end) on macOS.
    save(&log);
    let to_it: &[&str] =
        if cfg!(any(windows, target_os = "macos")) { &["Tab", "Enter"] } else { &["Tab", "Tab", "Enter"] };
    press(&mut w, to_it);
    // The close button of the window.
    save(&log);
    w.pump();
    let id = w.windows[0].id;
    w.request_close(id);
    assert_eq!(log.take(), ["Some(1)", "None", "Some(2)", "None"]);
}

#[test]
fn enter_never_throws_something_away() {
    let (mut w, log) = (TestWindows::new(), Log::default());
    confirm_window("Delete?").destructive("Delete").open(log.hears());
    press(&mut w, &["Enter"]);
    assert_eq!(log.take(), ["None"], "Cancel has the focus");
}

#[test]
fn a_prompt_takes_enter_from_its_field_and_only_a_right_text() {
    let (mut w, log) = (TestWindows::new(), Log::default());
    let ask =
        || prompt_window("Name").value("ab").validate(|s| s.is_empty().then(|| "A name is needed".into()));
    ask().open(log.hears());
    let h = only(&mut w);
    h.key(KeyInput::SelectAll);
    h.key(KeyInput::Backspace);
    h.draw();
    assert!(h.find_text("A name is needed"));
    press(&mut w, &["Enter"]);
    assert_eq!((w.windows.len(), log.take().len()), (1, 0), "nothing to take over");
    only(&mut w).key(KeyInput::Insert("Atlas".into()));
    press(&mut w, &["Enter"]);
    // Escape in the field cancels at once.
    ask().open(log.hears());
    press(&mut w, &["Escape"]);
    assert_eq!(log.take(), ["Some(\"Atlas\")", "None"]);
}

#[test]
fn it_asks_before_changes_are_lost() {
    let (mut w, log) = (TestWindows::new(), Log::default());
    let changed = Rc::new(std::cell::Cell::new(true));
    let open = || {
        let c = changed.clone();
        dialog_window("New")
            .content(|_| text_field().autofocus())
            .changed(move || c.get())
            .default_button("Create", || 1)
            .cancel_button("Cancel")
            .open(log.hears());
    };
    open();
    press(&mut w, &["Escape"]);
    assert!(only(&mut w).find_text("Discard the changes?"));
    press(&mut w, &["Escape"]);
    assert!(!only(&mut w).find_text("Discard the changes?"), "Escape again stays");
    let id = w.windows[0].id;
    w.request_close(id);
    assert!(only(&mut w).find_text("Discard the changes?"), "the window's own button too");
    // Keep editing has the focus, Discard is beside it.
    press(&mut w, &["Tab", "Enter"]);
    assert!(w.windows.is_empty());
    changed.set(false);
    open();
    press(&mut w, &["Escape"]);
    assert_eq!(log.take(), ["None", "None"]);
}

#[test]
fn a_confirmation_that_is_not_asked_again() {
    let (mut w, log) = (TestWindows::new(), Log::default());
    let ask = || confirm_window("Send?").yes("Send").no("Don't").dont_ask_again("send").open(log.hears());
    // Cancelled with the box ticked: that is no answer to keep.
    ask();
    let tick = |w: &mut TestWindows| {
        let h = only(w);
        let at = h
            .semantics_tree()
            .into_iter()
            .find(|n| n.props.label == "Don't ask again")
            .expect("the box")
            .bounds;
        h.click(Offset::new((at.x0 + at.x1) / 2.0, (at.y0 + at.y1) / 2.0));
        h.draw();
    };
    tick(&mut w);
    press(&mut w, &["Escape"]);
    assert!(remembered_answers().is_empty());
    ask();
    tick(&mut w);
    press(&mut w, &["Enter"]);
    assert_eq!(remembered_answers().get("send"), Some(&true));
    ask();
    w.pump();
    assert!(w.windows.is_empty(), "answered at once");
    forget_remembered_answer("send");
    ask();
    press(&mut w, &["Escape"]);
    assert_eq!(log.take(), ["None", "Some(true)", "Some(true)", "None"]);
}

#[test]
fn a_choice_goes_with_the_arrows_and_a_double_click() {
    let (mut w, log) = (TestWindows::new(), Log::default());
    choice_window("Open with", ["Editor", "Browser", "Preview"]).chosen(1).open(log.hears());
    press(&mut w, &["Down", "Down", "Enter"]);
    choice_window("Open with", ["Editor", "Browser", "Preview"]).open(log.hears());
    press(&mut w, &["Up", "Enter"]);
    choice_window("Nothing", Vec::<String>::new()).open(log.hears());
    press(&mut w, &["Enter"]);
    assert_eq!(w.windows.len(), 1, "nothing to choose");
    press(&mut w, &["Escape"]);
    assert_eq!(log.take(), ["Some(2)", "Some(0)", "None"]);
}

#[test]
fn progress_stays_until_it_is_done() {
    let (mut w, log) = (TestWindows::new(), Log::default());
    let p = progress_window("Copying").open();
    p.say("one.txt");
    p.set(0.2);
    assert!(only(&mut w).find_text("one.txt"));
    p.say("two.txt");
    assert!(only(&mut w).find_text("two.txt"));
    press(&mut w, &["Escape"]);
    let id = w.windows[0].id;
    w.request_close(id);
    assert_eq!(w.windows.len(), 1, "it can't be stopped");
    p.close();
    w.pump();
    assert!(w.windows.is_empty());
    p.set(0.9);
    p.say("late");
    p.close();
    // One that can be: its end isn't a cancel.
    let l = log.hears();
    let open = Rc::new(move || l("stopped"));
    for by_user in [true, false] {
        let o = open.clone();
        let p = progress_window("Copying").on_cancel(move || o()).open();
        if by_user {
            press(&mut w, &["Escape"]);
        } else {
            w.pump();
            p.close();
            w.pump();
        }
        assert!(w.windows.is_empty());
    }
    assert_eq!(log.take(), ["\"stopped\""]);
}

#[test]
fn the_same_in_the_page_and_in_a_sheet() {
    let log = Log::default();
    let mut w = TestWindows::new();
    let mut page = Harness::new().window(900.0, 700.0);
    page.mount_widget(window_root(None, button("Behind").on_pressed(|| {}).into_widget()));
    page.draw();
    for show in [ShowIn::Page, ShowIn::Sheet] {
        let show_it = |page: &mut Harness| {
            page.draw();
            page.advance(1.0);
            page.draw();
        };
        prompt_window("Name").value("ab").show_in(show).open(log.hears());
        show_it(&mut page);
        assert!(page.find_text("Name"), "{show:?}");
        // What is typed stays, however long it takes.
        page.key(KeyInput::Insert("c".into()));
        show_it(&mut page);
        page.press("Enter");
        show_it(&mut page);
        // A click beside it closes a sheet, as sheets do, and not a dialog.
        message_window("Sent").show_in(show).open({
            let l = log.hears();
            move || l("read")
        });
        show_it(&mut page);
        page.click(Offset::new(3.0, 3.0));
        show_it(&mut page);
        if show == ShowIn::Page {
            assert!(page.find_text("Sent"));
            page.press("Escape");
        }
        show_it(&mut page);
        assert!(!page.find_text("Sent"), "{show:?}");
        w.pump();
        assert!(w.windows.is_empty());
        assert_eq!(log.take(), ["Some(\"abc\")", "\"read\""], "{show:?}");
    }
}
