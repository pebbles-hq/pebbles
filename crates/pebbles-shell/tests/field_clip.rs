//! A one-line field draws nothing of a value longer than itself outside its box. Needs a GPU (`--ignored`; lavapipe does).

#![cfg(not(target_family = "wasm"))]

use pebbles_core::{IntoWidget, Ui};
use pebbles_foundation::{Alignment, Size, palette};
use pebbles_render::{Scene, TextEnv};
use pebbles_shell::capture::OffscreenCapture;
use pebbles_widgets::{OverlayHost, View, align, container, text_field};

#[test]
#[ignore = "gpu"]
fn a_long_value_is_cut_at_the_fields_edge() {
    let Ok(mut gpu) = OffscreenCapture::new() else { return };
    pebbles_widgets::overlay::init();
    pebbles_core::focus::init();
    let (w, h) = (400u32, 60u32);
    let mut ui = Ui::new();
    ui.make_current();
    let field = container()
        .width(160.0)
        .child(text_field().value("a value that is a good deal longer than its field"));
    ui.mount_root(
        View::new(palette::WHITE, OverlayHost::wrap(align(Alignment::TOP_LEFT, field).into_widget()))
            .into_widget(),
    );
    let (mut env, mut scene) = (TextEnv::new(), Scene::new());
    for _ in 0..3 {
        ui.rebuild_if_dirty();
        ui.layout(&mut env, Size::new(f64::from(w), f64::from(h)));
    }
    ui.paint(&mut env, &mut scene);
    let px = gpu.render_scene(&scene, w, h, palette::WHITE).expect("render");
    let dark = |x: u32| (0..h).filter(|y| px[((y * w + x) * 4) as usize] < 128).count();
    assert!((20..150).any(|x| dark(x) > 0), "the value is drawn");
    let past: usize = (162..w).map(dark).sum();
    assert_eq!(past, 0, "{past} dark pixels to the right of the field");
}
