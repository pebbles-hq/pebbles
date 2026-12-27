//! Solid, dashed, dotted and double borders: each at 1, 2, 4 and 8 px, square, rounded and on some sides only.
//!
//! `cargo run -p pebbles --example border_styles` opens a window; with a file name it writes a picture instead.

use pebbles::prelude::*;

const STYLES: [BorderStyle; 4] =
    [BorderStyle::Solid, BorderStyle::Dashed, BorderStyle::Dotted, BorderStyle::Double];
const SIZE: (u32, u32) = (820, 640);

fn page() -> AnyWidget {
    let blue = Color::from_rgb8(37, 99, 235);
    let mut boxes = Vec::new();
    for (row, style) in STYLES.into_iter().enumerate() {
        for (col, width) in [1.0, 2.0, 4.0, 8.0].into_iter().enumerate() {
            for (kind, radius) in [0.0, 16.0].into_iter().enumerate() {
                let side = BorderSide::new(blue, width).style(style);
                let d = BoxDecoration::new().border(Border::all(side)).radius(BorderRadius::circular(radius));
                boxes.push((20 + col * 200 + kind * 95, 20 + row * 120, 83.0, 41.0, d));
            }
            // The top and the left side only.
            let side = BorderSide::new(blue, width).style(style);
            let some = Border::only(side, BorderSide::NONE, BorderSide::NONE, side);
            boxes.push((20 + col * 200, 75 + row * 120, 151.0, 37.0, BoxDecoration::new().border(some)));
        }
    }
    let place = |(x, y, w, h, d): (usize, usize, f64, f64, BoxDecoration)| {
        Positioned::new(container().width(w).height(h).decoration(d))
            .left(x as f64)
            .top(y as f64)
            .into_widget()
    };
    stack(boxes.into_iter().map(place).collect::<Vec<_>>()).into_widget()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if let Some(file) = std::env::args().nth(1) {
        std::fs::write(file, pebbles::shell::capture::capture_png(page(), SIZE.0, SIZE.1, Color::WHITE)?)?;
        return Ok(());
    }
    App::new(component(page))
        .title("Pebbles: border styles")
        .size(f64::from(SIZE.0) as _, f64::from(SIZE.1) as _)
        .background(Color::WHITE)
        .run()
}
