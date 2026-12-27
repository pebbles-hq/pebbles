//! What a box can have in Pebbles that Flutter's `BoxDecoration` doesn't: a shadow that falls into it, and a border in
//! a gradient, and text in a gradient and with a line round it. Dashed, dotted and double lines are in `border_styles`.
//!
//! `cargo run -p pebbles --example beyond_flutter` opens a window; with a file name it writes a picture instead.

use pebbles::prelude::*;

const SIZE: (u32, u32) = (820, 540);

fn page() -> AnyWidget {
    let (blue, pink) = (Color::from_rgb8(37, 99, 235), Color::from_rgb8(219, 39, 119));
    let dark = |a: u8| Color::from_rgba8(0, 0, 0, a);
    let base = || BoxDecoration::new().color(Color::from_rgb8(241, 245, 249));
    let inner = |a, x, y, blur, spread| BoxShadow::css(dark(a), Offset::new(x, y), blur, spread).inset();
    let fade = || Gradient::css_linear(90.0, vec![(None, blue), (None, pink)]);
    let line = |w| Border::new(blue, w);
    let boxes = [
        // A pressed-in field, a soft hollow, a hard edge, one under a border, one beside a shadow outside.
        base().shadow(inner(64, 0.0, 2.0, 4.0, 0.0)),
        base().shadow(inner(90, 0.0, 0.0, 16.0, 2.0)).radius(BorderRadius::circular(16.0)),
        base().shadow(inner(120, 6.0, 6.0, 0.0, 0.0)),
        base().shadow(inner(120, 0.0, 4.0, 8.0, 0.0)).border(line(4.0)).radius(BorderRadius::circular(16.0)),
        base()
            .shadow(BoxShadow::css(dark(60), Offset::new(0.0, 6.0), 12.0, 0.0))
            .shadow(inner(80, 0.0, -4.0, 6.0, 0.0))
            .radius(BorderRadius::circular(12.0)),
        // A gradient along a line: square, round, dashed, on one side.
        base().border(line(4.0)).border_gradient(fade()),
        base().border(line(4.0)).border_gradient(fade()).radius(BorderRadius::circular(20.0)),
        base()
            .border(Border::all(BorderSide::new(blue, 4.0).style(BorderStyle::Dashed)))
            .border_gradient(fade())
            .radius(BorderRadius::circular(20.0)),
        base()
            .border(Border::only(
                BorderSide::NONE,
                BorderSide::NONE,
                BorderSide::new(blue, 6.0),
                BorderSide::NONE,
            ))
            .border_gradient(fade()),
        base().border(line(3.0)).border_gradient(fade()).shape(BoxShape::Circle),
    ];
    let place = |(i, d): (usize, BoxDecoration)| {
        Positioned::new(container().width(120.0).height(90.0).decoration(d))
            .left(30.0 + (i % 5) as f64 * 158.0)
            .top(40.0 + (i / 5) as f64 * 140.0)
            .into_widget()
    };
    // Text in a gradient: over its box, with its line, on two lines, one word, over a shadow.
    let big = |t: &str| text(t).size(28.0).weight(700.0);
    let shade = TextShadow { offset: Offset::new(0.0, 3.0), blur_sigma: 3.0, color: dark(70) };
    let words = [
        big("Gradient").gradient(fade()).into_widget(),
        big("With line").underline().gradient(fade()).into_widget(),
        big("Down two lines")
            .gradient(Gradient::css_linear(180.0, vec![(None, blue), (None, pink)]))
            .into_widget(),
        text_rich(vec![span("Only "), span("one").gradient(fade()), span(" word")])
            .size(28.0)
            .weight(700.0)
            .into_widget(),
        text("Shadow")
            .text_style(
                &TextStyle::new()
                    .font_size(28.0)
                    .font_weight(FontWeight::W700)
                    .gradient(fade())
                    .shadows(vec![shade]),
            )
            .into_widget(),
    ];
    // A line round the letters: over them, under them, alone, with a gradient, one word.
    let huge = |t: &str| text(t).size(40.0).weight(800.0);
    let lined = [
        huge("Over").color(pink).stroke(TextStroke::new(2.0, blue)).into_widget(),
        huge("Under").color(pink).stroke(TextStroke::new(6.0, blue).behind()).into_widget(),
        huge("Alone").color(Color::TRANSPARENT).stroke(TextStroke::new(1.5, blue)).into_widget(),
        huge("Fade").gradient(fade()).stroke(TextStroke::new(5.0, dark(255)).behind()).into_widget(),
        text_rich(vec![span("a "), span("word").stroke(TextStroke::new(1.0, pink))])
            .size(34.0)
            .weight(700.0)
            .into_widget(),
    ];
    let line = |top: f64| {
        move |(i, w): (usize, AnyWidget)| {
            Positioned::new(container().width(150.0).child(w))
                .left(30.0 + i as f64 * 158.0)
                .top(top)
                .into_widget()
        }
    };
    let mut all: Vec<AnyWidget> = boxes.into_iter().enumerate().map(place).collect();
    all.extend(words.into_iter().enumerate().map(line(330.0)));
    all.extend(lined.into_iter().enumerate().map(line(430.0)));
    stack(all).into_widget()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if let Some(file) = std::env::args().nth(1) {
        std::fs::write(file, pebbles::shell::capture::capture_png(page(), SIZE.0, SIZE.1, Color::WHITE)?)?;
        return Ok(());
    }
    App::new(component(page))
        .title("Pebbles: beyond Flutter")
        .size(f64::from(SIZE.0) as _, f64::from(SIZE.1) as _)
        .background(Color::WHITE)
        .run()
}
