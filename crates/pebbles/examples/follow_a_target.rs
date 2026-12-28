//! Menus that follow their buttons with a `LayerLink`: the buttons lie on a page that is scaled and turned, the menus in a layer over it,
//! beside their buttons, on the other side and pushed inside where there is no room.
//!
//! `cargo run -p pebbles --example follow_a_target` opens a window; with a file name it writes a picture instead.

use pebbles::prelude::*;

const SIZE: (u32, u32) = (760, 420);

fn page() -> AnyWidget {
    let (ink, line) = (Color::from_rgb8(15, 23, 42), Color::from_rgb8(203, 213, 225));
    let panel = |c: Color| {
        BoxDecoration::new()
            .color(c)
            .radius(BorderRadius::circular(6.0))
            .border(Border::new(line, 1.0))
            .shadow(BoxShadow::css(Color::from_rgba8(0, 0, 0, 40), Offset::new(0.0, 6.0), 14.0, 0.0))
    };
    let button = |link: &LayerLink, name: &str| {
        let face = container()
            .padding(EdgeInsets::symmetric(12.0, 6.0))
            .decoration(
                BoxDecoration::new().color(Color::from_rgb8(37, 99, 235)).radius(BorderRadius::circular(6.0)),
            )
            .child(text(name).size(13.0).color(Color::WHITE));
        composited_transform_target(link, face)
    };
    let menu = |link: &LayerLink| {
        let rows = ["Rename", "Duplicate", "Delete"].map(|t| {
            container()
                .padding(EdgeInsets::symmetric(12.0, 5.0))
                .child(text(t).size(13.0).color(ink))
                .into_widget()
        });
        let list = column(rows.to_vec())
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .main_axis_size(MainAxisSize::Min);
        composited_transform_follower(link, container().decoration(panel(Color::WHITE)).child(list))
            .target_anchor(Alignment::BOTTOM_LEFT)
            .offset(Offset::new(0.0, 4.0))
    };
    let links: Vec<LayerLink> = (0..4).map(|_| LayerLink::new()).collect();
    let at = |x: f64, y: f64, w: AnyWidget| Positioned::new(w).left(x).top(y).into_widget();
    let turned = Transform::rotate(0.2, button(&links[1], "Turned")).into_widget();
    let sheet = stack(vec![
        Positioned::fill(container().color(Color::from_rgb8(241, 245, 249))).into_widget(),
        at(20.0, 20.0, button(&links[0], "One and a half times").into_widget()),
        at(230.0, 40.0, turned),
        at(30.0, 235.0, button(&links[2], "No room below").into_widget()),
        at(455.0, 60.0, button(&links[3], "Edge").into_widget()),
    ]);
    let zoomed = transform(Affine::scale(1.5), sheet).alignment(Alignment::TOP_LEFT);
    let menus = links.iter().map(menu).enumerate().map(|(i, m)| match i {
        1 => m.into_widget(),
        _ => m.keep_inside(8.0).into_widget(),
    });
    stack(vec![
        Positioned::fill(zoomed).into_widget(),
        Positioned::fill(stack(menus.collect::<Vec<AnyWidget>>())).into_widget(),
    ])
    .into_widget()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if let Some(file) = std::env::args().nth(1) {
        std::fs::write(file, pebbles::shell::capture::capture_png(page(), SIZE.0, SIZE.1, Color::WHITE)?)?;
        return Ok(());
    }
    App::new(component(page))
        .title("Pebbles: menus that follow their buttons")
        .size(f64::from(SIZE.0) as _, f64::from(SIZE.1) as _)
        .background(Color::WHITE)
        .run()
}
