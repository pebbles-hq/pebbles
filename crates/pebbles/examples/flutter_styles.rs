//! Styling as Flutter names it, in plain Pebbles code.
//!
//! `cargo run -p pebbles --example flutter_styles` opens a window;
//! `cargo run -p pebbles --example flutter_styles -- out.png` writes a picture instead.

use pebbles::prelude::*;

/// `TextStyle`: one value for a text, a span, a paragraph or a whole subtree.
fn text_styles() -> AnyWidget {
    let c = theme().colors;
    let base = TextStyle::new().font_size(18.0).height(1.5);
    let link = TextStyle::new().color(c.primary).decoration(TextDecoration::UNDERLINE);
    let sale = TextStyle::new()
        .font_size(28.0)
        .font_weight(FontWeight::BOLD)
        .font_style(FontStyle::Italic)
        .letter_spacing(1.0)
        .shadows([TextShadow { offset: Offset::new(2.0, 3.0), blur_sigma: 2.0, color: c.primary }]);
    let typo = TextStyle::new()
        .decoration(TextDecoration::UNDERLINE)
        .decoration_style(TextDecorationStyle::Wavy)
        .decoration_color(palette::RED)
        .decoration_thickness(1.5);
    let both = TextDecoration::combine(&[TextDecoration::OVERLINE, TextDecoration::LINE_THROUGH]);
    let mark = TextStyle::new().background_color(Color::from_rgb8(0xFD, 0xE0, 0x47)).color(palette::BLACK);
    let prices = TextStyle::new().font_features([FontFeature { tag: *b"tnum", value: 1 }]).word_spacing(12.0);

    let lines = column(children![
        text("Summer sale").text_style(&sale),
        text_rich(vec![
            span("A paragraph with "),
            span("a link").text_style(&link),
            span(", a "),
            span("mispeled").text_style(&typo),
            span(" word and a "),
            span("marked").text_style(&mark),
            span(" one."),
        ]),
        text("Overline and line-through together").text_style(&TextStyle::new().decoration(both)),
        text("12.50 111.00 98.75").text_style(&prices),
        text("Font not found, the next one is taken").text_style(
            &TextStyle::new().font_family("Not installed").font_family_fallback(["Lora", "Inter"]),
        ),
        text("Its own size, the rest from around it").text_style(&TextStyle::new().font_size(13.0)),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .main_axis_size(MainAxisSize::Min)
    .spacing(10.0);
    default_text_style(lines).text_style(&base).into_widget()
}

fn app() -> AnyWidget {
    padding(EdgeInsets::all(28.0), text_styles()).into_widget()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let background = theme().colors.background;
    if let Some(out) = std::env::args().nth(1) {
        let png = pebbles::shell::capture::capture_png(component(app).into_widget(), 560, 330, background)?;
        std::fs::write(out, png)?;
        return Ok(());
    }
    App::new(component(app))
        .title("Pebbles: styles as in Flutter")
        .size(560, 330)
        .background(background)
        .run()
}
