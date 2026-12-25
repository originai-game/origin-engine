//! Draws a part: each solid's height, bevel, grooves and grain as one height
//! field, lit from one side and laid over the solids before it. The picture
//! is drawn in tiles, each with a margin as wide as a solid's shadow and
//! blurs reach, so a tile knows all it needs and skips what misses it.
use super::shape::Field;
use crate::cook::formats::texture::Image;
use og_author::source_schemas::procedural::ui_part::{
    Hex, UiMatter, UiMatterKind, UiPartInput, UiProfile, UiSolid,
};
use og_core::math::{exp, pow, sin_cos};
use og_core::noise::{simplex2, worley2};
use std::sync::atomic::{AtomicUsize, Ordering};

type V3 = [f32; 3];

/// Samples along a pixel's side.
const SS: usize = 2;
/// How high the light stands: its share straight down and across.
const DOWN: f32 = 0.66;
const ACROSS: f32 = 0.751;

/// What a kind of matter does to light: how rough it is, how much it mirrors
/// and whether that mirror is its own colour.
struct Finish {
    rough: f32,
    shine: f32,
    metal: bool,
    /// How far its chips eat into an edge at full wear, and their length.
    chips: (f32, f32),
}

fn finish(m: &UiMatter) -> Finish {
    let (rough, shine, metal, chips) = match m.kind {
        UiMatterKind::Metal => (0.38, 0.9, true, (0.9, 26.0)),
        UiMatterKind::Wood => (0.62, 0.22, false, (2.2, 22.0)),
        UiMatterKind::Stone => (0.85, 0.08, false, (5.0, 20.0)),
        UiMatterKind::Paper => (0.95, 0.02, false, (4.5, 11.0)),
        UiMatterKind::Leather => (0.55, 0.28, false, (0.8, 30.0)),
        UiMatterKind::Cloth => (0.9, 0.05, false, (16.0, 9.0)),
        UiMatterKind::Glass => (0.08, 1.0, false, (0.0, 1.0)),
        UiMatterKind::Enamel => (0.14, 0.75, false, (0.0, 1.0)),
    };
    let rough = match m.gloss {
        Some(gloss) => (1.0 - gloss).clamp(0.04, 1.0),
        None => rough,
    };
    Finish {
        rough,
        shine,
        metal,
        chips,
    }
}

/// Relief in pixels and what is done to the colour at one place.
struct Grain {
    relief: f32,
    tint: f32,
}

/// The samples of a tile with a solid's margin round it, which may lie past
/// the picture's own edges.
#[derive(Clone, Copy)]
struct Area {
    x: isize,
    y: isize,
    w: usize,
    h: usize,
    /// How many of its samples on each side are margin.
    margin: usize,
}

impl Area {
    fn place(&self, i: usize) -> [f32; 2] {
        [
            ((self.x + (i % self.w) as isize) as f32 + 0.5) / SS as f32,
            ((self.y + (i / self.w) as isize) as f32 + 0.5) / SS as f32,
        ]
    }

    /// Its middle, and how far its corners lie from it, in pixels.
    fn round(&self) -> ([f32; 2], f32) {
        let half = [self.w as f32, self.h as f32].map(|v| v / 2.0 / SS as f32);
        let at = [self.x as f32, self.y as f32].map(|v| v / SS as f32);
        (
            [at[0] + half[0], at[1] + half[1]],
            (half[0] * half[0] + half[1] * half[1]).sqrt(),
        )
    }

    /// The tile's own sample at `i`, if that is not margin.
    fn own(&self, i: usize) -> Option<usize> {
        let m = self.margin;
        let (x, y) = (i % self.w, i / self.w);
        let inside = x >= m && y >= m && x < self.w - m && y < self.h - m;
        inside.then(|| (y - m) * (self.w - 2 * m) + x - m)
    }
}

/// A solid as every tile lays it.
struct Laid<'a> {
    solid: &'a UiSolid,
    field: Field,
    /// Its field's lowest value: how far in its middle lies, below 0.
    deep: f32,
    /// How far past its edge it changes the picture, in samples.
    margin: usize,
    seed: u32,
}

/// Light so far in a tile: linear colour times coverage, and coverage.
struct Canvas {
    rgba: Vec<[f32; 4]>,
    glow: Vec<V3>,
    /// The nearest edge of anything laid, for the line round it all.
    edge: Vec<f32>,
}

