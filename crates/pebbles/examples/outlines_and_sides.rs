//! What a box can have beside its fill and border: an outline that keeps its distance, sides of their own around round corners, and
//! several backgrounds.
//!
//! `cargo run -p pebbles --example outlines_and_sides` opens a window; with a file name it writes a picture instead.

use pebbles::prelude::*;

const SIZE: (u32, u32) = (980, 640);

fn page() -> AnyWidget {
    let rgb = Color::from_rgb8;
    let (blue, pink, green, amber) =
        (rgb(37, 99, 235), rgb(219, 39, 119), rgb(22, 163, 74), rgb(217, 119, 6));
    let line = |c: Color, w: f64| BorderSide::new(c, w);
    let box_of = |r: f64| BoxDecoration::new().color(rgb(241, 245, 249)).radius(BorderRadius::circular(r));
    let four = |w: f64| Border::only(line(blue, w), line(pink, w), line(green, w), line(amber, w));
    let fade =
        |angle: f64, from: Color, to: Color| Gradient::css_linear(angle, vec![(None, from), (None, to)]);
    let clear = |c: Color| c.with_alpha(0.0);
    let boxes = [
        // Outlines.
        box_of(12.0).outline(line(blue, 2.0), 2.0),
        box_of(12.0).outline(line(blue, 4.0), 6.0),
        box_of(3.0).outline(line(blue, 3.0), 8.0),
        box_of(0.0).outline(line(blue, 3.0), 4.0),
        box_of(16.0).border(Border::new(pink, 2.0)).outline(line(blue, 2.0), -8.0),
        box_of(12.0).outline(line(blue, 3.0).style(BorderStyle::Dashed), 5.0),
        // Sides of four colours.
        box_of(20.0).border(four(1.0)),
        box_of(20.0).border(four(8.0)),
        box_of(45.0).border(four(8.0)),
        box_of(0.0).border(four(10.0)),
        box_of(12.0).border(four(20.0)),
        box_of(20.0).border(Border::only(
            line(blue, 8.0).style(BorderStyle::Dashed),
            line(pink, 8.0),
            line(green, 8.0).style(BorderStyle::Dotted),
            line(amber, 9.0).style(BorderStyle::Double),
        )),
        // Sides of four widths.
        box_of(20.0).border(Border::only(
            line(blue, 2.0),
            line(blue, 6.0),
            line(blue, 12.0),
            line(blue, 20.0),
        )),
        box_of(20.0).border(Border::only(
            line(blue, 2.0),
            line(pink, 6.0),
            line(green, 12.0),
            line(amber, 20.0),
        )),
        box_of(16.0).border(Border::only(
            BorderSide::NONE,
            BorderSide::NONE,
            BorderSide::NONE,
            line(blue, 6.0),
        )),
        box_of(16.0).border(Border::only(
            BorderSide::NONE,
            BorderSide::NONE,
            line(blue, 4.0),
            BorderSide::NONE,
        )),
        box_of(20.0).border(Border::only(
            line(blue.with_alpha(0.5), 10.0),
            line(pink.with_alpha(0.5), 10.0),
            line(blue.with_alpha(0.5), 10.0),
            line(pink.with_alpha(0.5), 10.0),
        )),
        box_of(20.0).corner_shape(CornerShape::Cut).border(four(8.0)).outline(line(blue, 2.0), 4.0),
        // Several backgrounds.
        box_of(12.0)
            .background(Background::gradient(fade(90.0, blue, clear(blue))))
            .background(Background::gradient(fade(0.0, pink, clear(pink)))),
        box_of(12.0).color(amber).background(Background::color(blue).blend(BlendMode::Multiply)),
        box_of(12.0).gradient(fade(90.0, blue, pink)).background(Background::gradient(fade(
            180.0,
            Color::WHITE,
            clear(Color::WHITE),
        ))),
    ];
    let kids: Vec<AnyWidget> = boxes
        .into_iter()
        .enumerate()
        .map(|(i, d)| {
            Positioned::new(container().width(110.0).height(90.0).decoration(d))
                .left(25.0 + (i % 6) as f64 * 160.0)
                .top(35.0 + (i / 6) as f64 * 150.0)
                .into_widget()
        })
        .collect();
    container()
        .width(f64::from(SIZE.0))
        .height(f64::from(SIZE.1))
        .color(Color::WHITE)
        .child(stack(kids))
        .into_widget()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if let Some(file) = std::env::args().nth(1) {
        std::fs::write(file, pebbles::shell::capture::capture_png(page(), SIZE.0, SIZE.1, Color::WHITE)?)?;
        return Ok(());
    }
    App::new(component(page))
        .title("Pebbles: outlines, sides and backgrounds")
        .size(f64::from(SIZE.0) as _, f64::from(SIZE.1) as _)
        .background(Color::WHITE)
        .run()
}
