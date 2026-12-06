//! Icon sets → font blobs: SVG icons (iconoir's 24-unit line icons) cooked
//! like a font, so og-ui draws them through the MTSDF text path (crisp at
//! any size, tinted by their ink, with a text glow when a skin asks).
//!
//! A checked TS declaration names SVGs under its owning module:
//!
//! ```ts
//! import {file} from '@origingame/engine/author';
//! export default file.icons({source: 'assets/icons', join: 'round',
//!   icons: [['heart', 'heart'], ['close', 'xmark']]});
//! ```
//!
//! Each icon is a glyph at U+E000 + its index (the Private Use Area), one em
//! square: the SVG's view box is the em, the baseline its bottom edge, so a
//! font size of S draws the icon S × S with its top at the line's top
//! (ascender 1, descender 0). The blob is an `og.Font` with one more raw
//! section, `names` (the icons' names, one a line, in index order), which
//! is how the runtime knows it is an icon set.
//!
//! The field is a true signed distance in all four channels (the median of
//! three equal channels is the distance, as og-ui's run-time glyphs), of
//! the stroke's own outline: round caps and joins are arcs; a butt cap is
//! cut square at its end; a miter join reaches its point (SVG's
//! `stroke-miterlimit`, 4 unless the path says, beyond which it is
//! bevelled) and a bevel join is cut across, so the zero line keeps a
//! miter's corner sharp (a single channel rounds it only inside one atlas
//! texel, where three channels would not; at 48 px an em that is under a
//! twentieth of iconoir's 24 units). A path's join is its
//! `stroke-linejoin`, else the set's `join` line, else SVG's `miter`.
//! SVG support is what line icons use: `<path>` elements with path data
//! (kurbo's parser: every command, arcs included), `stroke` with `stroke-width`,
//! `stroke-linecap` (`round`, `butt`, `square` taken as butt),
//! `stroke-linejoin` (`round`, `miter`, `miter-clip` and `arcs` taken as
//! miter, `bevel`), `stroke-miterlimit` and `fill` (`currentColor` or any
//! colour fills by the nonzero rule; `none` does not), inherited from the
//! `<svg>` element. Anything else is refused with the icon and element
//! named.
//!
//! An icon is drawn in tones when a path's `fill` or `stroke` is a theme
//! colour, `var(--color-<role>)`: each run of consecutive paths in one
//! tone (the icon's ink for any other paint) is a glyph of its own, past
//! the icons' glyphs, and the icon's own glyph is its silhouette, every
//! path together (what a host that draws one tone draws). The `tones`
//! section lists them, one line an icon, `<icon> <glyph>:<role> …` in
//! paint order (an empty role: the ink), after the set's line
//! `sticker <outline> <dx> <dy>`: a toned icon is drawn over its
//! silhouette grown by `outline` in the `icon-outline` colour and its
//! silhouette moved by `dx`, `dy` in `icon-shadow`, each in em (the
//! set's `sticker` line gives them in 24ths of the em, a 24-unit grid's
//! units; 0 0 0 when it has none).

use super::{Action, CookError, Cx, Exec, Job, KindDef, Out, PlanState, Planned, Source, stamp};
use crate::format::{self, *};
use crate::ktx2;
use og_blob::BlobWriter;
/// The code point of the first icon.
pub const ICON_PUA: u32 = 0xE000;

/// An icon declaration; SVG validation and distance-field baking stay native.
#[derive(
    Clone, Debug, PartialEq, serde::Deserialize, og_core::reflect::source::schemars::JsonSchema,
)]
#[schemars(crate = "og_core::reflect::source::schemars", extend("required" = ["icons"]))]
#[serde(default, deny_unknown_fields)]
pub struct IconSet {
    /// Canonical directory of SVGs relative to the owning module, for example
    /// assets/icons. No source-file-relative or asset-root fallback.
    pub source: String,
    /// Square MSDF glyph size in pixels.
    #[schemars(range(min = 1, max = 512), extend("x-og-unit" = "px"))]
    pub size: u32,
    /// MSDF distance range in pixels.
    #[schemars(range(min = 1, max = 512), extend("x-og-unit" = "px"))]
    pub range: u32,
    /// The join of a stroked path that names none (`join`; SVG's miter).
    pub join: Join,
    /// (name, SVG file stem), in index order.
    /// Unique names and paths beneath source are checked by the icon validator.
    #[schemars(length(min = 1, max = 6400), inner(inner(length(min = 1))))]
    pub icons: Vec<(String, String)>,
    /// A toned icon's outline width and shadow offset, in 24ths of the em.
    #[schemars(extend("x-og-unit" = "em/24", "prefixItems" = [
        {"type":"number", "format":"float", "minimum":0, "maximum":4},
        {"type":"number", "format":"float", "minimum":-4, "maximum":4},
        {"type":"number", "format":"float", "minimum":-4, "maximum":4}
    ]))]
    pub sticker: [f32; 3],
}