pub(super) fn render(part: &UiPartInput) -> Result<Image, String> {
    let line = part.outline.as_ref().map_or(0.0, |o| o.width);
    let seed = part.seed.unwrap_or(0);
    let mut laid = Vec::with_capacity(part.solids.len());
    for (i, solid) in part.solids.iter().enumerate() {
        let measured = check(solid, i).and_then(|()| {
            let field = Field::new(solid, part.size)?;
            let deep = field.deepest();
            grooves_fit(solid, deep)?;
            Ok((field, deep))
        });
        let (field, deep) = measured.map_err(|e| format!("solid {i}: {e}"))?;
        // Its shadow falls 0.8 of its height away and its blurs reach
        // half as far again as their radius.
        let height = solid.height.unwrap_or(6.0);
        let halo = if solid.glow.is_some() { 18.0 } else { 0.0 };
        let past = (height * 1.3).max(halo).max(line) + 4.0;
        laid.push(Laid {
            solid,
            field,
            deep,
            margin: (past * SS as f32).ceil() as usize,
            seed: seed.wrapping_mul(0x9e37_79b1) ^ (i as u32 + 1).wrapping_mul(0x85eb_ca6b),
        });
    }
    let (sin, cos) = sin_cos(part.light.unwrap_or(-35.0).to_radians());
    let sun = [sin * ACROSS, -cos * ACROSS, DOWN];
    let ink = part.outline.as_ref().map(|o| (linear(&o.color), o.width));

    // Tiles wide enough that their margins do not outweigh them.
    let widest = laid.iter().map(|l| l.margin).max().unwrap_or(0);
    let side = widest.next_multiple_of(SS).max(128 / SS) * 2;
    let [w, h] = part.size.map(|v| v as usize);
    let (across, down) = ((w * SS).div_ceil(side), (h * SS).div_ceil(side));
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= across * down {
                return done;
            }
            let (x, y) = (i % across * side, i / across * side);
            let size = [side.min(w * SS - x), side.min(h * SS - y)];
            done.push((
                x / SS,
                y / SS,
                size[0] / SS,
                tile(&laid, [x, y], size, sun, ink),
            ));
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let tiles: Vec<_> = std::thread::scope(|scope| {
        let hands: Vec<_> = (1..threads.min(across * down))
            .map(|_| scope.spawn(work))
            .collect();
        let mut all = work();
        for hand in hands {
            all.extend(hand.join().expect("a tile draws without a panic"));
        }
        all
    });
    let mut rgba = vec![0u8; w * h * 4];
    for (x, y, wide, bytes) in tiles {
        for (row, bytes) in bytes.chunks_exact(wide * 4).enumerate() {
            let at = ((y + row) * w + x) * 4;
            rgba[at..at + wide * 4].copy_from_slice(bytes);
        }
    }
    Ok(Image {
        width: part.size[0],
        height: part.size[1],
        rgba,
    })
}

/// One tile's pixels, every solid laid that reaches it.
fn tile(
    laid: &[Laid],
    at: [usize; 2],
    size: [usize; 2],
    sun: V3,
    ink: Option<(V3, f32)>,
) -> Vec<u8> {
    let mut canvas = Canvas {
        rgba: vec![[0.0; 4]; size[0] * size[1]],
        glow: Vec::new(),
        edge: vec![f32::MAX; if ink.is_some() { size[0] * size[1] } else { 0 }],
    };
    let window = |margin: usize| Area {
        x: at[0] as isize - margin as isize,
        y: at[1] as isize - margin as isize,
        w: size[0] + 2 * margin,
        h: size[1] + 2 * margin,
        margin,
    };
    // Nothing shows under the last solid that covers the whole tile.
    let floor = laid
        .iter()
        .enumerate()
        .rposition(|(i, l)| {
            let Some(matter) = l.solid.material.as_ref() else {
                return false;
            };
            let (mid, round) = window(0).round();
            matter.kind != UiMatterKind::Glass
                && l.field.at(mid) + round * STRAY + finish(matter).chips.0 * 3.0 + 1.0 < 0.0
                && laid[i + 1..]
                    .iter()
                    .all(|c| c.solid.cut.is_none() || c.field.at(mid) > round * STRAY)
        })
        .unwrap_or(0);
    for (i, l) in laid.iter().enumerate() {
        let Some(matter) = &l.solid.material else {
            continue;
        };
        if i < floor && l.solid.glow.is_none() {
            continue;
        }
        let area = window(l.margin);
        let (mid, round) = area.round();
        if l.field.at(mid) > round * STRAY + 1.0 {
            continue;
        }
        let cuts: Vec<_> = laid[i + 1..]
            .iter()
            .filter(|c| c.field.at(mid) < round * STRAY + 1.0)
            .filter_map(|c| c.solid.cut.map(|depth| (c.solid, &c.field, depth)))
            .collect();
        lay(&mut canvas, &area, l, matter, &cuts, sun);
    }
    if let Some((ink, width)) = ink {
        for (px, d) in canvas.rgba.iter_mut().zip(&canvas.edge) {
            let under = (0.5 - (d - width) * SS as f32).clamp(0.0, 1.0) * (1.0 - px[3]);
            for k in 0..3 {
                px[k] += ink[k] * under;
            }
            px[3] += under;
        }
    }
    canvas.pixels(size)
}

