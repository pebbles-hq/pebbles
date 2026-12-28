//! Windows of their own, connected with the main one: an inspector that shares its state, a palette that stays over it, a question that blocks it and
//! answers, a splash without the system's frame. Each has its own content and look; the count and the name are signals in all of them, and the
//! palette talks with the main window through two `Port`s.
//!
//! `cargo run -p pebbles --example windows`

use pebbles::prelude::*;

#[derive(Clone, Debug, PartialEq)]
enum Choice {
    Save,
    Discard,
}

thread_local! {
    static COUNT: Signal<i32> = create_root_signal(0);
    static NAME: Signal<String> = create_root_signal("Report".to_string());
    static LOG: Signal<Vec<String>> = create_root_signal(vec!["Nothing happened yet".to_string()]);
}

fn count() -> Signal<i32> {
    COUNT.with(|c| *c)
}

fn name() -> Signal<String> {
    NAME.with(|n| *n)
}

fn say(line: impl Into<String>) {
    LOG.with(|l| l.update(|l| l.push(line.into())));
}

fn body(children: Vec<AnyWidget>) -> AnyWidget {
    let mut spaced = Vec::new();
    for c in children {
        if !spaced.is_empty() {
            spaced.push(gap_h(10.0).into_widget());
        }
        spaced.push(c);
    }
    container()
        .padding(EdgeInsets::all(20.0))
        .child(
            column(spaced).main_axis_size(MainAxisSize::Min).cross_axis_alignment(CrossAxisAlignment::Start),
        )
        .into_widget()
}

fn inspector() -> AnyWidget {
    body(vec![
        text(format!("The count is {}", count().get())).size(16.0).into_widget(),
        button("Add one").on_pressed(|| count().update(|c| *c += 1)).into_widget(),
        text_field().bind(name()).width(200.0).into_widget(),
    ])
}

fn palette(port: &Port<String, i32>) -> AnyWidget {
    let port = *port;
    let heard = port.latest().map_or("nothing yet".to_string(), |n| n.to_string());
    let tool =
        |name: &'static str| button(name).on_pressed(move || port.send(name.to_string())).into_widget();
    body(vec![tool("Pen"), tool("Brush"), text(format!("Heard: {heard}")).size(13.0).into_widget()])
}

fn question() -> AnyWidget {
    let more = create_signal(false);
    let mut lines = vec![
        text("Save the changes to Report.md?").size(16.0).into_widget(),
        text("They are lost when you don't.").size(13.0).into_widget(),
    ];
    if more.get() {
        lines.push(
            text("3 paragraphs were changed,\n1 picture was added,\nthe title is new.")
                .size(13.0)
                .into_widget(),
        );
    }
    lines.push(
        row(vec![
            button("Details")
                .variant(ButtonVariant::Ghost)
                .on_pressed(move || more.update(|m| *m = !*m))
                .into_widget(),
            gap_w(8.0).into_widget(),
            button("Don't save")
                .variant(ButtonVariant::Outline)
                .on_pressed(|| answer(Choice::Discard))
                .into_widget(),
            gap_w(8.0).into_widget(),
            button("Save").on_pressed(|| answer(Choice::Save)).autofocus().into_widget(),
        ])
        .main_axis_size(MainAxisSize::Min)
        .into_widget(),
    );
    body(lines)
}

fn splash() -> AnyWidget {
    let run = Gradient::css_linear(
        135.0,
        vec![(None, Color::from_rgb8(37, 99, 235)), (None, Color::from_rgb8(219, 39, 119))],
    );
    let inside = body(vec![
        text("No frame, any look").size(20.0).color(Color::WHITE).into_widget(),
        button("Close").on_pressed(|| close_window(this_window())).into_widget(),
    ]);
    container().decoration(BoxDecoration::new().gradient(run)).child(inside).into_widget()
}

fn open(what: &str) {
    match what {
        "Inspector" => {
            window(component(inspector)).title("Inspector").size(260, 190).remember("inspector").open();
        }
        "Palette" => {
            let (mine, theirs) = ports::<i32, String>();
            mine.on(move |tool| {
                say(format!("The palette chose {tool}"));
                mine.send(count().peek());
            });
            let content = component_props(palette, theirs);
            window(content)
                .title("Palette")
                .kind(WindowKind::Tool)
                .size(160, 190)
                .placement(Placement::At(40, 40))
                .open();
        }
        "Ask" => {
            window(component(question))
                .title("Report.md")
                .kind(WindowKind::Dialog)
                .blocks(Blocks::Owner)
                .resizable(false)
                .size(480, 400)
                .fit_content()
                .open_for(|c: Option<Choice>| match c {
                    Some(c) => say(format!("The answer is {c:?}")),
                    None => say("Closed without an answer"),
                });
        }
        _ => {
            window(component(splash))
                .title("Splash")
                .decorations(false)
                .owner(this_window())
                .size(280, 130)
                .fit_content()
                .open();
        }
    }
}

fn main_window() -> AnyWidget {
    let lines = LOG.with(|l| l.get());
    let mut children = vec![
        text(format!("The count is {}, the name {}", count().get(), name().get())).size(16.0).into_widget(),
    ];
    children.extend(
        ["Inspector", "Palette", "Ask", "Splash"]
            .map(|w| button(w).on_pressed(move || open(w)).into_widget()),
    );
    children.extend(lines.iter().rev().take(4).map(|l| text(l.clone()).size(13.0).into_widget()));
    body(children)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::new(component(main_window)).title("Pebbles: windows").size(560.0 as _, 420.0 as _).run()
}
