//! Terrain brushes and hole maps on a ground's grid of samples
//! ([`super::edits`]).
use super::edits::Rect;
use super::{TerrainControl, TerrainData};
use glam::{DVec2, Vec2};
use std::sync::Arc;

/// Modes match the public TerrainBrush declaration: raise, lower,
/// flatten, smooth, paint, hole, fill.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    pub mode: u32,
    /// Its centre in samples of the ground's grid.
    pub center: DVec2,
    /// The height flatten pulls to (the terrain's metres, as those below).
    pub height: f32,
    pub radius: f32,
    pub falloff: f32,
    pub strength: f32,
    pub layer: usize,
}

/// The brush's weight at distance `d` from its centre: 1 inside the
/// unfaded part, smoothly to 0 at the radius.
fn weight(d: f32, radius: f32, falloff: f32) -> f32 {
    if d >= radius {
        return 0.0;
    }
    let inner = radius * (1.0 - falloff.clamp(0.0, 1.0));
    if d <= inner {
        return 1.0;
    }
    let t = (d - inner) / (radius - inner).max(1e-6);
    let s = 1.0 - t;
    s * s * (3.0 - 2.0 * s)
}

impl Brush {
    /// Its weight at a point of the grid. Read off the grid alone, so every
    /// terrain that holds a sample moves it alike, bit for bit.
    fn at(&self, cell: DVec2, x: f64, z: f64) -> f32 {
        let o = (DVec2::new(x, z) - self.center) * cell;
        weight(
            (o.x * o.x + o.y * o.y).sqrt() as f32,
            self.radius,
            self.falloff,
        )
    }

    /// The whole numbers from `first` to `last` within its radius along
    /// axis `k`, of points `per` to a sample whose number 0 lies at `from`.
    fn span(
        &self,
        cell: DVec2,
        k: usize,
        from: f64,
        per: f64,
        first: i64,
        last: i64,
    ) -> std::ops::RangeInclusive<i64> {
        let r = f64::from(self.radius) / cell[k];
        let at = |v: f64| (v - from) * per;
        let lo = (at(self.center[k] - r).floor() as i64).max(first);
        lo..=(at(self.center[k] + r).ceil() as i64).min(last)
    }
}

/// Applies one brush to checked terrain data, returning touched samples.
/// It moves the halo with the field and counts it not. A painted control
/// map grows to `pages`.
pub fn apply(d: &mut TerrainData, b: &Brush, pages: usize) -> u32 {
    match b.mode {
        4 => return paint(d, b, pages),
        5.. => return cut(d, b),
        _ => {}
    }
    let cell = d.cell().as_dvec2();
    let from = d.start.map(f64::from);
    let (cols, rows) = (i64::from(d.columns), i64::from(d.rows));
    let past = i64::from(d.halo_samples());
    // Smoothing reads the unedited field, independent of visitation order.
    let old = (b.mode == 3).then(|| d.clone());
    let heights = Arc::make_mut(&mut d.heights);
    let mut halo = d.halo.as_mut().map(|h| Arc::make_mut(&mut h.heights));
    let strength = b.strength;
    let mut touched = 0;
    for r in b.span(cell, 1, from[1], 1.0, -past, rows - 1 + past) {
        for col in b.span(cell, 0, from[0], 1.0, -past, cols - 1 + past) {
            let w = b.at(cell, from[0] + col as f64, from[1] + r as f64);
            if w <= 0.0 {
                continue;
            }
            let own = (0..cols).contains(&col) && (0..rows).contains(&r);
            let sample = match &mut halo {
                _ if own => &mut heights[(r * cols + col) as usize],
                Some(halo) => &mut halo[((r + past) * (cols + 2 * past) + col + past) as usize],
                None => continue,
            };
            let h = *sample;
            *sample = match (b.mode, &old) {
                (0, _) => h + strength * w,
                (1, _) => h - strength * w,
                (_, Some(old)) => {
                    let around = old.at(col - 1, r)
                        + old.at(col + 1, r)
                        + old.at(col, r - 1)
                        + old.at(col, r + 1);
                    h + (around * 0.25 - h) * (strength.min(1.0) * w)
                }
                _ => h + (b.height - h) * (strength.min(1.0) * w),
            };
            touched += u32::from(own);
        }
    }
    touched
}

/// Sets cells of `d` and its halo: `over` answers the columns and rows (from
/// the field's first cell) to look at and `to` a cell's byte (`None`: as it
/// was). Answers how many of the field's own `count` counts, given the byte
/// before and after.
fn set_cells(
    d: &mut TerrainData,
    over: [std::ops::RangeInclusive<i64>; 2],
    to: impl Fn(i64, i64) -> Option<u8>,
    count: impl Fn(u8, u8) -> bool,
) -> u32 {
    let (cx, cz) = d.cells();
    let past = i64::from(d.halo_samples());
    let across = i64::from(cx) + 2 * past;
    let blank = |map: &Option<Arc<[u8]>>, n: i64| {
        map.as_ref()
            .map_or_else(|| vec![0u8; n as usize], |h| h.to_vec())
    };
    let mut holes = blank(&d.holes, i64::from(cx) * i64::from(cz));
    let down = i64::from(cz) + 2 * past;
    let mut around = d.halo.as_ref().map(|h| blank(&h.holes, across * down));
    let mut touched = 0;
    let [columns, rows] = over;
    for r in rows {
        for c in columns.clone() {
            let Some(v) = to(c, r) else { continue };
            if (0..i64::from(cx)).contains(&c) && (0..i64::from(cz)).contains(&r) {
                let cell = &mut holes[(r * i64::from(cx) + c) as usize];
                touched += u32::from(count(*cell, v));
                *cell = v;
            } else if let Some(around) = &mut around {
                around[((r + past) * across + c + past) as usize] = v;
            }
        }
    }
    // Any non-zero byte cuts its cell (og.terrain.setHoles takes them all).
    let kept = |m: Vec<u8>| m.iter().any(|b| *b != 0).then(|| m.into());
    d.holes = kept(holes);
    if let (Some(halo), Some(around)) = (&mut d.halo, around) {
        halo.holes = kept(around);
    }
    touched
}

