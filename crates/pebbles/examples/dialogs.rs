//! The ready-made dialogs: a question with answers of its own, a message, a confirmation that needn't be asked again, a prompt with a check,
//! a choice, progress, and a form that asks before it throws something away. A window on the desktop, in the page or a sheet in a browser.
//!
//! `cargo run -p pebbles --example dialogs` (with `material` or `modern` for the other looks, `dark` for the dark theme)

use std::cell::Cell;
use std::rc::Rc;

use pebbles::prelude::*;

#[derive(Clone, Debug)]
enum Choice {
    Save,
    Discard,
}

thread_local! {
    static LAST: Signal<String> = create_root_signal("Nothing asked yet".to_string());
    static PLACE: Signal<ShowIn> = create_root_signal(ShowIn::Auto);
}

fn say(line: impl Into<String>) {
    LAST.with(|l| l.set(line.into()));
}

fn place() -> ShowIn {
    PLACE.with(|p| p.peek())
}

fn save() {
    dialog_window("Save the changes to Report.md?")
        .text("They are lost when you don't.")
        .icon(DialogIcon::Question)
        .default_button("Save", || Choice::Save)
        .destructive_button("Don't save", || Choice::Discard)
        .cancel_button("Cancel")
        .show_in(place())
        .open(|c| say(format!("Save: {c:?}")));
}

/// What the form holds: the name, and whether it is private.
type Project = (Signal<String>, Signal<bool>);

fn form() {
    let kept: Rc<Cell<Option<Project>>> = Rc::default();
    let (made, typed, read) = (kept.clone(), kept.clone(), kept);
    dialog_window("New project")
        .content(move |_| {
            let (name, private) = (create_signal(String::new()), create_signal(true));
            made.set(Some((name, private)));
            column(vec![
                text_field().label("Name").bind(name).autofocus().into_widget(),
                gap_h(12.0).into_widget(),
                checkbox(private.get())
                    .label("Only for me")
                    .on_changed(move |v| private.set(v))
                    .into_widget(),
            ])
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .main_axis_size(MainAxisSize::Min)
        })
        .changed(move || typed.get().is_some_and(|(n, p)| !n.peek().is_empty() || !p.peek()))
        .default_button("Create", move || read.get().map(|(n, p)| (n.peek(), p.peek())).unwrap_or_default())
        .cancel_button("Cancel")
        .show_in(place())
        .open(|p| say(format!("New project: {p:?}")));
}

fn copy() {
    let p =
        progress_window("Copying 3 files").on_cancel(|| say("Copying was stopped")).show_in(place()).open();
    p.say("Report.md");
    let q = p.clone();
    set_timeout(1, 1.5, move || {
        q.set(0.6);
        q.say("Picture.png");
    });
    set_timeout(2, 3.0, move || p.close());
}

fn open(what: &str) {
    match what {
        "Save" => save(),
        "Message" => message_window("The report was sent")
            .text("Three people got it.")
            .icon(DialogIcon::Success)
            .show_in(place())
            .open(|| say("Read")),
        "Confirm" => confirm_window("Delete 3 files?")
            .text("They can't be brought back.")
            .destructive("Delete")
            .dont_ask_again("delete files")
            .show_in(place())
            .open(|yes| say(format!("Delete: {yes:?}"))),
        "Prompt" => prompt_window("Rename")
            .label("Name")
            .value("Report.md")
            .validate(|s| s.trim().is_empty().then(|| "A name is needed".to_string()))
            .ok("Rename")
            .show_in(place())
            .open(|name| say(format!("Rename: {name:?}"))),
        "Choice" => choice_window("Open with", ["Editor", "Browser", "Preview"])
            .chosen(1)
            .show_in(place())
            .open(|which| say(format!("Open with: {which:?}"))),
        "Progress" => copy(),
        _ => form(),
    }
}

fn page() -> AnyWidget {
    let button_for =
        |w: &'static str| button(w).variant(ButtonVariant::Outline).on_pressed(move || open(w)).into_widget();
    let all = ["Save", "Message", "Confirm", "Prompt", "Choice", "Progress", "Form"];
    let places = [ShowIn::Auto, ShowIn::Window, ShowIn::Page, ShowIn::Sheet];
    let now = PLACE.with(|p| p.get());
    let radios = places.map(|p| {
        radio(p == now).label(format!("{p:?}")).on_selected(move || PLACE.with(|s| s.set(p))).into_widget()
    });
    let gap = || gap_h(16.0).into_widget();
    let kids = vec![
        wrap(all.map(button_for).to_vec()).spacing(8.0).run_spacing(8.0).into_widget(),
        gap(),
        wrap(radios.to_vec()).spacing(16.0).run_spacing(8.0).into_widget(),
        gap(),
        text(LAST.with(|l| l.get())).size(14.0).into_widget(),
    ];
    let content =
        column(kids).cross_axis_alignment(CrossAxisAlignment::Start).main_axis_size(MainAxisSize::Min);
    container().padding(EdgeInsets::all(24.0)).child(content).into_widget()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |a: &str| args.iter().any(|x| x == a);
    let look = if has("material") {
        DesignLanguage::Material
    } else if has("modern") {
        DesignLanguage::Tailwind
    } else {
        DesignLanguage::Default
    };
    set_design(look);
    if has("dark") {
        toggle_theme();
    }
    App::new(component(page)).title("Pebbles: dialogs").size(640.0 as _, 420.0 as _).run()
}