/// How much faster than a pixel a pixel a field may change: a stroke that
/// narrows does.
const STRAY: f32 = 1.2;

fn check(solid: &UiSolid, index: usize) -> Result<(), String> {
    match (&solid.material, solid.cut) {
        (None, None) => Err("it has neither a `material` to be made of nor a `cut` to make".into()),
        (Some(_), Some(_)) => Err("it is a `cut`, which takes no `material`".into()),
        (None, Some(_)) if index == 0 => Err("it cuts, and nothing is laid before it".into()),
        (None, Some(_)) if solid.height.is_some() => {
            Err("it is a `cut`: write its depth there and no `height`".into())
        }
        (None, Some(_)) if solid.grooves.is_some() => Err(
            "it is a `cut`, which has no face to run `grooves` on: write them on the solid it cuts"
                .into(),
        ),
        (None, Some(_)) if solid.glow.is_some() => Err(
            "it is a `cut`, which has nothing to light: write the `glow` on a solid laid in it"
                .into(),
        ),
        _ => Ok(()),
    }
}

fn grooves_fit(solid: &UiSolid, deep: f32) -> Result<(), String> {
    for (n, groove) in solid.grooves.iter().flatten().enumerate() {
        if groove.inset + groove.width / 2.0 > -deep {
            return Err(format!(
                "groove {n} runs {} px in from the edge, and the solid is {:.0} px deep at its middle",
                groove.inset, -deep
            ));
        }
    }
    Ok(())
}

