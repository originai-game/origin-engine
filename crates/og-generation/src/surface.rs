//! Differentiate unquantized relief across the wrap of a tile or beyond a cut's edges.
mod solid;
use og_api::wire::{self, SurfaceDesc, SurfaceMaps, SurfacePattern};
use og_core::color::{linear_to_srgb8, srgb8_to_linear};
use og_core::hash::{mix64, unit24_of64};
use og_core::math::{sin, sin_cos, smoothstep};
use og_core::noise::{perlin2_periodic, worley2_periodic};
use std::f32::consts::TAU;

/// Crystals of granite in a repeat whose other structure is at its natural
/// size, and beds of sandstone in one of no given grain.
const GRANITE: u32 = 83;
/// Metres across a crystal of granite of no given grain: medium-grained rock
/// has 1 to 5 mm.
const CRYSTAL: f32 = 0.004;
const SANDSTONE: u32 = 9;

#[derive(Default)]
struct Grain {
    height: f32,
    tint: [f32; 3],
    roughness: f32,
    metal: f32,
}

/// How many times finer than its natural share of a repeat a structure is.
#[derive(Clone, Copy)]
struct Fineness {
    x: f32,
    y: f32,
    /// The most cells of the finest octave: two texels each.
    most: u32,
    /// How far sandstone has split into its leaves, 0 to 1.
    leaves: f32,
}

impl Fineness {
    /// More cells, never the same ones again: a finer grain does not repeat
    /// inside the tile.
    fn cells(self, nx: u32, ny: u32) -> [u32; 2] {
        [(nx, self.x), (ny, self.y)].map(|(n, k)| ((n as f32 * k).round() as u32).max(1))
    }
}

/// What lies uppermost at (u, v) of `each` straight pieces strewn over every
/// one of `n` × `n` cells of a repeat, up to `long` cells long and `wide`
/// half across: how round its back is there (0 past its edge) and its own
/// draws, for its colour and what it lies over.
fn strewn(seed: u32, (u, v): (f32, f32), n: i32, each: u64, long: f32, wide: f32) -> (f32, u64) {
    let (x, y) = (u * n as f32, v * n as f32);
    let (cx, cy) = (x.floor() as i32, y.floor() as i32);
    let mut top = (0., 0);
    for (i, j) in (-1..=1).flat_map(|j| (-1..=1).map(move |i| (cx + i, cy + j))) {
        let cell = (i.rem_euclid(n) as u64) << 32 | j.rem_euclid(n) as u64;
        for k in 0..each {
            let id = mix64(mix64(u64::from(seed) << 8 | k) ^ cell);
            if id <= top.1 {
                continue;
            }
            let of = |k: u64| unit24_of64(mix64(id ^ k));
            let (sin, cos) = sin_cos(TAU * of(1));
            let (dx, dy) = (x - i as f32 - of(2), y - j as f32 - of(3));
            let half = 0.5 * long * (0.55 + 0.45 * of(4));
            let along = dx * cos + dy * sin;
            // Few lie straight.
            let bow = 0.22 * (of(5) - 0.5) * (along * along / half - half);
            let past = (along.abs() - half).max(0.);
            let wide = wide * (0.55 + 0.45 * of(10));
            let off = ((dy * cos - dx * sin - bow).powi(2) + past * past).sqrt() / wide;
            if off < 1. {
                top = (1. - off * off, id);
            }
        }
    }
    top
}