impl IconSet {
    pub fn schema() -> &'static og_core::reflect::source::InputSchema<Self> {
        static SCHEMA: std::sync::OnceLock<og_core::reflect::source::InputSchema<IconSet>> =
            std::sync::OnceLock::new();
        SCHEMA.get_or_init(|| og_core::reflect::source::InputSchema::new().expect("icons schema"))
    }
}

impl Default for IconSet {
    fn default() -> Self {
        Self {
            source: "assets/icons".into(),
            size: 48,
            range: 8,
            join: Join::Miter,
            icons: Vec::new(),
            sticker: [0.0; 3],
        }
    }
}

/// How a stroke's segments meet at a corner (SVG's `stroke-linejoin`).
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    serde::Deserialize,
    og_core::reflect::source::schemars::JsonSchema,
)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum Join {
    /// Out to the point where the two edges meet (within the miter limit).
    #[default]
    Miter,
    /// An arc around the corner.
    Round,
    /// Cut straight across the corner.
    Bevel,
}

/// A flattened subpath: its points, and whether it closes.
type Subpath = (Vec<(f32, f32)>, bool);

/// One drawn shape of an icon, in view-box units (y down).
struct Shape {
    /// Flattened subpaths: points, closed.
    subpaths: Vec<Subpath>,
    /// Half the stroke's width; 0: not stroked.
    half: f32,
    /// Butt (or square) caps instead of round.
    butt: bool,
    /// How its segments meet, and the miter limit (a miter longer than
    /// `limit` stroke widths is bevelled).
    join: Join,
    limit: f32,
    filled: bool,
    even_odd: bool,
    /// The theme colour it is painted in (`var(--color-<role>)`); empty:
    /// the icon's ink.
    tone: String,
}

