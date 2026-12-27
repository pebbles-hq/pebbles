//! The glyph outline route (02 §7.5–§7.6, R20): rotated, skewed, non-uniformly scaled,
//! mirrored, `glyph_transform`ed or huge runs draw each glyph's outline as a path fill, routed
//! like any path (R16: a Tier B mask, or Tier C when huge) — crisp, never an upscaled bitmap.

use kurbo::{Affine, BezPath};
use pebbles_render::paint::Glyph;
use pebbles_render::paint::display_list::Geometry;
use swash::scale::ScaleContext;
use swash::zeno::{Point as ZenoPoint, Verb};

use super::Walk;
use super::path_strategy::{MASK_MAX_AREA, mask_area};
use super::plan::DrawCmd;
use crate::limits::MAX_ATLAS_GLYPH_PX;

/// How a glyph run is drawn (§7.5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum GlyphRoute {
    /// Atlas masks at device ppem `font_size · scale`.
    Atlas { scale: f64 },
    /// One path fill per glyph outline.
    Outline,
    /// Nothing to draw (R22 counts it).
    Skip,
}

/// §7.5 classification of a run under `m` (the brush rule is the caller's).
pub(crate) fn classify_run(m: Affine, glyph_transform: Option<Affine>, font_size: f32) -> GlyphRoute {
    if !font_size.is_finite() || font_size <= 0.0 || !m.is_finite() {
        return GlyphRoute::Skip;
    }
    if glyph_transform.is_some_and(|g| g != Affine::IDENTITY) {
        return GlyphRoute::Outline;
    }
    let [a, b, c, d, ..] = m.as_coeffs();
    let s = a.abs().max(d.abs());
    let uniform =
        b.abs() <= 1e-6 * s && c.abs() <= 1e-6 * s && a > 0.0 && d > 0.0 && (a - d).abs() <= 1e-6 * a;
    if !uniform {
        return GlyphRoute::Outline;
    }
    if f64::from(font_size) * a > f64::from(MAX_ATLAS_GLYPH_PX) {
        return GlyphRoute::Outline;
    }
    GlyphRoute::Atlas { scale: a }
}

/// Most cached glyph outlines kept past a frame (R21).
pub(crate) const GLYPH_OUTLINE_CACHE_MAX: usize = 4096;

/// Identity of a cached outline (R21): logical size in 1/64 px.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct OutlineKey {
    pub font_blob: u64,
    pub font_index: u32,
    pub glyph_id: u16,
    pub size_q: u32,
    pub coords_hash: u64,
    /// 0: the outline; else the shape of a line this wide along it, in 1/64 px.
    pub stroke_q: u32,
}

/// swash outlines for the outline route: one reused scale context plus a bounded LRU cache of
/// extracted outlines (`Arc`: the `Renderer` stays `Send`, DR-26). A glyph without an outline
/// is cached as an empty path.
#[derive(Default)]
pub(crate) struct OutlineSource {
    ctx: ScaleContext,
    map: std::collections::HashMap<OutlineKey, (std::sync::Arc<BezPath>, u64)>,
    frame: u64,
    /// Outline extractions (cache misses), for tests.
    #[cfg(test)]
    pub(crate) extracted: usize,
}

impl OutlineSource {
    /// The cached outline of `id` at `size` (y-up), extracting it on a miss. `None` if the glyph
    /// has no outline (bitmap/COLR-only) or the font cannot be parsed.
    pub(crate) fn cached(
        &mut self,
        font: &peniko::FontData,
        id: u16,
        size: f32,
        coords: &[i16],
    ) -> Option<std::sync::Arc<BezPath>> {
        self.cached_line(font, id, size, coords, 0.0)
    }

    /// [`Self::cached`], or with a `stroke` width the shape of a line along the outline (its corners as
    /// browsers draw them: mitred up to four times the width).
    pub(crate) fn cached_line(
        &mut self,
        font: &peniko::FontData,
        id: u16,
        size: f32,
        coords: &[i16],
        stroke: f32,
    ) -> Option<std::sync::Arc<BezPath>> {
        let key = OutlineKey {
            font_blob: font.data.id(),
            font_index: font.index,
            glyph_id: id,
            size_q: super::num::to_u32_round(size * 64.0)?,
            coords_hash: if coords.is_empty() {
                0
            } else {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                coords.hash(&mut h);
                h.finish().max(1)
            },
            stroke_q: super::num::to_u32_round(stroke * 64.0)?,
        };
        let frame = self.frame;
        if let Some((path, used)) = self.map.get_mut(&key) {
            *used = frame;
            return (!path.elements().is_empty()).then(|| std::sync::Arc::clone(path));
        }
        let mut path = BezPath::new();
        let ok = self.outline(font, id, size, coords, &mut path);
        #[cfg(test)]
        {
            self.extracted += 1;
        }
        if ok && stroke > 0.0 {
            let line =
                kurbo::Stroke::new(f64::from(stroke)).with_join(kurbo::Join::Miter).with_miter_limit(4.0);
            path = kurbo::stroke(path.elements().iter().copied(), &line, &kurbo::StrokeOpts::default(), 0.02);
        }
        let path = std::sync::Arc::new(if ok { path } else { BezPath::new() });
        self.map.insert(key, (std::sync::Arc::clone(&path), frame));
        (ok && !path.elements().is_empty()).then_some(path)
    }

