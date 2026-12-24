//! `og inspect openings <image> [--at x,y]… [--out marked.png]`: where content
//! goes in a painted piece of the interface, as a skin's `art` takes it. A
//! hole is a clear area the picture closes round; it is found by itself. A
//! face is a flat painted place; a point on it says which, and the largest
//! rectangle of its own paint round the point is measured. Both are
//! suggestions: paint has no edge a rule always finds, so a face says how far
//! apart two readings of it are, what a looser one runs out to and whether it
//! lies over another opening, and `--out` draws what was measured on the
//! picture, over a ruler, to be looked at.

use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use image::{Rgba, RgbaImage, imageops};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::VecDeque;

/// Two readings whose edges are this near are one.
const SURE: u32 = 5;

/// Left, top, right and bottom in the picture's pixels.
pub(super) type Rect = [u32; 4];

/// Under this alpha the picture is a hole: what lies behind shows.
const CLEAR: u8 = 96;
/// A clear speck smaller than this is a gap in the paint.
const SPECK: usize = 400;
/// How far a face's paint may stray from the colour at the point, reading by reading.
const READINGS: [f32; 6] = [8.0, 12.0, 16.0, 20.0, 26.0, 32.0];

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InspectOpeningsReq {
    /// The picture (`.png`, `.webp`, `.jpg`).
    pub image: String,
    /// A point `x,y` on a painted face to measure, in the picture's pixels; repeat it for each face.
    #[serde(default)]
    pub at: Vec<String>,
    /// Write the picture as a PNG with a ruler, its holes (green) and its faces (magenta) drawn on it.
    #[serde(default)]
    pub out: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct Opening {
    rect: Rect,
    /// The radius of its corners; 0 is square.
    radius: u32,
}

#[derive(Clone, Debug, PartialEq)]
struct Face {
    at: [u32; 2],
    opening: Opening,
    /// The most any edge moves between its two readings.
    agree: u32,
    /// What a looser reading runs out to, when that holds too.
    or: Option<Opening>,
}

/// Whether a face lies over a hole or another face: its paint ran past its edge.
fn crosses(face: &Face, holes: &[Opening], faces: &[Face]) -> bool {
    let a = face.opening.rect;
    let over =
        |b: Rect| a[0].max(b[0]) + SURE < a[2].min(b[2]) && a[1].max(b[1]) + SURE < a[3].min(b[3]);
    holes.iter().any(|o| over(o.rect))
        || faces
            .iter()
            .any(|f| f.at != face.at && over(f.opening.rect))
}

pub struct InspectOpeningsAction;

impl Action for InspectOpeningsAction {
    type Req = InspectOpeningsReq;
    type Resp = Value;

    const NAME: &'static str = "inspect.openings";
    const CLI_PATH: &'static str = "inspect openings";
    const SUMMARY: &'static str =
        "Suggest where content goes in a painted UI picture: its holes, and its flat faces";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "image",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: InspectOpeningsReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        let path = ctx.resolve_caller_path(&req.image);
        let img = image::open(&path)
            .map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", format!("{}: {e}", path.display())))?
            .to_rgba8();
        let (w, h) = img.dimensions();
        let points = req
            .at
            .iter()
            .map(|s| {
                s.split_once(',')
                    .and_then(|(x, y)| Some([x.trim().parse().ok()?, y.trim().parse().ok()?]))
                    .filter(|&[x, y]: &[u32; 2]| x < w && y < h)
                    .ok_or_else(|| {
                        OgCliError::new(
                            "CLI_INVALID_ARGS",
                            format!("--at {s}: a point `x,y` inside the {w}x{h} picture"),
                        )
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let holes = holes(&img);
        let faces: Vec<Face> = points.iter().filter_map(|&p| face(&img, p)).collect();
        let mut result = json!({
            "ok": true,
            "size": [w, h],
            "holes": holes.iter().map(value).collect::<Vec<_>>(),
            "faces": faces.iter().map(|f| json!({
                "at": f.at, "rect": value(&f.opening), "agree": f.agree, "or": f.or.as_ref().map(value),
                "crosses": crosses(f, &holes, &faces),
            })).collect::<Vec<_>>(),
        });
        let mut out = ActionOutput::new(Value::Null);
        if let Some(name) = &req.out {
            let to = ctx.resolve_caller_path(name);
            marked(&img, &holes, &faces)
                .save(&to)
                .map_err(|e| OgCliError::new("CLI_IO_ERROR", format!("{}: {e}", to.display())))?;
            result["out"] = json!(name);
            out = out.with_images(vec![to]);
        }
        let human = text(&req, [w, h], &holes, &faces, points.len());
        out.data = result;
        Ok(out.with_human(human))
    }
}

/// The rectangle as a skin writes it: its radius only when it has one.
fn value(o: &Opening) -> Value {
    let [x0, y0, x1, y1] = o.rect;
    if o.radius == 0 {
        json!([x0, y0, x1, y1])
    } else {
        json!([x0, y0, x1, y1, o.radius])
    }
}

fn text(
    req: &InspectOpeningsReq,
    [w, h]: [u32; 2],
    holes: &[Opening],
    faces: &[Face],
    asked: usize,
) -> String {
    let mut s = format!("{}: size: [{w}, {h}]\n", req.image);
    for o in holes {
        s += &format!("  open: {}\n", value(o));
    }
    for f in faces {
        s += &format!(
            "  face at {},{}: {}  two readings within {} px{}\n",
            f.at[0],
            f.at[1],
            value(&f.opening),
            f.agree,
            match &f.or {
                _ if crosses(f, holes, faces) =>
                    ": it lies over another opening, read it by eye".to_owned(),
                _ if f.agree > SURE => ": its edge is unclear, read it by eye".to_owned(),
                Some(o) => format!("; with looser paint {}", value(o)),
                None => String::new(),
            }
        );
    }
    if faces.len() < asked {
        s += &format!(
            "  {} point(s) lie in a hole or on a speck\n",
            asked - faces.len()
        );
    }
    if holes.is_empty() && asked == 0 {
        s += "  no hole; name a point on each flat painted place with --at x,y\n";
    }
    s += match &req.out {
        Some(_) => "  suggestions: look at the marked picture before they go into the skin\n",
        None => "  suggestions: --out marked.png draws them on the picture, to look at first\n",
    };
    s
}

/// The areas `on` holds, joined by their sides: each one's pixels.
pub(super) fn areas(on: &[bool], w: usize, from: impl Iterator<Item = usize>) -> Vec<Vec<usize>> {
    let h = on.len() / w;
    let mut seen = vec![false; on.len()];
    let mut out = Vec::new();
    for start in from {
        if !on[start] || seen[start] {
            continue;
        }
        let mut area = Vec::new();
        let mut queue = VecDeque::from([start]);
        seen[start] = true;
        while let Some(i) = queue.pop_front() {
            area.push(i);
            let (x, y) = (i % w, i / w);
            for (ok, j) in [
                (x > 0, i.wrapping_sub(1)),
                (x + 1 < w, i + 1),
                (y > 0, i.wrapping_sub(w)),
                (y + 1 < h, i + w),
            ] {
                if ok && on[j] && !seen[j] {
                    seen[j] = true;
                    queue.push_back(j);
                }
            }
        }
        out.push(area);
    }
    out
}

pub(super) fn bounds(area: &[usize], w: usize) -> Rect {
    let mut b = [u32::MAX, u32::MAX, 0, 0];
    for &i in area {
        let (x, y) = ((i % w) as u32, (i / w) as u32);
        b = [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)];
    }
    b
}

/// The radius of an area's corners: how far in from each corner of its
/// bounds, along the diagonal, it begins. A corner's arc is r(1 - 1/√2) in.
fn radius(on: &[bool], w: usize, r: Rect) -> u32 {
    let [x0, y0, x1, y1] = r.map(|v| v as usize);
    let most = (x1 - x0).min(y1 - y0) / 2;
    let mut into = [
        (x0, 1, y0, 1),
        (x1 - 1, 0, y0, 1),
        (x0, 1, y1 - 1, 0),
        (x1 - 1, 0, y1 - 1, 0),
    ]
    .map(|(x, right, y, down)| {
        (0..most)
            .find(|d| {
                let x = if right == 1 { x + d } else { x - d };
                let y = if down == 1 { y + d } else { y - d };
                on[y * w + x]
            })
            .unwrap_or(most)
    });
    into.sort_unstable();
    let middle = (into[1] + into[2]) as f32 / 2.0;
    let radius = (middle / (1.0 - std::f32::consts::FRAC_1_SQRT_2)).round() as u32;
    if radius < 4 {
        0
    } else {
        radius.min(most as u32)
    }
}

/// The clear areas closed in by the picture, top to bottom.
fn holes(img: &RgbaImage) -> Vec<Opening> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let clear: Vec<bool> = img.pixels().map(|p| p[3] < CLEAR).collect();
    let mut out: Vec<Opening> = areas(&clear, w, 0..w * h)
        .iter()
        .filter(|a| a.len() >= SPECK)
        .map(|a| bounds(a, w))
        .filter(|&[x0, y0, x1, y1]| x0 > 0 && y0 > 0 && x1 < w as u32 && y1 < h as u32)
        .map(|rect| Opening {
            rect,
            radius: radius(&clear, w, rect),
        })
        .collect();
    out.sort_by_key(|o| (o.rect[1], o.rect[0]));
    out
}

/// The picture's colours, each the mean of its 3x3: grain is no edge.
fn smoothed(img: &RgbaImage) -> Vec<[f32; 3]> {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut out = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0.0; 3];
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let p = img.get_pixel(
                        (x + dx).clamp(0, w - 1) as u32,
                        (y + dy).clamp(0, h - 1) as u32,
                    );
                    for k in 0..3 {
                        sum[k] += f32::from(p[k]);
                    }
                }
            }
            out.push(sum.map(|v| v / 9.0));
        }
    }
    out
}