/// Replaces `var(--color-<role>)` with sentinel hex colours `#0102XX` so
/// `resvg::usvg` parses arbitrary standard SVG elements, groups and transforms
/// while preserving theme tone roles. Also supplies `xmlns` when omitted.
fn rewrite_var_roles(svg: &str) -> Result<(String, Vec<String>), String> {
    let mut roles: Vec<String> = Vec::new();
    let mut out = String::with_capacity(svg.len() + 40);
    let mut rest = svg;
    while let Some(i) = rest.find("var(--color-") {
        out.push_str(&rest[..i]);
        let after = &rest[i + "var(--color-".len()..];
        let end = after
            .find(')')
            .ok_or("unclosed var(--color-...) paint reference")?;
        let role = after[..end].trim();
        if role.is_empty() || !role.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(format!("var(--color-{role}) does not name a colour role"));
        }
        let idx = if let Some(pos) = roles.iter().position(|r| r == role) {
            pos + 1
        } else {
            if roles.len() >= 254 {
                return Err("an icon names more than 254 theme colour roles".into());
            }
            roles.push(role.to_owned());
            roles.len()
        };
        out.push_str(&format!("#0102{idx:02x}"));
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    // Standard SVG fragments in tests and tools sometimes omit xmlns.
    if let Some(open) = out.find("<svg")
        && let Some(gt) = out[open..].find('>')
        && !out[open..open + gt].contains("xmlns=")
    {
        let at = open + "<svg".len();
        out.insert_str(at, r#" xmlns="http://www.w3.org/2000/svg""#);
    }
    Ok((out, roles))
}

fn role_from_paint(paint: &resvg::usvg::Paint, roles: &[String]) -> Result<Option<String>, String> {
    match paint {
        resvg::usvg::Paint::Color(c) => {
            if c.red == 1 && c.green == 2 && c.blue >= 1 {
                Ok(roles.get((c.blue - 1) as usize).cloned())
            } else {
                Ok(None)
            }
        }
        _ => Err("gradient and pattern paints are not supported in file.icons".into()),
    }
}

fn transform_scale(t: resvg::usvg::Transform) -> f32 {
    0.5 * (t.sx.hypot(t.ky) + t.sy.hypot(t.kx))
}

fn collect_usvg_group(
    group: &resvg::usvg::Group,
    roles: &[String],
    out: &mut Vec<Shape>,
) -> Result<(), String> {
    for node in group.children() {
        match node {
            resvg::usvg::Node::Group(g) => collect_usvg_group(g, roles, out)?,
            resvg::usvg::Node::Path(p) => {
                if !p.is_visible() {
                    continue;
                }
                let fill = p.fill();
                let stroke = p.stroke();
                if fill.is_none() && stroke.is_none() {
                    continue;
                }
                let fill_role = match fill {
                    Some(f) => role_from_paint(f.paint(), roles)?,
                    None => None,
                };
                let stroke_role = match stroke {
                    Some(s) => role_from_paint(s.paint(), roles)?,
                    None => None,
                };
                let tone = match (fill_role, stroke_role) {
                    (Some(f), Some(s)) if f != s => {
                        return Err(format!(
                            "a <path> fills in {f} and strokes in {s}: one tone a path"
                        ));
                    }
                    (Some(r), _) | (_, Some(r)) => r,
                    (None, None) => String::new(),
                };
                let t = p.abs_transform();
                let pt = |x: f32, y: f32| {
                    let mut v = resvg::tiny_skia::Point::from_xy(x, y);
                    t.map_point(&mut v);
                    og_draw::kurbo::Point::new(f64::from(v.x), f64::from(v.y))
                };
                let mut bez = og_draw::kurbo::BezPath::new();
                for seg in p.data().segments() {
                    match seg {
                        resvg::usvg::tiny_skia_path::PathSegment::MoveTo(a) => {
                            bez.move_to(pt(a.x, a.y));
                        }
                        resvg::usvg::tiny_skia_path::PathSegment::LineTo(a) => {
                            bez.line_to(pt(a.x, a.y));
                        }
                        resvg::usvg::tiny_skia_path::PathSegment::QuadTo(a, b) => {
                            bez.quad_to(pt(a.x, a.y), pt(b.x, b.y));
                        }
                        resvg::usvg::tiny_skia_path::PathSegment::CubicTo(a, b, c) => {
                            bez.curve_to(pt(a.x, a.y), pt(b.x, b.y), pt(c.x, c.y));
                        }
                        resvg::usvg::tiny_skia_path::PathSegment::Close => {
                            bez.close_path();
                        }
                    }
                }
                let subpaths: Vec<Subpath> = og_draw::polylines(&bez, 0.01)
                    .into_iter()
                    .map(|(pts, closed)| (pts.into_iter().map(|q| (q.x, q.y)).collect(), closed))
                    .collect();
                if subpaths.is_empty() {
                    continue;
                }
                let (half, butt, join, limit) = match stroke {
                    Some(s) => {
                        let scale = transform_scale(t);
                        let join = match s.linejoin() {
                            resvg::usvg::LineJoin::Miter | resvg::usvg::LineJoin::MiterClip => {
                                Join::Miter
                            }
                            resvg::usvg::LineJoin::Round => Join::Round,
                            resvg::usvg::LineJoin::Bevel => Join::Bevel,
                        };
                        (
                            0.5 * s.width().get() * scale,
                            s.linecap() != resvg::usvg::LineCap::Round,
                            join,
                            s.miterlimit().get().max(1.0),
                        )
                    }
                    None => (0.0, true, Join::Miter, 4.0),
                };
                out.push(Shape {
                    subpaths,
                    half,
                    butt,
                    join,
                    limit,
                    filled: fill.is_some(),
                    even_odd: fill.is_some_and(|f| f.rule() == resvg::usvg::FillRule::EvenOdd),
                    tone,
                });
            }
            resvg::usvg::Node::Image(_) | resvg::usvg::Node::Text(_) => {
                return Err(
                    "raster images and text elements are not supported in file.icons".into(),
                );
            }
        }
    }
    Ok(())
}

/// The shapes of an SVG icon and its view box (x, y, width, height); a
/// stroked path that names no join takes `join`.
fn shapes(svg: &str, join: Join) -> Result<(Vec<Shape>, [f32; 4]), String> {
    let (rewritten, roles) = rewrite_var_roles(svg)?;
    let default_join = match join {
        Join::Miter => "miter",
        Join::Round => "round",
        Join::Bevel => "bevel",
    };
    let options = resvg::usvg::Options {
        style_sheet: Some(format!(
            "svg {{ color: #000000; stroke-linejoin: {default_join}; }}"
        )),
        ..Default::default()
    };
    let tree =
        resvg::usvg::Tree::from_str(&rewritten, &options).map_err(|e| format!("SVG: {e}"))?;
    let size = tree.size();
    let view = [0.0, 0.0, size.width(), size.height()];
    let mut out = Vec::new();
    collect_usvg_group(tree.root(), &roles, &mut out)?;
    Ok((out, view))
}

/// Distance from `p` to segment `a`-`b`, and whether the nearest point is
/// `a` (t at 0) or `b` (t at 1).
fn segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dy * dy;
    let t = if len > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (ex, ey) = (a.0 + t * dx - p.0, a.1 + t * dy - p.1);
    ((ex * ex + ey * ey).sqrt(), t)
}