    /// End of frame: above `GLYPH_OUTLINE_CACHE_MAX`, drop entries not used this frame, oldest
    /// first, until at the cap. Entries used this frame are never dropped.
    pub(crate) fn end_frame(&mut self) {
        if self.map.len() > GLYPH_OUTLINE_CACHE_MAX {
            let frame = self.frame;
            let mut stale: Vec<(u64, OutlineKey)> =
                self.map.iter().filter(|(_, (_, u))| *u < frame).map(|(k, (_, u))| (*u, *k)).collect();
            stale.sort_unstable_by_key(|s| s.0);
            let excess = self.map.len() - GLYPH_OUTLINE_CACHE_MAX;
            for (_, k) in stale.into_iter().take(excess) {
                self.map.remove(&k);
            }
        }
        self.frame += 1;
    }

    /// Cached outline count (census, 10 §9.2 `glyph_outlines`; wired when `GpuCensus` lands).
    #[cfg(test)]
    pub(crate) fn census(&self) -> usize {
        self.map.len()
    }

    /// Glyph `id`'s outline at `size` px into `out`, y-up (font convention). `false` if the font
    /// cannot be parsed or the glyph has no outline (bitmap/COLR-only).
    pub(crate) fn outline(
        &mut self,
        font: &peniko::FontData,
        id: u16,
        size: f32,
        coords: &[i16],
        out: &mut BezPath,
    ) -> bool {
        out.truncate(0);
        let Some(face) = swash::FontRef::from_index(font.data.data(), font.index as usize) else {
            return false;
        };
        let mut scaler =
            self.ctx.builder(face).size(size).hint(false).normalized_coords(coords.iter()).build();
        if !scaler.has_outlines() {
            return false;
        }
        let Some(outline) = scaler.scale_outline(id) else { return false };
        let p = |q: &ZenoPoint| kurbo::Point::new(f64::from(q.x), f64::from(q.y));
        let mut pts = outline.points().iter();
        for verb in outline.verbs() {
            let ok = match verb {
                Verb::MoveTo => pts.next().map(|a| out.move_to(p(a))),
                Verb::LineTo => pts.next().map(|a| out.line_to(p(a))),
                Verb::QuadTo => pts.next().zip(pts.next()).map(|(a, b)| out.quad_to(p(a), p(b))),
                Verb::CurveTo => {
                    let (a, b, c) = (pts.next(), pts.next(), pts.next());
                    a.zip(b).zip(c).map(|((a, b), c)| out.curve_to(p(a), p(b), p(c)))
                }
                Verb::Close => {
                    out.close_path();
                    Some(())
                }
            };
            if ok.is_none() {
                return false;
            }
        }
        true
    }
}

/// `FLIP_Y`: font outlines are y-up, glyph space is y-down (§7.6).
const FLIP_Y: Affine = Affine::new([1.0, 0.0, 0.0, -1.0, 0.0, 0.0]);

