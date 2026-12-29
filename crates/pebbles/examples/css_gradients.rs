//! The three gradients as CSS has them: along a line, out of a point, and around one. The last two follow the shape of their box.
//!
//! `cargo run -p pebbles --example css_gradients` opens a window; with a file name it writes a picture instead.

use pebbles::prelude::*;

const SIZE: (u32, u32) = (820, 380);

fn page() -> AnyWidget {
    let rgb = Color::from_rgb8;
    let (blue, pink, amber) = (rgb(37, 99, 235), rgb(219, 39, 119), rgb(217, 119, 6));
    let mid = (0.5, 0.5);
    let two = || vec![(None, blue), (None, pink)];
    let three = || vec![(Some(0.0), blue), (Some(0.3), amber), (Some(1.0), pink)];
    let round = || vec![(None, blue), (None, pink), (None, blue)];
    let of = |g: Gradient| BoxDecoration::new().gradient(g).radius(BorderRadius::circular(12.0));
    let boxes = [
        of(Gradient::css_radial(mid, mid, two())),
        of(Gradient::css_radial(mid, (0.7, 0.7), three())),
        of(Gradient::css_radial((0.0, 0.0), (1.0, 1.0), two())),
        of(Gradient::css_radial((0.8, 0.3), (0.2, 0.6), two())),
        of(Gradient::css_conic(0.0, mid, two())),
        of(Gradient::css_conic(90.0, mid, round())),
        of(Gradient::css_conic(45.0, (0.25, 0.75), three())),
        BoxDecoration::new()
            .color(rgb(241, 245, 249))
            .radius(BorderRadius::circular(12.0))
            .border(Border::new(blue, 6.0))
            .border_gradient(Gradient::css_conic(0.0, mid, round())),
    ];
    let kids: Vec<AnyWidget> = boxes
        .into_iter()
        .enumerate()
        .map(|(i, d)| {
            Positioned::new(container().width(160.0).height(100.0).decoration(d))
                .left(20.0 + (i % 4) as f64 * 200.0)
                .top(30.0 + (i / 4) as f64 * 170.0)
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
        .title("Pebbles: gradients")
        .size(f64::from(SIZE.0) as _, f64::from(SIZE.1) as _)
        .background(Color::WHITE)
        .run()
}