/// `on` with gaps up to `by` pixels across closed: grown by it, then shrunk.
fn closed(on: &[bool], w: usize, by: usize) -> Vec<bool> {
    let step = |on: &[bool], to: bool| -> Vec<bool> {
        let h = on.len() / w;
        (0..on.len())
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let near = (x > 0 && on[i - 1] == to)
                    || (x + 1 < w && on[i + 1] == to)
                    || (y > 0 && on[i - w] == to)
                    || (y + 1 < h && on[i + w] == to);
                if near || on[i] == to { to } else { !to }
            })
            .collect()
    };
    let grown = (0..by).fold(on.to_vec(), |m, _| step(&m, true));
    (0..by).fold(grown, |m, _| step(&m, false))
}

/// The largest rectangle of `on` that holds the point.
fn largest(on: &[bool], w: usize, [px, py]: [u32; 2]) -> Rect {
    let h = on.len() / w;
    let (px, py) = (px as usize, py as usize);
    // How far up each column runs; the one past the last is empty and ends every run.
    let mut tall = vec![0usize; w + 1];
    let (mut best, mut size) = ([px as u32, py as u32, px as u32 + 1, py as u32 + 1], 0);
    for y in 0..h {
        for x in 0..w {
            tall[x] = if on[y * w + x] { tall[x] + 1 } else { 0 };
        }
        if y < py {
            continue;
        }
        // Each run of columns, by where a lower one ends it.
        let mut open: Vec<(usize, usize)> = Vec::new();
        for (x, &now) in tall.iter().enumerate() {
            let mut start = x;
            while let Some(&(s, t)) = open.last() {
                if t < now {
                    break;
                }
                open.pop();
                start = s;
                if s <= px && px < x && y + 1 - t <= py && t * (x - s) > size {
                    size = t * (x - s);
                    best = [s as u32, (y + 1 - t) as u32, x as u32, y as u32 + 1];
                }
            }
            open.push((start, now));
        }
    }
    best
}