impl Walk<'_> {
    /// Draw a run on the outline route: per glyph, its outline filled (non-zero) under
    /// `m · translate(pen) · G · FLIP_Y` (§7.6), keeping the run's place in painter's order.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_glyph_outlines(
        &mut self,
        font: &peniko::FontData,
        font_size: f32,
        coords: &[i16],
        premul: [f32; 4],
        m: Affine,
        glyph_transform: Option<Affine>,
        stroke: f32,
        glyphs: &[Glyph],
        idx: u32,
    ) {
        let g = glyph_transform.unwrap_or(Affine::IDENTITY);
        let mut path = BezPath::new();
        let mut strike_run = None;
        let scissor = self.clips.current().scissor;
        let linear = Affine::new({
            let [a, b, c, d, ..] = m.as_coeffs();
            [a, b, c, d, 0.0, 0.0]
        }) * g;
        for glyph in glyphs {
            let Ok(id) = u16::try_from(glyph.id) else {
                self.fell_back(super::coverage::Feature::GlyphsDegenerate);
                self.stats.record(crate::stats::Unsupported::GlyphIdRange);
                continue;
            };
            let pen = m * kurbo::Point::new(f64::from(glyph.x), f64::from(glyph.y));
            if !(pen.x.is_finite() && pen.y.is_finite()) {
                self.stats.non_finite_skipped += 1;
                self.stats.record(crate::stats::Unsupported::NonFinite);
                continue;
            }
            // R25: cull before extracting the outline.
            if super::glyphs::glyph_culled(pen, f64::from(font_size + stroke), linear, scissor) {
                self.plan.stats.culled_glyphs += 1;
                continue;
            }
            let Some(cached) = self.outlines.cached_line(font, id, font_size, coords, stroke) else {
                // A picture glyph has no edge to draw along.
                if stroke > 0.0 {
                    continue;
                }
                // COLR glyphs never get here: R29 splices them first, under any transform.
                if has_color_strike(font, id) {
                    // R23 2a: no vector form — a transformed quad of the native strike. A
                    // color glyph ignores a gradient brush (§5.6): drawn unpainted.
                    let paint = self.paint.take();
                    self.draw_strike_quad(
                        font,
                        font_size,
                        coords,
                        premul,
                        pen,
                        linear,
                        id,
                        &mut strike_run,
                        idx,
                    );
                    self.paint = paint;
                }
                continue;
            };
            path.truncate(0);
            path.extend(cached.elements().iter().copied());
            let t = m * Affine::translate((f64::from(glyph.x), f64::from(glyph.y))) * g * FLIP_Y;
            let shape = Geometry::Path(std::mem::take(&mut path));
            let masked = mask_area(&shape, t, None) <= MASK_MAX_AREA
                && self.draw_mask(&shape, t, peniko::Fill::NonZero, None, premul, idx);
            if !masked && let Geometry::Path(p) = &shape {
                // Tier C: tessellate the outline under `t` (huge glyphs).
                let els = p.elements().iter().copied();
                if let Some(indices) =
                    self.tess.fill(self.plan, self.stats, els, t, peniko::Fill::NonZero, premul)
                {
                    self.stats.tier_c_draws += 1;
                    self.push(DrawCmd::Solid { indices, clip: self.clips.current() }, idx);
                }
                self.plan.stats.tess_calls += 1;
            }
            if let Geometry::Path(p) = shape {
                path = p;
            }
        }
    }
}

/// Whether glyph `id` has a color bitmap strike (CBDT/sbix).
fn has_color_strike(font: &peniko::FontData, id: u16) -> bool {
    swash::FontRef::from_index(font.data.data(), font.index as usize)
        .is_some_and(|f| f.color_strikes().find_by_largest_ppem(id).is_some())
}

impl Walk<'_> {
    /// One bitmap-only glyph on the outline route (R23 2a): a `glyphs` command of one
    /// transformed quad, keeping its place in painter's order. `run` is this op's glyph run,
    /// registered on first use.
    #[allow(clippy::too_many_arguments)]
    fn draw_strike_quad(
        &mut self,
        font: &peniko::FontData,
        font_size: f32,
        coords: &[i16],
        premul: [f32; 4],
        pen: kurbo::Point,
        linear: Affine,
        id: u16,
        run: &mut Option<u32>,
        idx: u32,
    ) {
        use super::num::index_u32;
        let run = *run.get_or_insert_with(|| {
            let c0 = index_u32(self.plan.coords.len());
            self.plan.coords.extend_from_slice(coords);
            self.plan.glyph_runs.push(super::plan::GlyphRunInfo {
                font: font.clone(),
                coords: c0..index_u32(self.plan.coords.len()),
                size_px: font_size,
            });
            index_u32(self.plan.glyph_runs.len() - 1)
        });
        let key = crate::execute::resources::atlas_alloc::GlyphKey {
            font_blob: font.data.id(),
            font_index: font.index,
            glyph_id: id,
            // 0 = the native strike (never a real raster size).
            size_q: 0,
            subpx_x: 0,
            hint: false,
            coords_hash: 0,
            colr_fg: None,
            lcd: 0,
        };
        let f = |v: f64| super::num::to_f32(v).unwrap_or(0.0);
        let [a, b, c, d, ..] = linear.as_coeffs();
        let start = index_u32(self.plan.glyphs.len());
        self.plan.glyphs.push(super::plan::GlyphRequest {
            key: key.into(),
            run,
            origin: [f(pen.x), f(pen.y)],
            color: premul,
            linear: Some([f(a), f(b), f(c), f(d)]),
        });
        self.push(DrawCmd::Glyphs { glyphs: start..start + 1, clip: self.clips.current() }, idx);
    }
}

#[cfg(test)]
#[path = "glyph_outline_tests.rs"]
mod tests;