/// The signed distance (negative inside) from `p` to a convex polygon
/// (its corners in order, either way round).
fn convex(p: (f32, f32), pts: &[(f32, f32)]) -> f32 {
    let n = pts.len();
    let mut d = f32::MAX;
    let (mut pos, mut neg) = (false, false);
    for k in 0..n {
        let (a, b) = (pts[k], pts[(k + 1) % n]);
        d = d.min(segment(p, a, b).0);
        let c = (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
        pos |= c > 0.0;
        neg |= c < 0.0;
    }
    if pos && neg { d } else { -d }
}

/// The signed distance from `p` to a stroke whose segments meet in miter
/// or bevel joins: the union of each segment's band (cut square at its
/// ends), the joins' wedges on the outer side of each corner (to the miter
/// point within the limit, else across) and round caps' discs.
fn stroke_joined(p: (f32, f32), pts: &[(f32, f32)], closed: bool, s: &Shape) -> f32 {
    // Corners without the zero-length segments a path can draw (a curve
    // ending on its start, then Z).
    let mut v: Vec<(f32, f32)> = Vec::with_capacity(pts.len());
    for &q in pts {
        if v.last()
            .is_none_or(|l| (l.0 - q.0).abs() + (l.1 - q.1).abs() > 1e-6)
        {
            v.push(q);
        }
    }
    if closed && v.len() > 2 {
        let (f, l) = (v[0], v[v.len() - 1]);
        if (f.0 - l.0).abs() + (f.1 - l.1).abs() <= 1e-6 {
            v.pop();
        }
    }
    let h = s.half;
    let n = v.len();
    if n < 2 {
        return v.first().map_or(f32::MAX, |c| {
            if s.butt {
                f32::MAX
            } else {
                ((p.0 - c.0).powi(2) + (p.1 - c.1).powi(2)).sqrt() - h
            }
        });
    }
    let edges = if closed { n } else { n - 1 };
    let dir = |k: usize| {
        let (a, b) = (v[k % n], v[(k + 1) % n]);
        let l = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        ((b.0 - a.0) / l, (b.1 - a.1) / l)
    };
    let mut best = f32::MAX;
    for k in 0..edges {
        let (a, b) = (v[k], v[(k + 1) % n]);
        let t = dir(k);
        let nrm = (-t.1 * h, t.0 * h);
        best = best.min(convex(
            p,
            &[
                (a.0 + nrm.0, a.1 + nrm.1),
                (b.0 + nrm.0, b.1 + nrm.1),
                (b.0 - nrm.0, b.1 - nrm.1),
                (a.0 - nrm.0, a.1 - nrm.1),
            ],
        ));
    }
    // The joins: at every corner of a closed path, the inner ones of an open one.
    let corners: Vec<usize> = if closed {
        (0..n).collect()
    } else {
        (1..n - 1).collect()
    };
    for c in corners {
        let t1 = dir((c + n - 1) % n);
        let t2 = dir(c);
        let cross = t1.0 * t2.1 - t1.1 * t2.0;
        let dot = t1.0 * t2.0 + t1.1 * t2.1;
        if cross.abs() < 1e-6 && dot > 0.0 {
            continue; // straight on
        }
        // The outer side of the turn, and the bands' corners there.
        let side = if cross > 0.0 { -1.0 } else { 1.0 };
        let (n1, n2) = ((-t1.1, t1.0), (-t2.1, t2.0));
        let q = v[c];
        let p1 = (q.0 + side * n1.0 * h, q.1 + side * n1.1 * h);
        let p2 = (q.0 + side * n2.0 * h, q.1 + side * n2.1 * h);
        // The miter's length over the stroke's width: 1 / cos(α/2), α the
        // angle between the normals.
        let cos_half = ((1.0 + n1.0 * n2.0 + n1.1 * n2.1) / 2.0).max(0.0).sqrt();
        if s.join == Join::Miter && cos_half > 0.0 && 1.0 / cos_half <= s.limit {
            let m = (n1.0 + n2.0, n1.1 + n2.1);
            let ml = (m.0 * m.0 + m.1 * m.1).sqrt();
            let reach = h / cos_half;
            let tip = (q.0 + side * m.0 / ml * reach, q.1 + side * m.1 / ml * reach);
            best = best.min(convex(p, &[q, p1, tip, p2]));
        } else {
            best = best.min(convex(p, &[q, p1, p2]));
        }
    }
    // Round caps: a disc at each end of an open path.
    if !closed && !s.butt {
        for e in [v[0], v[n - 1]] {
            best = best.min(((p.0 - e.0).powi(2) + (p.1 - e.1).powi(2)).sqrt() - h);
        }
    }
    best
}

/// The signed distance (negative inside) from `p` to the icon, view-box units.
fn signed_distance(shapes: &[Shape], p: (f32, f32)) -> f32 {
    let mut best = f32::MAX;
    for s in shapes {
        if s.filled {
            let mut d = f32::MAX;
            let mut winding = 0i32;
            for (pts, _) in &s.subpaths {
                // Filled subpaths close implicitly.
                for k in 0..pts.len() {
                    let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
                    d = d.min(segment(p, a, b).0);
                    if (a.1 <= p.1) != (b.1 <= p.1) {
                        let x = a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0);
                        if x > p.0 {
                            winding += if b.1 > a.1 { 1 } else { -1 };
                        }
                    }
                }
            }
            let inside = if s.even_odd {
                winding & 1 != 0
            } else {
                winding != 0
            };
            best = best.min(if inside { -d } else { d });
        }
        if s.half > 0.0 && s.join != Join::Round {
            for (pts, closed) in &s.subpaths {
                best = best.min(stroke_joined(p, pts, *closed, s));
            }
        } else if s.half > 0.0 {
            for (pts, closed) in &s.subpaths {
                let n = pts.len();
                let edges = if *closed { n } else { n - 1 };
                let (mut d, mut at_start, mut at_end) = (f32::MAX, false, false);
                for k in 0..edges {
                    let (e, t) = segment(p, pts[k], pts[(k + 1) % n]);
                    if e < d {
                        d = e;
                        at_start = !*closed && k == 0 && t == 0.0;
                        at_end = !*closed && k + 1 == edges && t == 1.0;
                    }
                }
                let mut sd = d - s.half;
                // A butt cap: cut square at the end the point lies beyond.
                if s.butt && (at_start || at_end) && n >= 2 {
                    let (p0, p1) = if at_start {
                        (pts[0], pts[1])
                    } else {
                        (pts[n - 1], pts[n - 2])
                    };
                    let (tx, ty) = (p1.0 - p0.0, p1.1 - p0.1);
                    let l = (tx * tx + ty * ty).sqrt();
                    if l > 0.0 {
                        let behind = -((p.0 - p0.0) * tx + (p.1 - p0.1) * ty) / l;
                        sd = sd.max(behind);
                    }
                }
                best = best.min(sd);
            }
        }
    }
    best
}