fn sample(pattern: SurfacePattern, seed: u32, u: f32, v: f32, age: f32, k: Fineness) -> Grain {
    let noise = |key, x, y, nx: u32, ny: u32| {
        perlin2_periodic(seed ^ key, x * nx as f32, y * ny as f32, nx, ny)
    };
    let scaled = |key, x, y, n: u32| {
        let [nx, ny] = k.cells(n, n);
        noise(key, x, y, nx, ny)
    };
    // Beds stay as long as they were however thin they get.
    let drift = noise(1, u, v, 4, k.cells(3, 3)[1]);
    let x = u + 0.035 / k.x * drift;
    let y = v + 0.035 / k.y * noise(2, u, v, 3, 5);
    let [nx, ny] = k.cells(137, 137).map(|n| n.min(k.most.max(137)));
    let fine = noise(3, x, y, nx, ny);
    let matte = |height, tint, roughness| Grain {
        height,
        tint,
        roughness,
        metal: 0.,
    };
    let wave = |t| sin(TAU * t);
    let centre = |t: f32| (t - t.round()).abs();
    match pattern {
        SurfacePattern::Wood => {
            let knot = worley2_periodic(seed ^ 70, u * 3., v * 2., 3, 2);
            let heart = 1. - smoothstep(0.03, 0.34, knot.f1);
            let grain = u + 0.024 * drift + 0.032 * heart + 0.008 * noise(71, u, v, 11, 2);
            let ring = 0.5 + 0.5 * wave(19. * grain + 0.4 * wave(4. * grain) + 3. * heart);
            let late = smoothstep(0.61, 1., ring);
            let fibre = noise(72, grain, v, 118, 6);
            let split = age * smoothstep(0.26, 0.56, noise(73, grain, v, 67, 3));
            let value = 1.12 - 0.38 * late - 0.65 * heart + 0.42 * fibre - 0.48 * split;
            return matte(
                0.51 + 0.12 * late + 0.21 * fibre + 0.045 * fine - 0.35 * split,
                [
                    value,
                    value * (1. - 0.13 * late),
                    value * (0.85 + 0.38 * age),
                ],
                0.51 + 0.14 * fibre + 0.22 * age,
            );
        }
        SurfacePattern::Brick => {
            let row = 8. * v + 0.025 * drift + 0.014 * fine;
            let col = 4. * u + 0.5 * row.floor().rem_euclid(2.) + 0.008 * fine;
            let id = noise(74, (col.floor() + 0.5) / 4., (row.floor() + 0.5) / 8., 4, 8);
            let edge = (centre(col) * 2.).min(centre(row));
            let face = smoothstep(0.024, 0.081, edge - age * 0.11 * fine.abs());
            let clay = 0.94 + 0.47 * id + 0.25 * drift + 0.36 * fine;
            let mortar = 0.67 + 0.3 * fine;
            return matte(
                0.19 + face * (0.56 + 0.14 * id) + 0.1 * fine,
                [1., 1.85, 2.6].map(|t| mortar * t * (1. - face) + clay * face),
                0.92 - 0.18 * face + 0.13 * fine,
            );
        }
        SurfacePattern::Metal => {
            let brush = noise(75, u, v, 3, 179);
            let pit = smoothstep(0.21, 0.55, noise(76, x, y, 37, 37) + 0.4 * fine);
            let oxide = smoothstep(0.43, 0.8, age * (0.82 + drift + 0.38 * pit + 0.26 * fine));
            let polish = 0.98 + 0.24 * brush - 0.27 * age * pit;
            return Grain {
                height: 0.52 + 0.045 * brush + oxide * (0.11 + 0.16 * fine) - 0.4 * age * pit,
                tint: [0.46, 0.135, 0.034].map(|c| polish * (1. - oxide) + c * oxide),
                roughness: 0.26 + 0.21 * brush + 0.55 * oxide,
                metal: 1. - oxide,
            };
        }
        SurfacePattern::Cloth => {
            let a = 32. * u + 0.06 * drift;
            let b = 32. * v + 0.07 * noise(77, u, v, 4, 5);
            let warp = wave(a * 0.5);
            let weft = wave(b * 0.5);
            let over = warp * weft;
            let thread = (warp.abs() + 0.36 * over).max(weft.abs() - 0.36 * over);
            let fuzz = (0.08 + age * 0.18) * fine;
            let light = 0.48 + 0.45 * thread + fuzz;
            return matte(
                0.08 + 0.59 * thread + fuzz,
                [light + 0.1 * over, light, light - 0.1 * over],
                0.86 + fuzz,
            );
        }
        SurfacePattern::Needles => {
            let humus = noise(87, x, y, 23, 23) + 0.6 * noise(88, x, y, 61, 61);
            let deep = smoothstep(-0.55, 0.35, drift + 0.5 * noise(89, u, v, 9, 9));
            let mut height = 0.16 + 0.12 * humus + 0.06 * fine;
            let value = 0.34 + 0.2 * humus + 0.24 * fine;
            let mut tint = [value * 0.92, value, value];
            let mut roughness = 0.95;
            let mut lay = |(back, id): (f32, u64), over: f32, color: [f32; 3], rough: f32| {
                if back > 0. {
                    let own = 0.62 + 0.76 * unit24_of64(mix64(id ^ 6));
                    // Its edges sink into the shade between it and the next.
                    let lit = own * (0.62 + 0.38 * back.sqrt());
                    tint = color.map(|c| c * lit);
                    height = over + 0.12 * back;
                    roughness = rough;
                }
            };
            // Older ones under, broken and dark; the last years' over them.
            for (key, over, tone) in [(90, 0.3, 0.62), (91, 0.45, 0.95), (92, 0.58, 1.3)] {
                let each = strewn(seed ^ key, (u, v), 36, 5, 1.05, 0.03);
                let draw = |k: u64| unit24_of64(mix64(each.1 ^ k));
                if draw(7) > 0.35 + 0.65 * deep {
                    continue;
                }
                let green = f32::from(draw(8) > 0.93 && key == 92) * (1. - age);
                let red = 0.3 * draw(9);
                let tone = tone * (1. - 0.3 * age);
                let color = [
                    tone * (1.05 + red - 0.55 * green),
                    tone * (1. + 0.25 * green),
                    tone * (0.95 - red - 0.3 * green),
                ];
                lay(each, over, color, 0.72);
            }
            let flake = worley2_periodic(seed ^ 93, x * 31., y * 31., 31, 31);
            // Bark flakes, no two as large.
            let large = 1. - (1. - (flake.cell >> 16) as f32 / 65535.) / 0.07;
            let edge = 0.14 + 0.22 * large + 0.12 * fine;
            if large > 0. && flake.f1 < edge {
                let back = 1. - (flake.f1 / edge).powi(4);
                let flake = (back.max(0.01), u64::from(flake.cell));
                lay(flake, 0.62, [0.92, 0.8, 0.74], 0.85);
            }
            let twig = strewn(seed ^ 94, (u, v), 7, 2, 1.05, 0.013);
            lay(twig, 0.74, [0.95, 0.98, 1.05], 0.88);
            return matte(height, tint, roughness);
        }
        SurfacePattern::Snow => {
            let ridge = noise(78, x, y, 4, 23) + 0.55 * noise(79, x, y, 7, 55);
            let ice = smoothstep(0.21, 0.61, fine + 0.35 * ridge);
            let h = 0.53 + 0.43 * ridge + 0.19 * drift + 0.11 * fine - age * 0.18 * ice;
            let value = 0.85 + 0.17 * h + 0.1 * fine;
            return matte(
                h,
                [value - 0.06 * ice, value, value + 0.04],
                0.78 - ice * (0.23 + 0.41 * age),
            );
        }
        _ => {}
    }
    if pattern == SurfacePattern::Blade {
        let across = u + 0.012 * noise(4, u, v, 3, 2);
        let rib = 1. - smoothstep(0., 0.065, (across - 0.5).abs());
        let fibre = noise(5, across, v, 21, 3) + 0.45 * noise(6, across, v, 55, 7);
        let wax = 0.86 + 0.35 * fibre + 0.27 * rib + 0.13 * drift;
        return Grain {
            metal: 0.,
            height: 0.38 + 0.4 * rib + 0.19 * fibre + 0.025 * fine,
            tint: [
                wax + 0.13 * rib + 0.38 * age,
                wax,
                wax - 0.11 * rib - 0.32 * age,
            ],
            roughness: 0.55 - 0.12 * fibre + 0.09 * fine + 0.2 * age,
        };
    }
    let clod = scaled(7, x, y, 15);
    let chips = scaled(8, x, y, 47);
    let mut grains = k.cells(GRANITE, GRANITE);
    if pattern == SurfacePattern::Sandstone {
        // Its sand, not its beds: no finer than a texel shows.
        grains = grains.map(|n| n.min(k.most.max(GRANITE)));
    }
    let [nx, ny] = grains;
    let grit = worley2_periodic(seed ^ 9, x * nx as f32, y * ny as f32, nx, ny);
    let mineral = (grit.cell >> 16) as f32 / 65535.;
    let fleck = (1. - smoothstep(0.09, 0.38, grit.f1)) * smoothstep(0.62, 0.94, mineral);
    let rock = pattern == SurfacePattern::Stone;
    let cells = if rock { 7 } else { 23 };
    let [nx, ny] = if pattern == SurfacePattern::Granite {
        k.cells(cells, cells)
    } else {
        [cells; 2]
    };
    let warp = 0.008 * chips + 0.002 * fine;
    let patch = worley2_periodic(
        seed ^ 10,
        (x + warp / k.x) * nx as f32,
        (y - warp / k.y) * ny as f32,
        nx,
        ny,
    );
    let seam = 1. - smoothstep(0., if rock { 0.045 } else { 0.21 }, patch.edge());
    let joint = 1. - smoothstep(0., 0.06, patch.edge());
    match pattern {
        SurfacePattern::Alluvium => {
            // Rounded grains expose a finer deposit in the gaps, rather than
            // sharing the straight boundaries of a fractured stone slab.
            let radius = 0.21 + 0.42 * (patch.cell & 255) as f32 / 255.;
            let dome =
                (1. - smoothstep(0.05, radius, patch.f1)) * smoothstep(0., 0.26, patch.edge());
            let face = smoothstep(0., 0.26, dome);
            let sand = smoothstep(0., 0.32, grit.edge());
            let pigment = (patch.cell >> 16) as f32 / 65535.;
            let bed = (0.34 + mineral * 0.84 + sand * 0.39) * (1. - face);
            let grain = face * (0.24 + 1.6 * pigment + 0.27 * dome);
            let warmth = (patch.cell >> 8 & 255) as f32 / 255. - 0.5;
            let value = bed + grain + 0.18 * fine + 0.23 * clod;
            return matte(
                0.13 + 0.19 * sand * (1. - face) + 0.21 * face + 0.49 * dome + 0.06 * fine,
                [
                    value + warmth * grain * 0.37,
                    value,
                    value - warmth * grain * 0.43,
                ],
                0.87 - face * (0.12 + 0.22 * age) + 0.12 * fine,
            );
        }
        SurfacePattern::Moss => {
            let tuft = 1. - smoothstep(0.04, 0.78, patch.f1);
            let shoot = 1. - smoothstep(0., 0.51, grit.f1);
            let tip = shoot * (0.4 + mineral);
            // A mat has a floor of shoots: an alpha test of 0.15 leaves no hole in it.
            let height = (0.24 + 0.35 * tuft + 0.23 * tip + 0.19 * chips + 0.17 * fine).max(0.2);
            let dry = age * smoothstep(0.52, 0.74, height) * smoothstep(0.12, 0.65, tip);
            let green = 0.51 + 0.51 * tuft + 0.72 * tip + 0.42 * fine + 0.28 * chips;
            return matte(
                height,
                [
                    green * (1. + dry * 0.77),
                    green * (1. - dry * 0.19),
                    green * (0.92 - 0.39 * dry),
                ],
                0.9 - 0.11 * tip + 0.08 * fine,
            );
        }
        SurfacePattern::Sandstone => {
            let bed = v + 0.062 / k.y * drift + 0.007 / k.y * clod;
            // Beds are thick and thin, show in lenses that end, and lie in
            // paler and rustier runs.
            let count = k.cells(SANDSTONE, SANDSTONE)[1];
            let run = |key, long, of: u32| noise(key, u, bed, long, (count / of).max(1));
            let bed = bed + 1.1 / count as f32 * run(80, 1, 4);
            let beds = |n| wave(k.cells(n, n)[1] as f32 * bed);
            let layer = beds(SANDSTONE) + 0.43 * beds(23) + 0.21 * beds(55);
            let layer = layer * smoothstep(-0.3, 0.5, run(81, 7, 2));
            let pale = run(82, 2, 5);
            let soft = smoothstep(0.48, 1.18, layer);
            let cut = soft * (0.1 + 0.21 * age) + joint * age * 0.17;
            let sand = 0.16 * fine + 0.3 * (mineral - 0.5);
            let value = 0.99 + 0.1 * layer + sand + 0.04 * pale - cut;
            let height = 0.63 + 0.13 * clod + 0.12 * fine - cut;
            let (height, value) = if k.leaves > 0. {
                // Leaves thick and thin, each standing out by its own much for
                // a stretch and broken back beyond it, dark where two part.
                let on = count as f32 * (bed + 0.35 / count as f32 * run(83, 2, 1));
                let leaf = |i: f32| {
                    let row = (i.rem_euclid(count as f32) + 0.5) / count as f32;
                    noise(84, u + 0.004 * clod, row, 5, count) + 0.5 * noise(85, u, row, 17, count)
                };
                let (i, up) = (on.floor(), on - on.floor());
                let (own, over) = (leaf(i), leaf(i + 1.));
                let stand = own + (over - own) * smoothstep(0.86, 1., up);
                let stand = smoothstep(-0.45, 0.45, stand);
                let parting = 1. - smoothstep(0., 0.16, up.min(1. - up));
                let open = parting * smoothstep(-0.25, 0.3, run(86, 6, 1));
                let split = 0.12 + 0.72 * stand + 0.05 * clod + 0.07 * fine - 0.2 * open;
                let shade = value + 0.2 * (stand - 0.5) - 0.42 * open;
                (
                    height + (split - height) * k.leaves,
                    value + (shade - value) * k.leaves,
                )
            } else {
                (height, value)
            };
            return matte(
                height,
                [
                    value - 0.015 * pale,
                    value - 0.09 * soft,
                    value - 0.16 * soft + 0.03 * pale,
                ],
                0.75 + 0.18 * fine + 0.1 * soft,
            );
        }
        SurfacePattern::Granite => {
            let quartz = smoothstep(0.62, 0.84, mineral);
            let mica = 1. - smoothstep(0.08, 0.23, mineral);
            let value = 0.89 + 0.51 * quartz - 0.71 * mica + 0.34 * chips + 0.29 * fine;
            return matte(
                0.55 + 0.06 * quartz + 0.12 * fine - (0.06 + age * 0.23) * seam,
                // Feldspar is warm here and cool there; mica stays black.
                [1. + 0.13 * clod, 1., 1. - 0.16 * clod].map(|t| t * value),
                // Broken, not polished: its crystals face every way.
                0.78 + 0.06 * age - 0.2 * mica - 0.1 * quartz + 0.12 * fine,
            );
        }
        SurfacePattern::Marble => {
            let fold = x + y + 0.21 * drift + 0.04 * clod + 0.008 * chips;
            let vein = 1. - smoothstep(0.003, 0.085, centre(3. * fold));
            let line = (vein + 0.42 * joint * smoothstep(-0.07, 0.35, clod)).min(1.);
            let value = 0.95 + 0.16 * drift + 0.08 * fine - 0.71 * line;
            return matte(
                0.56 + 0.018 * fine - line * (0.02 + 0.23 * age),
                [value, value, value + 0.08 * line],
                0.18 + 0.18 * line + 0.17 * age,
            );
        }
        SurfacePattern::Leather => {
            let pore = 1. - smoothstep(0., 0.18, grit.f1);
            let crease = seam * (0.55 + 0.39 * age);
            let value = 1. + 0.24 * fine - 0.4 * crease - 0.19 * pore;
            return matte(
                0.73 - 0.45 * crease - 0.19 * pore + 0.09 * fine,
                [value; 3],
                0.43 + 0.32 * crease + 0.14 * fine,
            );
        }
        SurfacePattern::Ice => {
            let air = fleck + joint * (0.45 + 0.44 * age);
            let value = 0.69 + 0.23 * drift + 0.57 * air;
            return matte(
                0.51 + 0.065 * clod - 0.16 * joint * age,
                [value, value + 0.11, value + 0.16],
                0.095 + 0.32 * air,
            );
        }
        SurfacePattern::Concrete | SurfacePattern::Asphalt => {
            let asphalt = pattern == SurfacePattern::Asphalt;
            let aggregate =
                smoothstep(0.34, 0.76, mineral) * (1. - smoothstep(0.02, 0.15, grit.edge()));
            let pore = smoothstep(0.6, 0.86, grit.f1 + 0.19 * chips);
            let chip = aggregate * (if asphalt { 0.85 } else { 0.26 } + age * 0.44);
            let cut = 0.36 * pore + age * joint * 0.25;
            let value = 0.83 + 0.28 * drift + 0.24 * chips + 0.27 * fine + chip - cut;
            return matte(
                0.48 + 0.18 * chip + 0.12 * fine - cut,
                [value; 3],
                0.87 - 0.23 * chip + 0.11 * fine,
            );
        }
        _ => {}
    }
    if rock {
        let vein = seam * smoothstep(-0.1, 0.35, drift + 0.3 * chips);
        let fracture = seam - vein;
        let shade = 0.82
            + 0.44 * drift
            + 0.32 * clod
            + 0.35 * chips
            + 0.49 * fine
            + 0.65 * fleck
            + 0.55 * vein
            - 0.5 * fracture;
        Grain {
            metal: 0.,
            height: 0.52 + 0.26 * clod + 0.14 * chips + 0.09 * fine + 0.075 * fleck
                - (0.18 + 0.24 * age) * fracture,
            tint: [
                shade,
                shade + 0.08 * vein,
                shade + 0.14 * vein - 0.17 * drift,
            ],
            roughness: 0.76 + 0.13 * fine + 0.12 * fracture - 0.24 * fleck - 0.16 * vein,
        }
    } else {
        let pore = smoothstep(0.54, 0.91, grit.f1 + 0.22 * chips);
        let h = 0.52 + 0.26 * drift + 0.3 * clod + 0.18 * chips + 0.11 * fine + 0.18 * fleck
            - 0.19 * pore
            - (0.13 + 0.21 * age) * seam;
        let shade = 0.9 + 1.26 * (h - 0.5) + 0.44 * fine + 0.54 * fleck;
        Grain {
            metal: 0.,
            height: h,
            tint: [
                shade + 0.18 * clod,
                shade,
                shade + 0.28 * fleck - 0.22 * clod,
            ],
            roughness: 0.9 + 0.1 * chips - 0.22 * fleck,
        }
    }
}