/// The face the point lies on.
fn face(img: &RgbaImage, at: [u32; 2]) -> Option<Face> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let i = at[1] as usize * w + at[0] as usize;
    if img.get_pixel(at[0], at[1])[3] < 200 {
        return None;
    }
    let colours = smoothed(img);
    let own = colours[i];
    let read = |stray: f32| -> Option<Opening> {
        let like: Vec<bool> = colours
            .iter()
            .zip(img.pixels())
            .map(|(c, p)| p[3] >= 200 && (0..3).all(|k| (c[k] - own[k]).abs() < stray))
            .collect();
        let area = areas(&like, w, std::iter::once(i)).pop()?;
        if area.len() < SPECK {
            return None;
        }
        let mut on = vec![false; w * h];
        for &j in &area {
            on[j] = true;
        }
        let mut on = closed(&on, w, 3);
        // What the paint closes round is on it: a scratch, a stain.
        let off: Vec<bool> = on.iter().map(|v| !v).collect();
        for gap in areas(&off, w, 0..w * h) {
            let [x0, y0, x1, y1] = bounds(&gap, w);
            if x0 > 0 && y0 > 0 && x1 < w as u32 && y1 < h as u32 {
                for j in gap {
                    on[j] = true;
                }
            }
        }
        let rect = largest(&on, w, at);
        Some(disc(&on, w, rect).unwrap_or(Opening { rect, radius: 0 }))
    };
    let readings: Vec<Opening> = READINGS.iter().filter_map(|&s| read(s)).collect();
    let apart = |a: &Opening, b: &Opening| {
        (0..4)
            .map(|k| a.rect[k].abs_diff(b.rect[k]))
            .max()
            .unwrap_or(0)
    };
    // Readings that stay put as more paint is let in: the first is the face,
    // a later one what it runs into.
    let mut held: Vec<(Opening, u32)> = Vec::new();
    for pair in readings.windows(2) {
        let by = apart(&pair[0], &pair[1]);
        if by <= SURE && held.last().is_none_or(|(h, _)| apart(h, &pair[1]) > SURE) {
            held.push((pair[1].clone(), by));
        }
    }
    let mut held = held.into_iter();
    let (opening, agree) = held.next().or_else(|| {
        readings
            .windows(2)
            .map(|p| (p[1].clone(), apart(&p[0], &p[1])))
            .min_by_key(|p| p.1)
    })?;
    Some(Face {
        at,
        opening,
        agree,
        or: held.next().map(|(o, _)| o),
    })
}