fn lay(
    canvas: &mut Canvas,
    area: &Area,
    laid: &Laid,
    matter: &UiMatter,
    cuts: &[(&UiSolid, &Field, f32)],
    sun: V3,
) {
    let Laid {
        solid,
        field,
        deep,
        seed,
        ..
    } = laid;
    let (deep, seed) = (*deep, *seed);
    let height = solid.height.unwrap_or(6.0);
    let finish = finish(matter);
    let wear = matter.wear.unwrap_or(0.35);
    let bevel = solid.bevel.unwrap_or(height).max(0.01);
    let profile = solid.profile.unwrap_or(UiProfile::Round);
    let bounds = field.bounds();

    // The distance to its edge, chipped, with the holes later cuts make.
    let mut far = vec![0.0f32; area.w * area.h];
    let chips = finish.chips;
    for (i, d) in far.iter_mut().enumerate() {
        let p = area.place(i);
        let mut v = field.at(p);
        for (_, cut, depth) in cuts {
            if *depth >= height {
                v = v.max(-cut.at(p));
            }
        }
        if chips.0 > 0.0 && wear > 0.0 && v.abs() < 12.0 {
            let n = fbm(seed ^ 0x51, p[0] / chips.1, p[1] / chips.1, 4);
            // A bite here and there and a rough line between them.
            v += wear * chips.0 * ((n - 0.25).max(0.0) * 2.4 + 0.25 * n.abs());
        }
        *d = v;
    }
    // It reaches the tile, or its shadow or its light does.
    if far.iter().all(|d| *d > 1.0) {
        canvas.near(area, &far);
        return;
    }

    // Its height, and the grain over it.
    let cover = |d: f32| (0.5 - d * SS as f32).clamp(0.0, 1.0);
    let mut rise = vec![0.0f32; far.len()];
    let mut tint = vec![1.0f32; far.len()];
    for (i, z) in rise.iter_mut().enumerate() {
        let d = far[i];
        if d > 1.0 {
            continue;
        }
        let inward = (-d).max(0.0);
        let mut v = height * climb(profile, inward / bevel);
        for groove in solid.grooves.iter().flatten() {
            let off = ((inward - groove.inset) / (groove.width / 2.0)).abs();
            if off < 1.0 {
                v -= groove.depth.unwrap_or(groove.width) * (1.0 - off * off).sqrt();
            }
        }
        let p = area.place(i);
        for (cut, shape, depth) in cuts {
            if *depth < height {
                let into = -shape.at(p);
                if into > 0.0 {
                    let slope = cut.bevel.unwrap_or(*depth).max(0.01);
                    v -= depth * climb(cut.profile.unwrap_or(UiProfile::Round), into / slope);
                }
            }
        }
        *z = v;
        let g = grain(matter, seed, p, inward, wear);
        *z += g.relief;
        tint[i] = g.tint;
    }
    // Ridges stand over the ground round them and hollows under it.
    let mean = blur(
        &rise,
        area.w,
        area.h,
        ((height * 0.45).max(1.5) * SS as f32) as usize,
    );

    canvas.near(area, &far);
    canvas.shade(area, &far, height, sun);
    let color = linear(&matter.color);
    let turn = [
        (
            (bounds[0] + bounds[2]) / 2.0,
            (bounds[2] - bounds[0]).max(1.0) / 2.0,
        ),
        (
            (bounds[1] + bounds[3]) / 2.0,
            (bounds[3] - bounds[1]).max(1.0) / 2.0,
        ),
    ];
    let light = solid.glow.as_ref().map(|g| (linear(&g.color), g.strength));
    let mut lit = vec![0.0f32; if light.is_some() { far.len() } else { 0 }];
    for y in 0..area.h {
        for x in 0..area.w {
            let i = y * area.w + x;
            let mut a = cover(far[i]);
            let own = area.own(i);
            // A glowing solid's margin counts too: its halo comes from there.
            if a <= 0.0 || (own.is_none() && light.is_none()) {
                continue;
            }
            let z = |x: usize, y: usize| rise[y * area.w + x];
            let span = SS as f32 / 2.0;
            let dx = (z((x + 1).min(area.w - 1), y) - z(x.saturating_sub(1), y)) * span;
            let dy = (z(x, (y + 1).min(area.h - 1)) - z(x, y.saturating_sub(1))) * span;
            // An edge stands no steeper than a wall the eye still sees.
            let steep = (dx * dx + dy * dy).sqrt();
            let ease = if steep > 2.4 { 2.4 / steep } else { 1.0 };
            let n = unit([-dx * ease, -dy * ease, 1.0]);
            let p = area.place(i);
            let slope = [
                (p[0] - turn[0].0) / turn[0].1,
                (p[1] - turn[1].0) / turn[1].1,
            ];

            let stand = (rise[i] - mean[i]) / (height * 0.3 + 1.6);
            let hollow = (-stand).clamp(0.0, 1.0);
            let ridge = stand.clamp(0.0, 1.0);
            let patch = 0.5 + 0.5 * fbm(seed ^ 0xa7, p[0] / 34.0, p[1] / 34.0, 3);
            let rub = smooth(0.06, 0.5, ridge * (0.45 + 1.1 * patch)) * wear;
            let dirt = hollow * (0.35 + 0.65 * patch) * wear;

            let mut tone = color.map(|c| c * tint[i]);
            let paler = match matter.kind {
                UiMatterKind::Metal => 0.45,
                UiMatterKind::Paper | UiMatterKind::Glass | UiMatterKind::Enamel => 0.0,
                _ => 0.3,
            };
            // Rubbed bare: a dark patina gives way to the matter under it, of
            // the same hue.
            let luma = (0.3 * tone[0] + 0.6 * tone[1] + 0.1 * tone[2]).max(0.001);
            let bared = 1.0 + (0.9 / luma.sqrt() - 1.0).max(0.0) * paler * 2.2 * rub;
            for t in &mut tone {
                *t *= bared;
                *t *= 1.0 - 0.85 * dirt;
            }
            let rough = (finish.rough * (1.0 - 0.35 * rub) + 0.35 * dirt).clamp(0.04, 1.0);
            let sky = 1.0 - 0.55 * hollow;
            let fall = 1.0 + 0.09 * (slope[0] * sun[0] + slope[1] * sun[1]) / ACROSS;
            let out = surface(&finish, tone, rough, n, sun, slope, sky);
            let mut out = out.map(|c| c * fall);
            if matter.kind == UiMatterKind::Glass {
                // The thicker its rim looks, the less it lets through.
                let rim = 1.0 - n[2];
                let bright = out[0].max(out[1]).max(out[2]);
                a *= (0.42 + 0.9 * rim + 0.6 * (bright - 0.6).max(0.0)).min(1.0);
            }
            if let Some((color, strength)) = light {
                // From within: strongest at its middle, held back by what
                // stands up from it and by its grain.
                let inward = smooth(0.0, 1.0, far[i] / deep.min(-0.01));
                let ember = 0.8 + 0.4 * swell(seed ^ 0xe3, p[0] / 150.0, p[1] / 80.0);
                let through = (0.06 + 0.94 * inward * inward)
                    * ember
                    * tint[i]
                    * tint[i]
                    * (1.0 - 0.5 * ridge);
                for k in 0..3 {
                    out[k] = out[k] * (1.0 + strength * color[k]) + color[k] * strength * through;
                }
                lit[i] = a;
            }
            if let Some(at) = own {
                canvas.over(at, out, a);
            }
        }
    }
    if let Some((color, strength)) = light {
        canvas.halo(area, &lit, color, strength);
    }
}