fn byte(x: f32) -> u8 {
    (x * 255.).round() as u8
}

/// How fine `d.grain` makes the pattern, and the samples along a texel's side
/// that average what is finer than two texels.
fn fineness(d: &SurfaceDesc) -> Result<(Fineness, usize), String> {
    let most = d.side / 2;
    let mut grain = d.grain;
    if grain == 0. && d.pattern == SurfacePattern::Granite && d.cut.is_none() {
        grain = CRYSTAL.min(d.size.min_element());
    }
    if grain == 0. {
        let leaves = d.lamination;
        return Ok((
            Fineness {
                x: 1.,
                y: 1.,
                most,
                leaves,
            },
            1,
        ));
    }
    // Cells along a repeat, and the finest part of one to resolve.
    let (cells, part) = match d.pattern {
        SurfacePattern::Granite => (GRANITE, 1.),
        SurfacePattern::Sandstone => (SANDSTONE, SANDSTONE as f32 / 55.),
        _ => {
            return Err(
                "grain sizes granite's crystals and sandstone's beds, no other pattern".into(),
            );
        }
    };
    if d.cut.is_some() || !grain.is_finite() || grain < 0. || grain > d.size.min_element() {
        return Err("grain is metres, 0 to the shorter side of size, and not for a cut".into());
    }
    let texel = d.size / d.side as f32;
    // Below half a texel only the mean is left to see.
    let grain = grain.max(0.5 * texel.max_element());
    let k = d.size / (cells as f32 * grain);
    let taps = (2. * texel.max_element() / (grain * part))
        .ceil()
        .clamp(1., 4.) as usize;
    Ok((
        Fineness {
            x: k.x,
            y: k.y,
            most,
            leaves: d.lamination,
        },
        taps,
    ))
}

