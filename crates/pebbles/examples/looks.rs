//! The same widgets in Pebbles' three looks: compact, modern and material.
//!
//! `cargo run -p pebbles --example looks` opens a window with a switch between them;
//! `cargo run -p pebbles --example looks -- folder` writes two pictures of each instead.

use pebbles::prelude::*;

const LOOKS: [(&str, DesignLanguage); 3] = [
    ("compact", DesignLanguage::Default),
    ("modern", DesignLanguage::Tailwind),
    ("material", DesignLanguage::Material),
];

fn line(kids: Vec<AnyWidget>) -> AnyWidget {
    wrap(kids).spacing(10.0).run_spacing(10.0).into_widget()
}

fn page() -> AnyWidget {
    column(children![
        line(children![
            button("Save").on_pressed(|| {}),
            button("Cancel").variant(ButtonVariant::Outline).on_pressed(|| {}),
            button("More").variant(ButtonVariant::Secondary).on_pressed(|| {}),
            button("Skip").variant(ButtonVariant::Ghost).on_pressed(|| {}),
            button("Delete").variant(ButtonVariant::Destructive).on_pressed(|| {}),
            icon_button(tabler::PLUS).label("Add").on_pressed(|| {}),
            fab(tabler::PLUS).mini(true).on_pressed(|| {}),
        ]),
        row(children![
            expanded(text_field().label("Name").value("Ada Lovelace").helper("As on the invoice")),
            expanded(text_field().label("Email").placeholder("you@example.com").error("Not an address")),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spacing(12.0),
        line(children![
            select(["Red", "Green"]).width(150.0).placeholder("Colour"),
            segmented(["Day", "Week", "Month"]),
            checkbox(true).label("On"),
            checkbox(false).label("Off"),
            radio(true).label("One"),
            radio(false).label("Two"),
            switch(true),
            switch(false),
        ]),
        line(children![
            badge("New"),
            chip("Chip"),
            choice_chip("Chosen").selected(true),
            avatar("AL"),
            slider(140.0).value(60.0),
            progress(0.6, 140.0),
        ]),
        tabs(0).tab("Overview", text("The first tab."), || {}).tab("Files", text("The second."), || {}).tab(
            "Settings",
            text("The third."),
            || {}
        ),
        row(children![
            expanded(
                card()
                    .title("Card")
                    .description("What it is about")
                    .child(text("Some content."))
                    .footer(button("Open").on_pressed(|| {}))
            ),
            expanded(
                column(children![
                    list_tile("List item").subtitle("With a second line").leading(icon(tabler::USER)),
                    list_tile("Chosen item").selected(true).leading(icon(tabler::CHECK)),
                    alert("Heads up").description("Something to know."),
                ])
                .main_axis_size(MainAxisSize::Min)
                .spacing(6.0)
            ),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spacing(12.0),
        accordion().default_open(0).item("Question", text("Its answer.")).item("Another", text("…")),
        pagination(2, 9),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .main_axis_size(MainAxisSize::Min)
    .spacing(16.0)
    .into_widget()
}

fn more() -> AnyWidget {
    column(children![
        line(children![search_bar().width(220.0), number_stepper(3.0), rating(3.0), kbd("Ctrl K")]),
        line(children![
            input_otp(4),
            filter_chip("Filter").selected(true),
            choice_chip("Off").disabled(true),
            button("Off").disabled(true),
            button("Off").variant(ButtonVariant::Outline).disabled(true),
        ]),
        row(children![
            calendar(|_, _, _| {}).selected(2026, 12, 24),
            container().width(240.0).child(
                column(children![
                    nav_item("Home").icon(tabler::HOME).selected(true),
                    nav_item("Files").icon(tabler::FILE),
                    breadcrumb(vec!["Shop".into(), "Orders".into(), "Order 12".into()]),
                    timeline()
                        .item(timeline_item("Ordered").time("9:00").tone(TimelineTone::Success))
                        .item(timeline_item("Packed").time("9:40")),
                    stat("Orders", "1,284"),
                ])
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .main_axis_size(MainAxisSize::Min)
                .spacing(10.0)
            ),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spacing(20.0),
        table(vec!["Item".into(), "Price".into()]).row(["Tea", "4.00"]).row(["Cake", "5.50"]),
        bottom_nav()
            .item(bottom_nav_item(tabler::HOME, "Home").selected(true))
            .item(bottom_nav_item(tabler::SEARCH, "Search"))
            .item(bottom_nav_item(tabler::USER, "Me")),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .main_axis_size(MainAxisSize::Min)
    .spacing(16.0)
    .into_widget()
}

fn app() -> AnyWidget {
    let now = theme().design;
    let name = LOOKS.iter().find(|(_, l)| *l == now).map_or("compact", |l| l.0);
    let switcher = segmented(LOOKS.map(|(name, _)| name)).value(name).on_changed(|to| {
        if let Some((_, look)) = LOOKS.iter().find(|(n, _)| *n == to) {
            set_design(*look);
        }
    });
    padding(
        EdgeInsets::all(24.0),
        column(children![switcher, page(), more()])
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .main_axis_size(MainAxisSize::Min)
            .spacing(20.0),
    )
    .into_widget()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let background = theme().colors.background;
    if let Some(folder) = std::env::args().nth(1) {
        for (name, look) in LOOKS {
            set_design(look);
            for (part, build) in [("", page as fn() -> AnyWidget), ("-more", more)] {
                let root = padding(EdgeInsets::all(20.0), build()).into_widget();
                let png = pebbles::shell::capture::capture_png(root, 640, 860, background)?;
                std::fs::write(std::path::Path::new(&folder).join(format!("{name}{part}.png")), png)?;
            }
        }
        return Ok(());
    }
    App::new(component(app)).title("Pebbles: three looks").size(720, 900).background(background).run()
}