/// The share of its height a solid has this share of its bevel in.
fn climb(profile: UiProfile, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match profile {
        UiProfile::Round => (1.0 - (1.0 - t) * (1.0 - t)).sqrt(),
        UiProfile::Chamfer => t,
        UiProfile::Cove => 1.0 - (1.0 - t * t).sqrt(),
    }
}

/// Light from a surface. A flat one facing the eye comes out as the colour
/// it was given, so an author gets the colour they wrote.
fn surface(f: &Finish, tone: V3, rough: f32, n: V3, sun: V3, slope: [f32; 2], sky: f32) -> V3 {
    let facing = dot(n, sun).max(0.0) / DOWN;
    // Near the picture's side the eye sees a flat face at a slant.
    let eye = unit([slope[0] * 0.16, slope[1] * 0.16, 1.0]);
    let half = unit([sun[0] + eye[0], sun[1] + eye[1], sun[2] + eye[2]]);
    let tight = 2.0 / (rough * rough * rough).max(0.0008);
    // Over what a level face gives back, which its colour already holds.
    let level = pow(half[2], tight);
    let glint = (pow(dot(n, half).max(0.0), tight) - level).max(0.0) / (1.0 - level).max(0.05)
        * f.shine
        * (1.0 - rough * 0.6);
    let over = 0.5 - 0.5 * n[1];
    // A dark rough face drinks light; polish shines whatever its colour.
    let luma = 0.3 * tone[0] + 0.6 * tone[1] + 0.1 * tone[2];
    let bare = (luma.max(0.0).sqrt() * 1.4 + (0.3 - rough).max(0.0) * 3.0).min(1.0);
    if f.metal {
        let toward = 2.0 * dot(n, eye);
        let seen = [0, 1, 2].map(|k| toward * n[k] - eye[k]);
        let room = room(dot(seen, sun), rough) / room(DOWN, rough);
        let body = (0.72 * room + 0.28 * facing * (0.6 + 0.8 * over)) * sky;
        tone.map(|c| {
            let v = c * body;
            // Past full light its own colour gives way to the lamp's.
            v + (body - 1.0).max(0.0) * 0.3 * (1.0 - c) * c.sqrt()
                + glint * (0.62 * c.sqrt() + 0.25 * bare)
        })
    } else {
        let body = (0.3 + 0.24 * over) * sky + 0.58 * facing * (0.5 + 0.5 * sky);
        let rim = pow(1.0 - n[2].clamp(0.0, 1.0), 3.0) * f.shine * 0.5 * over;
        tone.map(|c| c * body + (glint * 0.8 + rim) * bare)
    }
}

/// What a mirror sees toward the light and away from it: a dark floor, a
/// horizon and a bright sky, blurred as the mirror is rough.
fn room(toward: f32, rough: f32) -> f32 {
    let soft = 0.1 + 0.7 * rough;
    0.07 + 0.42 * smooth(-0.1 - soft, 0.1 + soft, toward)
        + 1.5 * smooth(0.7 - soft, 0.98 + soft, toward)
}