/// Cut or fill cells whose centres weigh at least half.
fn cut(d: &mut TerrainData, b: &Brush) -> u32 {
    let cell = d.cell().as_dvec2();
    let (cx, cz) = d.cells();
    let past = i64::from(d.halo_samples());
    let from = d.start.map(|v| f64::from(v) + 0.5);
    let over = [(0, cx), (1, cz)]
        .map(|(k, n)| b.span(cell, k, from[k], 1.0, -past, i64::from(n) - 1 + past));
    let to = |c: i64, r: i64| {
        let w = b.at(cell, from[0] + c as f64, from[1] + r as f64);
        (w * b.strength.min(1.0) >= 0.5).then_some(u8::from(b.mode == 5))
    };
    set_cells(d, over, to, |_, _| true)
}

/// The columns and rows of `rect`'s cells that `d` or its halo has, and
/// where each lies in the rectangle.
fn cells_of(
    d: &TerrainData,
    rect: &Rect,
) -> (
    [std::ops::RangeInclusive<i64>; 2],
    impl Fn(i64, i64) -> usize + use<>,
) {
    let (cx, cz) = d.cells();
    let past = i64::from(d.halo_samples());
    let first = [0, 1].map(|k| i64::from(rect.start[k]) - i64::from(d.start[k]));
    let over = [(0, cx), (1, cz)].map(|(k, n)| {
        first[k].max(-past)..=(first[k] + i64::from(rect.size[k])).min(i64::from(n) + past) - 1
    });
    let across = i64::from(rect.size[0]);
    (over, move |c, r| {
        ((r - first[1]) * across + c - first[0]) as usize
    })
}

/// Replaces the cells of `rect` with `cells`; answers those of the field's
/// own that opened or closed.
pub(super) fn set_holes(d: &mut TerrainData, rect: &Rect, cells: &[u8]) -> u32 {
    let (over, at) = cells_of(d, rect);
    set_cells(
        d,
        over,
        |c, r| Some(cells[at(c, r)]),
        |a, b| (a != 0) != (b != 0),
    )
}

/// Cuts the cells of `rect` that `covered` says; answers the field's own.
pub(super) fn cut_where(d: &mut TerrainData, rect: &Rect, covered: impl Fn(usize) -> bool) -> u32 {
    let (over, at) = cells_of(d, rect);
    set_cells(d, over, |c, r| covered(at(c, r)).then_some(1), |_, _| true)
}

fn paint(d: &mut TerrainData, b: &Brush, pages: usize) -> u32 {
    let past = d.halo_samples();
    let (columns, rows) = (d.columns, d.rows);
    let cell = d.cell().as_dvec2();
    let from = d.start.map(f64::from);
    let control = d.control.get_or_insert_with(|| {
        let side = |n: u32| (n + 2 * past).clamp(2, 1024);
        let (width, height) = (side(columns), side(rows));
        TerrainControl {
            width,
            height,
            rgba: [255, 0, 0, 0].repeat((width * height) as usize).into(),
            tracks: false,
        }
    });
    let mut rgba = control.rgba.to_vec();
    let page = (control.width * control.height * 4) as usize;
    // Its tracks stay the last page, whatever layers are added.
    let tracks = rgba.split_off(page * control.pages() as usize);
    let pages = pages.max(control.pages() as usize);
    rgba.resize(page * pages, 0);
    let (per, first) = control.placed(columns, rows, past);
    let (per, first) = (per.as_dvec2(), first.as_dvec2());
    // The grid's place of texel `t` along axis `k`.
    let place = |k: usize, t: i64| from[k] + (t as f64 - first[k]) / per[k];
    let over = |k: usize, n: u32| b.span(cell, k, place(k, 0), per[k], 0, i64::from(n) - 1);
    let own = Vec2::new((columns - 1) as f32, (rows - 1) as f32).as_dvec2();
    let mut touched = 0;
    for y in over(1, control.height) {
        for x in over(0, control.width) {
            let at = DVec2::new(place(0, x), place(1, y));
            let w = b.at(cell, at.x, at.y) * b.strength.min(1.0);
            if w <= 0.0 {
                continue;
            }
            let k = ((y * i64::from(control.width) + x) * 4) as usize;
            for ch in 0..4 * pages {
                let at = (ch / 4) * page + k + ch % 4;
                let v = rgba[at] as f32 / 255.0;
                let to = if ch == b.layer { 1.0 } else { 0.0 };
                rgba[at] = ((v + (to - v) * w) * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            // The halo is a neighbour's: painted, not counted.
            let in_own = at - DVec2::from(from);
            touched +=
                u32::from(in_own.cmpge(own * -1e-6).all() && in_own.cmple(own * 1.000001).all());
        }
    }
    rgba.extend(tracks);
    control.rgba = rgba.into();
    touched
}