/// One icon rendered: `cell`×`cell` RGBA8 rows top to bottom, the em at
/// `pad` pixels in from each side.
fn render(shapes: &[Shape], view: [f32; 4], size: u32, range: u32, pad: u32) -> Vec<u8> {
    let cell = size + 2 * pad;
    let units = view[2].max(view[3]) / size as f32;
    let mut rgba = vec![0u8; (cell * cell * 4) as usize];
    for row in 0..cell {
        for col in 0..cell {
            let p = (
                view[0] + (col as f32 + 0.5 - pad as f32) * units,
                view[1] + (row as f32 + 0.5 - pad as f32) * units,
            );
            let sd_px = signed_distance(shapes, p) / units;
            let v = (0.5 - sd_px / range as f32).clamp(0.0, 1.0);
            let byte = (f64::from(v) * 255.0) as u8;
            let o = ((row * cell + col) * 4) as usize;
            rgba[o..o + 4].copy_from_slice(&[byte; 4]);
        }
    }
    rgba
}

/// A toned icon's glyphs: one a run of consecutive shapes in one tone,
/// numbered from `first`, with its tone.
fn runs_of(shapes: &[Shape], first: u32) -> Vec<(u32, String)> {
    shapes
        .chunk_by(|a, b| a.tone == b.tone)
        .zip(first..)
        .map(|(run, g)| (g, run[0].tone.clone()))
        .collect()
}