fn grain(m: &UiMatter, seed: u32, p: [f32; 2], inward: f32, wear: f32) -> Grain {
    let size = m.grain.unwrap_or(1.0);
    let (s, c) = sin_cos(m.angle.unwrap_or(0.0).to_radians());
    let u = (p[0] * c + p[1] * s) / size;
    let v = (p[1] * c - p[0] * s) / size;
    let mut relief = 0.0;
    let mut tint = 1.0;
    match m.kind {
        UiMatterKind::Metal => {
            let brush = 0.6 * simplex2(seed, u * 0.012, v * 0.75)
                + 0.4 * simplex2(seed ^ 1, u * 0.05, v * 0.33);
            let beaten = swell(seed ^ 2, u * 0.016, v * 0.016);
            relief += 0.04 * brush + (0.2 + 0.9 * wear) * beaten;
            tint += 0.06 * brush + 0.22 * wear * beaten;
            let pit = worley2(seed ^ 3, u * 0.11, v * 0.11).f1;
            let pits =
                smooth(0.24, 0.08, pit) * smooth(0.0, 0.4, fbm(seed ^ 4, u * 0.02, v * 0.02, 2));
            relief -= 0.5 * pits * wear;
            let stain = smooth(-0.05, 0.6, fbm(seed ^ 5, u * 0.014, v * 0.014, 4));
            tint *= (1.0 - 0.5 * wear * pits) * (1.0 - 0.35 * wear * stain);
            // Scratches, a few directions of them, broken off by noise.
            for (k, (sin, cos)) in [(0.34, 0.94), (-0.5, 0.866), (0.77, 0.64)]
                .into_iter()
                .enumerate()
            {
                let (a, b) = (u * cos + v * sin, v * cos - u * sin);
                let k = seed ^ (16 + k as u32);
                let line = 1.0 - (simplex2(k, a * 0.006, b * 0.1) * 9.0).abs();
                let here = smooth(0.45, 0.8, simplex2(k ^ 8, a * 0.016, b * 0.05));
                let cut = line.max(0.0) * here * wear;
                relief -= 0.2 * cut;
                tint += 0.25 * cut;
            }
        }
        UiMatterKind::Wood => {
            let bend = 7.0 * simplex2(seed, u * 0.004, v * 0.012)
                + 2.0 * simplex2(seed ^ 1, u * 0.015, v * 0.04);
            let ring = (v + bend) * 0.075 + 1.6 * fbm(seed ^ 2, u * 0.0022, v * 0.013, 2);
            let f = ring - ring.floor();
            let dark = smooth(0.35, 0.86, f) * (1.0 - smooth(0.9, 1.0, f));
            let fibre = 0.6 * simplex2(seed ^ 3, u * 0.018, v * 0.55)
                + 0.4 * simplex2(seed ^ 4, u * 0.05, v * 1.1);
            let pore = smooth(0.42, 0.8, simplex2(seed ^ 5, u * 0.035, v * 0.8));
            tint *= (1.0 - 0.42 * dark) * (1.0 + 0.12 * fibre) * (1.0 - 0.35 * pore);
            tint *= 1.0 + 0.16 * simplex2(seed ^ 6, u * 0.006, v * 0.02);
            relief += 0.22 * fibre - 0.45 * dark - 0.5 * pore;
        }
        UiMatterKind::Stone => {
            let body = swell(seed, u * 0.02, v * 0.02);
            let grit = simplex2(seed ^ 1, u * 0.6, v * 0.6);
            relief += 2.6 * body + 0.16 * grit;
            tint *= 1.0 + 0.2 * fbm(seed ^ 2, u * 0.012, v * 0.012, 3) + 0.07 * grit + 0.25 * body;
            let warp = 0.35 * fbm(seed ^ 3, u * 0.02, v * 0.02, 3);
            let split = worley2(seed ^ 4, u * 0.0105 + warp, v * 0.0105 - warp).edge();
            let here = smooth(
                0.0,
                0.35,
                simplex2(seed ^ 5, u * 0.006, v * 0.006) + wear - 0.45,
            );
            let crack = smooth(0.045, 0.0, split) * here;
            relief -= 2.2 * crack;
            tint *= 1.0 - 0.6 * crack;
        }
        UiMatterKind::Paper => {
            let fibre = simplex2(seed, u * 0.09, v * 0.5) * 0.5
                + simplex2(seed ^ 1, u * 0.55, v * 0.12) * 0.5;
            let crumple = 1.0 - fbm(seed ^ 2, u * 0.013, v * 0.013, 4).abs() * 2.0;
            relief += 0.1 * fibre + 0.9 * crumple;
            let stain = smooth(0.0, 0.5, fbm(seed ^ 3, u * 0.009, v * 0.009, 5));
            tint *= 1.0 + 0.05 * fibre - 0.28 * wear * stain;
            // Handled and singed along its edge.
            let edge = inward + 9.0 * fbm(seed ^ 4, u * 0.03, v * 0.03, 3);
            tint *= 1.0 - 0.75 * wear * exp(-edge.max(0.0) / 13.0);
        }
        UiMatterKind::Leather => {
            let cell = worley2(seed, u * 0.17, v * 0.17);
            let fold = 1.0 - fbm(seed ^ 1, u * 0.016, v * 0.016, 3).abs() * 2.2;
            relief += 0.75 * smooth(0.0, 0.32, cell.edge()) + 0.7 * fold;
            tint *= 0.86 + 0.14 * smooth(0.0, 0.3, cell.edge());
            tint *= 1.0 + 0.2 * fbm(seed ^ 2, u * 0.012, v * 0.012, 3);
        }
        UiMatterKind::Cloth => {
            // Folds run with the thread, the weave across both.
            let fold = simplex2(seed, u * 0.007, v * 0.045)
                + 0.5 * simplex2(seed ^ 1, u * 0.012, v * 0.11);
            let warp = simplex2(seed ^ 2, u * 0.05, v * 0.9);
            let weft = simplex2(seed ^ 3, u * 0.9, v * 0.12);
            relief += 2.4 * fold + 0.12 * (warp + weft);
            tint *= 1.0 + 0.3 * fold + 0.1 * warp + 0.06 * weft;
            tint *= 1.0 - 0.35 * wear * smooth(0.0, 0.5, fbm(seed ^ 4, u * 0.015, v * 0.015, 4));
        }
        UiMatterKind::Glass => {}
        UiMatterKind::Enamel => {
            relief += 0.25 * simplex2(seed, u * 0.025, v * 0.025);
            tint *= 1.0 - 0.25 * exp(-inward / 5.0);
        }
    }
    Grain { relief, tint }
}