/// The disc the area is round `rect`, the largest rectangle in it, when it is
/// one: a square in a disc has as much of it outside as a square has none.
fn disc(on: &[bool], w: usize, [x0, y0, x1, y1]: Rect) -> Option<Opening> {
    let (across, down) = ((x1 - x0) as f32, (y1 - y0) as f32);
    if (across / down - 1.0).abs() > 0.1 {
        return None;
    }
    let h = on.len() / w;
    let (cx, cy) = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
    let half = across.min(down) / 2.0;
    let around = |r: f32| {
        const STEPS: usize = 180;
        (0..STEPS)
            .filter(|&k| {
                let (sin, cos) = (k as f32 * std::f32::consts::TAU / STEPS as f32).sin_cos();
                let (x, y) = (cx + cos * r, cy + sin * r);
                x >= 0.0
                    && y >= 0.0
                    && (x as usize) < w
                    && (y as usize) < h
                    && on[y as usize * w + x as usize]
            })
            .count() as f32
            / STEPS as f32
    };
    let mut r = half;
    while around(r + 1.0) >= 0.85 {
        r += 1.0;
    }
    (r > half * 1.25).then(|| Opening {
        rect: [cx - r, cy - r, cx + r, cy + r].map(|v| v.round().max(0.0) as u32),
        radius: r.round() as u32,
    })
}

