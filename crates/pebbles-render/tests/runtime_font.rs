//! `register_runtime_font`: fonts registered while running reach every text environment through its next `poll_fonts`.
use pebbles_render::{TextEnv, builtin_fonts, register_runtime_font};

#[test]
fn runtime_font_is_merged_once_per_environment() {
    let mut env = TextEnv::new();
    assert!(!env.poll_fonts(), "nothing registered yet");
    register_runtime_font(builtin_fonts()[0].1.to_vec());
    register_runtime_font(vec![0u8; 64]); // not a font: ignored
    assert!(env.poll_fonts(), "the new font changes the set");
    assert!(!env.poll_fonts(), "merged once");
    assert!(TextEnv::new().poll_fonts(), "a later environment merges it too");
}

#[test]
fn family_names_come_from_the_file() {
    assert_eq!(pebbles_render::font_family_names(builtin_fonts()[0].1), ["Inter Variable"]);
    assert!(pebbles_render::font_family_names(&[0u8; 64]).is_empty());
}