impl Canvas {
    /// Notes how near the solid's edge lies, for the line round it all.
    fn near(&mut self, area: &Area, far: &[f32]) {
        if self.edge.is_empty() {
            return;
        }
        for (i, d) in far.iter().enumerate() {
            if let Some(at) = area.own(i) {
                self.edge[at] = self.edge[at].min(*d);
            }
        }
    }

    fn over(&mut self, at: usize, color: V3, a: f32) {
        let px = &mut self.rgba[at];
        for k in 0..3 {
            px[k] = color[k] * a + px[k] * (1.0 - a);
        }
        px[3] = a + px[3] * (1.0 - a);
    }

    /// The shadow a solid throws over what is already laid.
    fn shade(&mut self, area: &Area, far: &[f32], height: f32, sun: V3) {
        if height <= 0.0 {
            return;
        }
        let mask: Vec<f32> = far
            .iter()
            .map(|d| (0.5 - d * SS as f32).clamp(0.0, 1.0))
            .collect();
        let near = blur(
            &mask,
            area.w,
            area.h,
            ((height * 0.3).max(1.0) * SS as f32) as usize,
        );
        let wide = blur(
            &mask,
            area.w,
            area.h,
            ((height * 0.7).max(1.5) * SS as f32) as usize,
        );
        let off = [0, 1].map(|k| (sun[k] / ACROSS * height * 0.8 * SS as f32).round() as isize);
        for (i, wide) in wide.iter().enumerate() {
            let Some(at) = area.own(i) else { continue };
            let (sx, sy) = (
                (i % area.w) as isize + off[0],
                (i / area.w) as isize + off[1],
            );
            let cast = if sx >= 0 && sy >= 0 && (sx as usize) < area.w && (sy as usize) < area.h {
                near[sy as usize * area.w + sx as usize]
            } else {
                0.0
            };
            let dark = (1.0 - 0.55 * cast) * (1.0 - 0.4 * wide);
            for v in &mut self.rgba[at][..3] {
                *v *= dark;
            }
        }
    }

    /// Light a glowing solid throws round it, over what is laid and past it.
    fn halo(&mut self, area: &Area, lit: &[f32], color: V3, strength: f32) {
        let near = blur(lit, area.w, area.h, 4 * SS);
        let wide = blur(lit, area.w, area.h, 12 * SS);
        if self.glow.is_empty() {
            self.glow = vec![[0.0; 3]; self.rgba.len()];
        }
        for i in 0..lit.len() {
            let Some(at) = area.own(i) else { continue };
            let v = strength * (0.35 * near[i] + 0.3 * wide[i]) * (1.0 - lit[i]);
            for k in 0..3 {
                self.glow[at][k] += color[k] * v;
            }
        }
    }