/// The `tones` section: the sticker (given in 24ths of the em, written in
/// em), then each toned icon's glyphs and tones.
fn tones_section(sticker: [f32; 3], runs: &[(u32, Vec<(u32, String)>)]) -> String {
    let [o, dx, dy] = sticker.map(|v| v / 24.0);
    let mut lines = vec![format!("sticker {o} {dx} {dy}")];
    lines.extend(runs.iter().map(|(i, tones)| {
        let t: Vec<String> = tones.iter().map(|(g, r)| format!("{g}:{r}")).collect();
        format!("{i} {}", t.join(" "))
    }));
    lines.join("\n")
}

/// Cooks an icon set into an `og.Font` blob with a `names` section.
fn cook(
    set: &IconSet,
    svgs: &std::collections::BTreeMap<String, String>,
    stamp: u64,
) -> Result<(Vec<u8>, Vec<String>), CookError> {
    let pad = set.range.div_ceil(2) + 1;
    let cell = set.size + 2 * pad;
    let count = set.icons.len() as u32;
    // Every icon's field (its silhouette), then each toned icon's runs of
    // one tone, a glyph each, and the `tones` lines naming them.
    // Each icon renders on its own (a field per pixel against every edge,
    // the cook's slowest step), on every core; the page is laid out in
    // the set's order after, so the output does not depend on the threads.
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let rendered = crate::cook::each(&set.icons, threads, |(name, file)| {
        let (sh, view) = shapes(&svgs[file], set.join)
            .map_err(|e| CookError(format!("icon \"{name}\" ({file}.svg): {e}")))?;
        let field = render(&sh, view, set.size, set.range, pad);
        let toned: Vec<Vec<u8>> = if sh.iter().all(|s| s.tone.is_empty()) {
            Vec::new()
        } else {
            sh.chunk_by(|a, b| a.tone == b.tone)
                .map(|run| render(run, view, set.size, set.range, pad))
                .collect()
        };
        Ok::<_, CookError>((field, sh, toned))
    });
    let mut fields = Vec::with_capacity(set.icons.len());
    let mut runs: Vec<(u32, Vec<(u32, String)>)> = Vec::new();
    let mut extra = Vec::new();
    for (i, r) in rendered.into_iter().enumerate() {
        let (field, sh, toned) = r?;
        fields.push(field);
        if toned.is_empty() {
            continue;
        }
        runs.push((i as u32, runs_of(&sh, count + extra.len() as u32)));
        extra.extend(toned);
    }
    let total = count + extra.len() as u32;
    let cols = (f64::from(total).sqrt().ceil() as u32).max(1);
    let rows = total.div_ceil(cols);
    let width = cols * (cell + 1) + 1;
    let height = (rows * (cell + 1) + 1).div_ceil(4) * 4;
    if width > 8192 || height > 8192 {
        return Err(CookError(format!(
            "{total} icon glyphs at size {} need a {width}x{height} page; lower size",
            set.size
        )));
    }
    let mut page = vec![0u8; (width * height * 4) as usize];
    let mut glyphs = Vec::with_capacity(total as usize);
    let edge = pad as f32 / set.size as f32;
    for (i, pixels) in fields.iter().chain(&extra).enumerate() {
        let (gx, gy) = (
            1 + (i as u32 % cols) * (cell + 1),
            1 + (i as u32 / cols) * (cell + 1),
        );
        for row in 0..cell {
            let d0 = (((gy + row) * width + gx) * 4) as usize;
            let s0 = (row * cell * 4) as usize;
            page[d0..d0 + (cell * 4) as usize]
                .copy_from_slice(&pixels[s0..s0 + (cell * 4) as usize]);
        }
        glyphs.push(GlyphRow {
            codepoint: ICON_PUA + i as u32,
            page: 0,
            advance: 1.0,
            plane_left: -edge,
            plane_bottom: -edge,
            plane_right: 1.0 + edge,
            plane_top: 1.0 + edge,
            atlas_x: gx,
            atlas_y: gy,
            atlas_w: cell,
            atlas_h: cell,
        });
    }
    let meta = FontMeta {
        units_per_em: set.size,
        em_px: set.size as f32,
        px_range: set.range as f32,
        ascender: 1.0,
        descender: 0.0,
        line_gap: 0.0,
        glyph_count: total,
        page_count: 1,
        page_width: width,
        page_height: height,
        uncooked_codepoints: 0,
    };
    let names: Vec<&str> = set.icons.iter().map(|(n, _)| n.as_str()).collect();
    let mut w = BlobWriter::new(format::Font::type_hash(), stamp);
    w.table("meta", &[meta], row_hash::<FontMeta>())
        .table("glyphs", &glyphs, row_hash::<GlyphRow>())
        .table("kerning", &Vec::<KernRow>::new(), row_hash::<KernRow>())
        .raw(
            "atlas.0",
            ktx2::write_rgba8_zlib(width, height, &page, false, false, format::KTX_WRITER),
            16,
        )
        .raw("names", names.join("\n").into_bytes(), 16);
    if !runs.is_empty() || set.sticker != [0.0; 3] {
        w.raw("tones", tones_section(set.sticker, &runs).into_bytes(), 16);
    }
    Ok((
        w.finish(),
        vec![format!(
            "{count} icon(s), {} in tones, from {}/, {} px each, range {}: a {width}x{height} page",
            runs.len(),
            set.source,
            set.size,
            set.range
        )],
    ))
}

