//! Corners that aren't round: smooth, cut, scooped, notched and what lies between (CSS `corner-shape`), each with a line, a thick
//! line, dashes, a gradient, shadows out of and into the box, and four different corners.
//!
//! `cargo run -p pebbles --example corner_shapes` opens a window; with a file name it writes a picture instead.

use pebbles::prelude::*;

const SIZE: (u32, u32) = (1120, 780);

fn page() -> AnyWidget {
    let (blue, pink) = (Color::from_rgb8(37, 99, 235), Color::from_rgb8(219, 39, 119));
    let dark = |a: u8| Color::from_rgba8(0, 0, 0, a);
    let shapes = [
        CornerShape::Round,
        CornerShape::Smooth,
        CornerShape::Superellipse(4.0),
        CornerShape::Cut,
        CornerShape::Scoop,
        CornerShape::Notch,
    ];
    let all = BorderRadius::circular(30.0);
    let boxes = |shape: CornerShape| {
        let base =
            || BoxDecoration::new().color(Color::from_rgb8(241, 245, 249)).radius(all).corner_shape(shape);
        [
            base().color(blue),
            base().border(Border::new(blue, 1.0)),
            base().border(Border::new(blue, 8.0)),
            base().border(Border::all(BorderSide::new(blue, 3.0).style(BorderStyle::Dashed))),
            base().gradient(Gradient::css_linear(90.0, vec![(None, blue), (None, pink)])),
            base().color(Color::WHITE).shadow(BoxShadow::css(dark(110), Offset::new(0.0, 6.0), 12.0, 0.0)),
            base().shadow(BoxShadow::css(dark(130), Offset::new(0.0, 4.0), 10.0, 0.0).inset()),
            base().color(pink).radius(BorderRadius::only(0.0, 12.0, 45.0, 24.0)),
        ]
    };
    let place = |(row, shape): (usize, CornerShape)| {
        boxes(shape).into_iter().enumerate().map(move |(i, d)| {
            Positioned::new(container().width(110.0).height(90.0).decoration(d))
                .left(20.0 + i as f64 * 137.0)
                .top(25.0 + row as f64 * 125.0)
                .into_widget()
        })
    };
    let kids: Vec<AnyWidget> = shapes.into_iter().enumerate().flat_map(place).collect();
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
        .title("Pebbles: corner shapes")
        .size(f64::from(SIZE.0) as _, f64::from(SIZE.1) as _)
        .background(Color::WHITE)
        .run()
}