    fn pixels(self, size: [usize; 2]) -> Vec<u8> {
        let [w, h] = size.map(|v| v / SS);
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let mut sum = [0.0f32; 4];
                for sy in 0..SS {
                    for sx in 0..SS {
                        let at = (y * SS + sy) * size[0] + x * SS + sx;
                        let mut px = self.rgba[at];
                        if let Some(g) = self.glow.get(at) {
                            // A picture cannot add light to the scene behind
                            // it: past the part its halo covers a little.
                            let bright = g[0].max(g[1]).max(g[2]).min(1.0);
                            for k in 0..3 {
                                px[k] += g[k];
                            }
                            px[3] += (1.0 - px[3]) * bright;
                        }
                        for k in 0..3 {
                            sum[k] += shoulder(px[k], px[3]);
                        }
                        sum[3] += px[3];
                    }
                }
                let a = sum[3];
                for v in &sum[..3] {
                    rgba.push(if a > 0.0 { encode(v / a) } else { 0 });
                }
                rgba.push((a / (SS * SS) as f32 * 255.0).round().clamp(0.0, 255.0) as u8);
            }
        }
        rgba
    }
}

/// Light over 0.75 eases toward white instead of stopping there.
fn shoulder(v: f32, a: f32) -> f32 {
    if a <= 0.0 {
        return 0.0;
    }
    let c = v / a;
    let c = if c > 0.75 {
        0.75 + 0.25 * (1.0 - exp(-(c - 0.75) / 0.25))
    } else {
        c
    };
    c * a
}

fn encode(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * pow(v, 1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

fn linear(hex: &Hex) -> V3 {
    let n = u32::from_str_radix(&hex.0[1..], 16).expect("the schema checked the colour");
    [16, 8, 0].map(|s| {
        let v = (n >> s & 255) as f32 / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            pow((v + 0.055) / 1.055, 2.4)
        }
    })
}

/// Three box blurs, each `r` samples to a side: near a Gaussian.
fn blur(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut a = src.to_vec();
    if r == 0 || w == 0 || h == 0 {
        return a;
    }
    let mut b = vec![0.0; a.len()];
    let r = (r / 2).max(1);
    for _ in 0..3 {
        across(&a, &mut b, w, r);
        down(&b, &mut a, w, h, r);
    }
    a
}

fn across(src: &[f32], dst: &mut [f32], w: usize, r: usize) {
    let share = 1.0 / (2 * r + 1) as f32;
    for (src, dst) in src.chunks_exact(w).zip(dst.chunks_exact_mut(w)) {
        let at = |i: isize| f64::from(src[i.clamp(0, w as isize - 1) as usize]);
        let r = r as isize;
        let mut sum: f64 = (-r..=r).map(at).sum();
        for (i, out) in dst.iter_mut().enumerate() {
            *out = sum as f32 * share;
            sum += at(i as isize + 1 + r) - at(i as isize - r);
        }
    }
}

/// Down the columns, a row of sums at a time: a column at a time misses the
/// cache at every sample.
fn down(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
    let share = 1.0 / (2 * r + 1) as f32;
    let row = |i: isize| &src[i.clamp(0, h as isize - 1) as usize * w..][..w];
    let r = r as isize;
    let mut sums = vec![0.0f64; w];
    for i in -r..=r {
        for (sum, v) in sums.iter_mut().zip(row(i)) {
            *sum += f64::from(*v);
        }
    }
    for (i, dst) in dst.chunks_exact_mut(w).enumerate() {
        let (enter, leave) = (row(i as isize + 1 + r), row(i as isize - r));
        for x in 0..w {
            dst[x] = sums[x] as f32 * share;
            sums[x] += f64::from(enter[x]) - f64::from(leave[x]);
        }
    }
}

fn fbm(seed: u32, x: f32, y: f32, octaves: u32) -> f32 {
    let (mut sum, mut amp, mut f) = (0.0, 0.5, 1.0);
    for o in 0..octaves {
        sum += amp * simplex2(seed.wrapping_add(o * 101), x * f, y * f);
        amp *= 0.5;
        f *= 2.03;
    }
    sum
}

/// Relief whose finer waves lie flatter than its broad ones: worn, not torn.
fn swell(seed: u32, x: f32, y: f32) -> f32 {
    let (mut sum, mut amp, mut f) = (0.0, 0.64, 1.0);
    for o in 0..5 {
        sum += amp * simplex2(seed.wrapping_add(o * 101), x * f, y * f);
        amp *= 0.36;
        f *= 2.03;
    }
    sum
}

fn smooth(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(v: V3) -> V3 {
    let l = dot(v, v).sqrt();
    v.map(|c| c / l)
}