/// The picture over a flat ground with a ruler, and what was measured on it.
fn marked(img: &RgbaImage, holes: &[Opening], faces: &[Face]) -> RgbaImage {
    // A small picture is enlarged until its pixels can be counted.
    let zoom = (800 / img.width().max(img.height()).max(1)).clamp(1, 4);
    let (w, h) = (img.width() * zoom, img.height() * zoom);
    let mut out = RgbaImage::from_pixel(w, h, Rgba([58, 62, 74, 255]));
    let big = imageops::resize(img, w, h, imageops::FilterType::Nearest);
    imageops::overlay(&mut out, &big, 0, 0);
    let step = if zoom > 1 { 20 } else { 50 };
    let blend = |out: &mut RgbaImage, x: u32, y: u32, c: [u8; 3], a: f32| {
        if x < w && y < h {
            let p = out.get_pixel_mut(x, y);
            for k in 0..3 {
                p[k] = (f32::from(p[k]) * (1.0 - a) + f32::from(c[k]) * a) as u8;
            }
        }
    };
    for v in (step..img.width()).step_by(step as usize) {
        let strong = v % (step * 2) == 0;
        for y in 0..h {
            blend(
                &mut out,
                v * zoom,
                y,
                [255; 3],
                if strong { 0.3 } else { 0.12 },
            );
        }
        if strong {
            crate::contact_sheet::text(&mut out, v * zoom + 2, 2, &v.to_string(), 1);
        }
    }
    for v in (step..img.height()).step_by(step as usize) {
        let strong = v % (step * 2) == 0;
        for x in 0..w {
            blend(
                &mut out,
                x,
                v * zoom,
                [255; 3],
                if strong { 0.3 } else { 0.12 },
            );
        }
        if strong {
            crate::contact_sheet::text(&mut out, 2, v * zoom + 2, &v.to_string(), 1);
        }
    }
    let mut outline = |o: &Opening, colour: [u8; 3]| {
        let [x0, y0, x1, y1] = o.rect.map(|v| (v * zoom) as f32);
        let r = (o.radius * zoom) as f32;
        for y in y0 as u32..y1 as u32 {
            for x in x0 as u32..x1 as u32 {
                // How deep inside the rounded rectangle the pixel lies.
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let (ex, ey) = ((fx - x0).min(x1 - fx), (fy - y0).min(y1 - fy));
                let deep = if ex < r && ey < r {
                    r - (r - ex).hypot(r - ey)
                } else {
                    ex.min(ey)
                };
                if (0.0..2.0).contains(&deep) {
                    blend(&mut out, x, y, colour, 1.0);
                }
            }
        }
    };
    for o in holes {
        outline(o, [60, 255, 120]);
    }
    for f in faces {
        outline(&f.opening, [255, 60, 220]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A dark board 200x120 with a grained parchment at [40,20,170,70], a
    /// hole with round corners at [30,80,130,104] and a round one beside it.
    fn board() -> RgbaImage {
        RgbaImage::from_fn(200, 120, |x, y| {
            let round = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let (ex, ey) = ((fx - x0).min(x1 - fx), (fy - y0).min(y1 - fy));
                ex > 0.0 && ey > 0.0 && (ex >= r || ey >= r || (r - ex).hypot(r - ey) <= r)
            };
            if round(30.0, 80.0, 130.0, 104.0, 8.0) || round(140.0, 76.0, 176.0, 112.0, 18.0) {
                Rgba([0, 0, 0, 0])
            } else if (40..170).contains(&x) && (20..70).contains(&y) {
                let grain = ((x * 7 + y * 13) % 5) as u8;
                Rgba([200 + grain, 180 + grain, 140, 255])
            } else {
                Rgba([60, 40, 30, 255])
            }
        })
    }

    #[test]
    fn holes_come_with_their_corners_and_the_outside_is_none() {
        let mut img = board();
        // Clear up to the edge: outside the picture, not a hole in it.
        for y in 0..60 {
            for x in 0..12 {
                img.put_pixel(x, y, Rgba([0; 4]));
            }
        }
        let found = holes(&img);
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found[0].rect, [140, 76, 176, 112]);
        assert!(found[0].radius.abs_diff(18) <= 1, "{found:?}");
        assert_eq!(found[1].rect, [30, 80, 130, 104]);
        assert!(found[1].radius.abs_diff(8) <= 2, "{found:?}");
    }

    #[test]
    fn a_face_is_the_paint_round_the_point() {
        let found = face(&board(), [60, 30]).unwrap();
        for (got, want) in found.opening.rect.iter().zip([40, 20, 170, 70]) {
            assert!(got.abs_diff(want) <= 2, "{found:?}");
        }
        assert_eq!(found.opening.radius, 0);
        assert!(found.agree <= 2, "{found:?}");
        assert_eq!(face(&board(), [60, 90]), None, "a point in a hole");
    }

    #[test]
    fn a_face_that_ran_into_another_says_so() {
        // Two channels joined by a gap in the rim between them, and one apart.
        let img = RgbaImage::from_fn(200, 120, |x, y| {
            let on = (20..180).contains(&x)
                && ((10..30).contains(&y) || (34..54).contains(&y) || (80..100).contains(&y))
                || (60..160).contains(&x) && (30..34).contains(&y);
            Rgba(if on {
                [30, 30, 40, 255]
            } else {
                [190, 160, 90, 255]
            })
        });
        let faces = [[100, 20], [100, 44], [100, 90]].map(|at| face(&img, at).unwrap());
        let ran = faces.each_ref().map(|f| crosses(f, &[], &faces));
        assert_eq!(ran, [true, true, false], "{faces:?}");
    }

    #[test]
    fn a_round_face_is_its_disc_and_a_square_one_is_not() {
        let paint = |inside: fn(f32, f32) -> bool| {
            RgbaImage::from_fn(160, 120, |x, y| {
                let on = inside(x as f32 + 0.5 - 70.0, y as f32 + 0.5 - 60.0);
                Rgba(if on {
                    [30, 30, 40, 255]
                } else {
                    [190, 160, 90, 255]
                })
            })
        };
        let round = face(&paint(|x, y| x.hypot(y) < 40.0), [75, 50])
            .unwrap()
            .opening;
        for (got, want) in round.rect.iter().zip([30, 20, 110, 100]) {
            assert!(got.abs_diff(want) <= 3, "{round:?}");
        }
        assert!(round.radius.abs_diff(40) <= 2, "{round:?}");
        let square = face(&paint(|x, y| x.abs().max(y.abs()) < 40.0), [75, 50]);
        assert_eq!(square.unwrap().opening.radius, 0);
    }
}
