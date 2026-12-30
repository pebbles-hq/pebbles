//! The widgets of Flutter's catalogue that came last: a wheel, pages with dots, a field that suggests, a slider with marks and its value,
//! a ring that fills, a box that follows its content, a bar that becomes a column, squared paper.
//!
//! `cargo run -p pebbles --example flutter_catalogue`

use pebbles::prelude::*;

fn part(title: &'static str, w: f64, child: impl IntoWidget) -> AnyWidget {
    column(children![text(title).size(12.0).semibold(), gap_h(8.0), container().width(w).child(child)])
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .main_axis_size(MainAxisSize::Min)
        .into_widget()
}

fn page() -> impl IntoWidget {
    let open = create_signal(false);
    let page = create_signal(0usize);
    let pages = use_carousel_controller();
    let c = theme().colors;
    let tile = |i: usize| {
        let c = theme().colors;
        center(text(format!("Page {}", i + 1)).size(18.0).semibold().color(c.primary_foreground))
    };
    let left = column(children![
        part("Wheel", 120.0, wheel_picker((0..24).map(|h| format!("{h:02}"))).selected(9).label("Hour")),
        part("Ring", 56.0, tween_animation_builder(0.7, |v| spinner(48.0).value(v)).begin(0.0).duration(0.8)),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .spacing(24.0);
    let middle = column(children![
        part(
            "Slider with marks and value",
            260.0,
            slider(260.0).max(10.0).value(6.0).ticks(true).value_label(|v| format!("{v:.0} km")).autofocus(),
        ),
        part(
            "Autocomplete",
            260.0,
            autocomplete(["Lisbon", "London", "Lyon", "Paris"]).placeholder("City").width(260.0)
        ),
        part(
            "Pages",
            260.0,
            column(children![
                container()
                    .height(110.0)
                    .color(c.primary)
                    .child(page_view(4, tile).controller(pages).on_page_changed(move |i| page.set(i))),
                gap_h(6.0),
                page_indicator(4, page.get()).on_select(move |i| pages.jump(i)),
            ]),
        ),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .spacing(24.0);
    let more =
        "The box goes to its new height, the text is there at once. ".repeat(if open.get() { 4 } else { 1 });
    let right = column(children![
        part(
            "Box that follows its content",
            240.0,
            animated_size(
                column(children![
                    text(more).size(13.0),
                    button(if open.get() { "Less" } else { "More" })
                        .on_pressed(move || open.update(|o| *o = !*o))
                ])
                .spacing(8.0)
            ),
        ),
        part(
            "Bar with room",
            240.0,
            overflow_bar(children![button("Cancel"), button("Save")])
                .spacing(8.0)
                .alignment(MainAxisAlignment::End)
        ),
        part(
            "The same bar without",
            130.0,
            overflow_bar(children![button("Cancel"), button("Save changes")])
                .spacing(8.0)
                .overflow_spacing(6.0)
                .overflow_alignment(CrossAxisAlignment::End),
        ),
        part("Squared paper", 200.0, grid_paper(container().height(80.0).color(c.muted))),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .spacing(24.0);
    container().padding(EdgeInsets::all(28.0)).child(
        row(children![left, middle, right]).cross_axis_alignment(CrossAxisAlignment::Start).spacing(40.0),
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let background = theme().colors.background;
    if let Some(out) = std::env::args().nth(1) {
        let png = pebbles::shell::capture::capture_png(component(page).into_widget(), 860, 520, background)?;
        std::fs::write(out, png)?;
        return Ok(());
    }
    App::new(component(page)).title("Flutter's catalogue").size(860, 520).background(background).run()
}