pub fn og_procgen_surface(desc: Option<&[u8]>) -> Result<SurfaceMaps, String> {
    surface(&wire::decode(desc, "desc")?)
}

/// The maps of `og.procgen.surface`, which the cook makes for `file.surface` too.
pub fn surface(d: &SurfaceDesc) -> Result<SurfaceMaps, String> {
    let base = [d.color.r, d.color.g, d.color.b];
    if !(32..=2048).contains(&d.side)
        || ![d.size.x, d.size.y]
            .iter()
            .all(|s| s.is_finite() && *s > 0.)
        || !d.relief.is_finite()
        || d.relief < 0.
        || !matches!(d.bands, 0 | 2..=32)
        || !base
            .into_iter()
            .chain([d.moisture, d.weathering, d.lamination])
            .all(|x| (0. ..=1.).contains(&x))
    {
        return Err("surface needs side 32..2048, positive size, nonnegative relief, bands 0 or 2..32 and colour, weathering, moisture and lamination in 0..1".into());
    }
    if d.lamination > 0. && (d.pattern != SurfacePattern::Sandstone || d.cut.is_some()) {
        return Err("lamination splits sandstone, no other pattern and no cut".into());
    }
    let (fineness, taps) = fineness(d)?;
    let n = d.side as usize;
    let cut = d
        .cut
        .as_ref()
        .map(|c| solid::Section::new(c, d))
        .transpose()?;
    // Water soaks the whole surface, but a film stands only in the deepest of
    // its relief: from less than half wet on, and over most of a stone at 1.
    let level = 0.7 * d.moisture - 0.1;
    let mut height = vec![0.; (n + 2) * (n + 2)];
    let stride = n + 2;
    let mut albedo = Vec::with_capacity(n * n * 4);
    let mut normal = Vec::with_capacity(n * n * 4);
    let mut orm = Vec::with_capacity(n * n * 4);
    let uv = |i: usize, tap: usize| (i as f32 + (tap as f32 + 0.5) / taps as f32) / n as f32;
    let texel = |x: usize, y: usize| {
        let grain = if let Some(section) = &cut {
            solid::sample(d, section.point(x as f64, y as f64))
        } else {
            let mut mean = Grain::default();
            let share = 1. / (taps * taps) as f32;
            for tap in 0..taps * taps {
                let (u, v) = (uv(x, tap % taps), uv(y, tap / taps));
                let g = sample(d.pattern, d.seed, u, v, d.weathering, fineness);
                mean.height += share * g.height;
                mean.roughness += share * g.roughness;
                mean.metal += share * g.metal;
                for (sum, t) in mean.tint.iter_mut().zip(g.tint) {
                    *sum += share * t;
                }
            }
            mean
        };
        let h = grain.height.clamp(0., 1.);
        let wet = smoothstep(0., 1., d.moisture * (2. - h));
        let [r, g, b] =
            [0, 1, 2].map(|i| linear_to_srgb8(base[i] * grain.tint[i].max(0.) * (1. - 0.52 * wet)));
        // What stands out of the film is dark but hardly smoother: its
        // pores are full, its grain is bare. The gloss lies in patches.
        let damp = grain.roughness * (1. - 0.1 * wet);
        let sheen = damp + (damp.min(0.3) - damp) * smoothstep(-0.06, 0.06, level - h);
        (
            h,
            [r, g, b, byte(h)],
            [255, byte(sheen), byte(grain.metal), 255],
        )
    };
    let rows: Vec<usize> = (0..n).collect();
    let rows = og_lanes::map(og_lanes::Site::Worldgen, &rows, 8, |&y| {
        (0..n).map(|x| texel(x, y)).collect::<Vec<_>>()
    });
    for (y, row) in rows.into_iter().enumerate() {
        for (x, (h, color, gloss)) in row.into_iter().enumerate() {
            height[(y + 1) * stride + x + 1] = h;
            albedo.extend(color);
            orm.extend(gloss);
        }
    }
    if d.bands > 0 {
        // Each brightness band uses the mean of actual pigments. Independent RGB
        // thresholds turned warm rust pure red and gave marble blue outlines.
        let luma = |p: &[u8; 4]| {
            (54 * usize::from(p[0]) + 183 * usize::from(p[1]) + 19 * usize::from(p[2])) >> 8
        };
        let pixels = albedo.as_chunks_mut::<4>().0;
        let (lo, hi) = pixels
            .iter()
            .map(luma)
            .fold((255, 0), |(lo, hi), y| (lo.min(y), hi.max(y)));
        let band = |p: &[u8; 4]| (luma(p) - lo) * d.bands as usize / (hi - lo + 1);
        let mut palette = [[0f64; 4]; 32];
        for p in pixels.iter() {
            let sum = &mut palette[band(p)];
            for i in 0..3 {
                sum[i] += f64::from(srgb8_to_linear(p[i]));
            }
            sum[3] += 1.;
        }
        let colors =
            palette.map(|[r, g, b, n]| [r, g, b].map(|v| linear_to_srgb8((v / n.max(1.)) as f32)));
        for p in pixels {
            let color = colors[band(p)];
            p[..3].copy_from_slice(&color);
        }
    }
    for j in 1..=n {
        for (x, y, source) in [
            (0, j, j * stride + n),
            (n + 1, j, j * stride + 1),
            (j, 0, n * stride + j),
            (j, n + 1, stride + j),
        ] {
            height[y * stride + x] = if let Some(section) = &cut {
                solid::sample(d, section.point(x as f64 - 1., y as f64 - 1.))
                    .height
                    .clamp(0., 1.)
            } else {
                height[source]
            };
        }
    }
    // f64 keeps even extreme finite metre/texel ratios normalizable.
    let intervals = n - usize::from(cut.is_some());
    let slope = |extent: f32| f64::from(d.relief) * intervals as f64 / (2. * f64::from(extent));
    let (sx, sy) = (slope(d.size.x), slope(d.size.y));
    for i in 0..n * n {
        let (x, y) = (i % n, i / n);
        let p = (y + 1) * stride + x + 1;
        let l = height[p - 1];
        let r = height[p + 1];
        let t = height[p - stride];
        let b = height[p + stride];
        let dx = f64::from(l - r) * sx;
        let dy = f64::from(t - b) * sy;
        let length = (dx * dx + dy * dy + 1.).sqrt();
        normal.extend([dx, dy, 1.].map(|v| byte(0.5 + 0.5 * (v / length) as f32)));
        normal.push(255);
        let cavity = (f64::from(l + r - 2. * height[p]) * sx
            + f64::from(t + b - 2. * height[p]) * sy)
            .max(0.);
        orm[4 * i] = byte((1. / (1. + 0.65 * cavity)) as f32);
    }
    Ok(SurfaceMaps {
        side: d.side,
        albedo,
        normal,
        orm,
    })
}
