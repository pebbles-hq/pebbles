//! Bundled font families and family discovery.
//!
//! Every [`TextEnv`](crate::TextEnv) registers a small set of OFL-licensed
//! families embedded in the binary (see `assets/fonts/`) **plus** the fonts
//! installed on the host when the environment scans them (see
//! `TextEnv::with_system_fonts`). Query them with [`available_families`]/[`has_family`], and
//! apply one to text with
//! `Style::font_family(...)` / `ParagraphStyle::font_family(...)`.

use std::sync::{OnceLock, RwLock};

/// The families embedded in the binary (SIL OFL 1.1 — licenses in
/// `assets/fonts/*-OFL.txt`). Registered in this order, so they take
/// precedence over same-named system fonts.
pub const BUILTIN_FAMILIES: &[&str] = &["Inter", "JetBrains Mono", "Space Grotesk", "Lora"];

/// The default UI font when text specifies no family. It MUST be a bundled family
/// (not a generic like "sans-serif") so text renders on every platform — on web
/// and mobile there is no system-font fallback, so an unresolved generic family
/// produces NO glyphs (the "icons render but text is missing" web bug). This is
/// the same choice Flutter makes by bundling a default font.
pub const DEFAULT_FAMILY: &str = "Inter";

/// The embedded font files. A `static` (not a promoted constant) so the bytes have ONE
/// address: a constant may be materialized per codegen unit, which would duplicate megabytes
/// of font data and break the registry's zero-copy sharing (03 §3.3.2).
static BUILTIN_FONTS: [(&str, &[u8]); 6] = [
    ("Inter", include_bytes!("../assets/fonts/InterVariable.ttf")),
    ("Inter", include_bytes!("../assets/fonts/InterVariable-Italic.ttf")),
    ("JetBrains Mono", include_bytes!("../assets/fonts/JetBrainsMono[wght].ttf")),
    ("JetBrains Mono", include_bytes!("../assets/fonts/JetBrainsMono-Italic[wght].ttf")),
    ("Space Grotesk", include_bytes!("../assets/fonts/SpaceGrotesk[wght].ttf")),
    ("Lora", include_bytes!("../assets/fonts/Lora[wght].ttf")),
];

/// Built-in font files: `(family name, bytes)`.
pub fn builtin_fonts() -> &'static [(&'static str, &'static [u8])] {
    &BUILTIN_FONTS
}

/// User fonts registered via `App::font` (F4): raw `'static` bytes, applied by every
/// [`TextEnv`](crate::TextEnv) so all windows (each own a `TextEnv`) see the family.
static USER_FONTS: OnceLock<RwLock<Vec<&'static [u8]>>> = OnceLock::new();

fn user_fonts() -> &'static RwLock<Vec<&'static [u8]>> {
    USER_FONTS.get_or_init(|| RwLock::new(Vec::new()))
}

/// Register user-supplied font bytes globally (F4). The bytes are `&'static` so they
/// outlive every window's collection. Call before `App::run` (via `App::font`); the
/// font's own metadata family name is what `style().font_family("…")` then matches.
/// Runtime (post-startup) loading is v2 (§J).
pub fn register_user_font(bytes: &'static [u8]) {
    user_fonts().write().expect("user-font registry lock poisoned (a prior panic held it)").push(bytes);
}

/// The `App::font` bytes registered so far (each `TextEnv` builds its registry from them).
pub(crate) fn user_fonts_snapshot() -> Vec<&'static [u8]> {
    user_fonts().read().expect("user-font registry lock poisoned (a prior panic held it)").clone()
}

/// Fonts registered after start-up (`register_runtime_font`): shared bytes, appended only. Every [`TextEnv`](crate::TextEnv)
/// merges the ones it has not seen in its next `poll_fonts` (the runner polls once per frame).
static RUNTIME_FONTS: OnceLock<RwLock<Vec<std::sync::Arc<Vec<u8>>>>> = OnceLock::new();

fn runtime_fonts() -> &'static RwLock<Vec<std::sync::Arc<Vec<u8>>>> {
    RUNTIME_FONTS.get_or_init(|| RwLock::new(Vec::new()))
}

/// Register font bytes while the app runs (a font the user imported or downloaded). Unlike [`register_user_font`] the bytes
/// are owned (kept for the process lifetime: fonts are few), and each window's text environment picks them up on its next
/// `poll_fonts`; wake the UI after calling this (set a signal) so a frame runs. Bytes that aren't a font are ignored then.
pub fn register_runtime_font(bytes: Vec<u8>) {
    runtime_fonts()
        .write()
        .expect("runtime-font registry lock poisoned (a prior panic held it)")
        .push(std::sync::Arc::new(bytes));
}

/// The family names a font file declares (empty when the bytes aren't a TrueType/OpenType font): what
/// `font_family("…")` must be to draw with it. Parses the file's name table only.
pub fn font_family_names(bytes: &[u8]) -> Vec<String> {
    let mut db = cosmic_text::fontdb::Database::new();
    db.load_font_data(bytes.to_vec());
    let mut names: Vec<String> = db.faces().flat_map(|f| f.families.iter().map(|(n, _)| n.clone())).collect();
    names.dedup();
    names
}

/// The runtime fonts from index `from` on (the caller remembers how many it has merged).
pub(crate) fn runtime_fonts_from(from: usize) -> Vec<std::sync::Arc<Vec<u8>>> {
    runtime_fonts()
        .read()
        .expect("runtime-font registry lock poisoned (a prior panic held it)")
        .iter()
        .skip(from)
        .cloned()
        .collect()
}

/// Last known family snapshot (built-ins first, then system families sorted).
static FAMILIES: OnceLock<RwLock<Vec<String>>> = OnceLock::new();

fn registry() -> &'static RwLock<Vec<String>> {
    FAMILIES.get_or_init(|| RwLock::new(Vec::new()))
}

/// Replace the global family snapshot with a registry's families (03 §3.3.7: the most
/// recently changed registry wins).
pub(crate) fn refresh_families_from(families: &[String]) {
    if let Ok(mut w) = registry().write() {
        *w = families.to_vec();
    }
}

/// All family names known to the most recently constructed
/// [`TextEnv`](crate::TextEnv): built-ins first (declaration order), then
/// system families (case-insensitive sort). Empty until a `TextEnv` exists.
pub fn available_families() -> Vec<String> {
    registry().read().map(|r| r.clone()).unwrap_or_default()
}

/// The bundled families actually registered (all of [`BUILTIN_FAMILIES`] once
/// a `TextEnv` has been constructed).
pub fn builtin_families() -> Vec<String> {
    registry()
        .read()
        .map(|r| r.iter().filter(|f| BUILTIN_FAMILIES.contains(&f.as_str())).cloned().collect())
        .unwrap_or_default()
}

/// Whether `name` is a known family (built-in or system), case-insensitive.
pub fn has_family(name: &str) -> bool {
    registry().read().map(|r| r.iter().any(|f| f.eq_ignore_ascii_case(name))).unwrap_or(false)
}

/// Whether `name` is one of the bundled families, case-insensitive.
pub fn is_builtin(name: &str) -> bool {
    BUILTIN_FAMILIES.iter().any(|f| f.eq_ignore_ascii_case(name))
}