pub(crate) static ICONS: KindDef = KindDef {
    name: "icons",
    extensions: &[],
    by_content: false,
    streams: false,
    plan: plan_icons,
};

/// The kinds this module cooks.
pub(crate) static KINDS: &[&KindDef] = &[&ICONS];

fn plan_icons<'a>(
    cx: &Cx<'a>,
    state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    // Capture before cache lookup; the bake reads precisely the stamped bytes.
    let prepared = (|| -> Result<_, String> {
        let set = s.input::<IconSet>()?;
        let root = crate::cook::assets_root(s);
        let mut names = std::collections::BTreeSet::new();
        let mut svgs = std::collections::BTreeMap::new();
        let mut paths = Vec::new();
        for (name, file) in &set.icons {
            if name.is_empty() || name.contains(['\n', '\r']) || !names.insert(name) {
                return Err(format!(
                    "icon {name:?}: names must be unique, nonempty single lines"
                ));
            }
            crate::cook::source_path::relative(file).map_err(|e| format!("icon {name:?}: {e}"))?;
            if svgs.contains_key(file) {
                continue;
            }
            let relative = format!("{}/{file}.svg", set.source);
            let path = crate::cook::source_path::checked(&root, &relative)
                .map_err(|e| format!("icon {name:?}: {relative}: {e}"))?;
            paths.push(path.clone());
            let svg = std::fs::read_to_string(path)
                .map_err(|e| format!("icon {name:?}: {relative}: {e}"))?;
            svgs.insert(file.clone(), svg);
        }
        cx.index.note_external(&paths);
        Ok((set, svgs))
    })();
    let (set, svgs) = match prepared {
        Ok(prepared) => prepared,
        Err(error) => {
            state.early_errors.push((s.rel.clone(), "icons", error));
            return;
        }
    };
    let mut parts = vec![b"icons typed".as_slice(), &hash];
    parts.extend(svgs.values().map(|svg| svg.as_bytes()));
    let st = stamp(&[Area::Font], &parts);
    outs.push((
        s.rel.clone(),
        format::Font::NAME,
        st,
        Box::new(IconsJob {
            source: s,
            set,
            svgs,
        }),
    ));
}

/// An icon set's one output.
struct IconsJob<'a> {
    source: &'a Source,
    set: IconSet,
    svgs: std::collections::BTreeMap<String, String>,
}

impl Job for IconsJob<'_> {
    fn cook(&self, p: &Planned, _: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        cook(&self.set, &self.svgs, p.stamp)
    }
    fn action(&self) -> Action<'_> {
        Action::Input(&self.source.bytes, false)
    }
}
