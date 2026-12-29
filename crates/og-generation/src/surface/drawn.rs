//! What people make, as a painter puts it down: the colour of the thing in
//! broad flat tones, and a few long strokes that say what it is. No fibre,
//! no knot, no speckle.
use super::Grain;
use og_api::wire::{SurfaceDesc, SurfacePattern as P};
use og_core::hash::{lowbias32, pcg, unit24};
use og_core::math::{sin, smoothstep};
use og_core::noise::perlin2_periodic;

pub(super) fn covers(pattern: P) -> bool {
    matches!(
        pattern,
        P::Wood
            | P::Boards
            | P::Brick
            | P::Tiles
            | P::Plaster
            | P::Concrete
            | P::Metal
            | P::Cloth
            | P::Leather
    )
}

/// A number 0 to 1 of the cell `x`, `y`, another for each `key`.
fn own(seed: u32, key: u32, x: f32, y: f32) -> f32 {
    unit24(lowbias32(
        pcg(seed ^ key.wrapping_mul(0x9e37_79b9)) ^ pcg(x as u32 ^ pcg(y as u32)),
    ))
}

/// How dark the strokes over `u`, `v` are, 0 to 1: at most one in each of
/// `lanes` across, `share` of them drawn, along v for a third to most of the
/// repeat, `wide` of a lane at their thickest and running out to nothing.
fn strokes(seed: u32, key: u32, [u, v]: [f32; 2], lanes: u32, share: f32, wide: f32) -> f32 {
    let bend = 0.22 * perlin2_periodic(seed ^ key, u * 2., v * 2., 2, 2);
    let col = u * lanes as f32 + bend;
    let mut dark: f32 = 0.;
    for side in [-1., 0., 1.] {
        let lane = (col.floor() + side).rem_euclid(lanes as f32);
        let of = |k| own(seed, key + k, lane, 0.);
        if of(1) >= share {
            continue;
        }
        let across = col - (col.floor() + side + 0.5 + 0.5 * (of(2) - 0.5));
        let along = (v - of(3)).rem_euclid(1.) / (0.35 + 0.5 * of(4));
        if along >= 1. {
            continue;
        }
        let half =
            0.5 * wide * (0.6 + 0.8 * of(5)) * sin(std::f32::consts::PI * along).max(0.).sqrt();
        dark = dark.max(1. - smoothstep(0.55 * half, half.max(1e-4), across.abs()));
    }
    dark
}

/// Broad washes, -1 to 1, with soft edges: a few over a repeat.
fn wash(seed: u32, key: u32, [u, v]: [f32; 2], nx: u32, ny: u32) -> f32 {
    let n = perlin2_periodic(seed ^ key, u * nx as f32, v * ny as f32, nx, ny);
    smoothstep(0.08, 0.16, n) - smoothstep(0.08, 0.16, -n)
}

/// How near an edge at whole numbers `t` is: 1 on it, 0 past `wide`.
fn line(t: f32, wide: f32) -> f32 {
    1. - smoothstep(0.6 * wide, wide, (t - t.round()).abs())
}

/// Bricks laid `across` by `up` to the repeat: how dark the outline is at the
/// point, and the tone of the brick there (never 0 on one), for those `shown`
/// says are drawn by their middle and a number of their own.
fn bricks(
    seed: u32,
    at: [f32; 2],
    [across, up]: [f32; 2],
    shown: impl Fn([f32; 2], f32) -> bool,
) -> (f32, f32) {
    let row = at[1] * up;
    let course = row.floor().rem_euclid(up);
    let shift = 0.5 * course.rem_euclid(2.);
    let col = at[0] * across + shift;
    let brick = col.floor().rem_euclid(across);
    let middle = [(brick + 0.5 - shift) / across, (course + 0.5) / up];
    if !shown(middle, own(seed, 20, brick, course)) {
        return (0., 0.);
    }
    // An outline by a loose hand: thick here, thin there.
    let hand = 0.75 + 0.6 * perlin2_periodic(seed ^ 21, at[0] * 9., at[1] * 9., 9, 9);
    let edge = line(row, 0.12 * hand).max(line(col, 0.05 * hand));
    (edge, own(seed, 22, brick, course) - 0.5)
}

pub(super) fn sample(d: &SurfaceDesc, u: f32, v: f32) -> Grain {
    let (seed, at) = (d.seed, [u, v]);
    let flat = |height: f32, tint: [f32; 3], roughness: f32| Grain {
        height,
        tint,
        roughness,
        metal: 0.,
    };
    // A darker tone is a warmer one, as paint is mixed.
    let tone = |value: f32| {
        let warm = 0.35 * (1. - value);
        [value * (1. + 0.3 * warm), value, value * (1. - 0.4 * warm)]
    };
    match d.pattern {
        P::Wood => {
            let dark = strokes(seed, 30, at, 5, 0.75, 0.16);
            let light = strokes(seed, 40, at, 4, 0.4, 0.2);
            let value = 1. + 0.09 * wash(seed, 1, at, 2, 1) - 0.3 * dark + 0.1 * light;
            flat(0.6 - 0.35 * dark, tone(value), 0.8)
        }
        P::Boards => {
            const BOARDS: f32 = 6.;
            let col = BOARDS * u;
            let board = col.floor().rem_euclid(BOARDS);
            let along = v + own(seed, 50, board, 0.);
            let gap = line(col, 0.045).max(line(along, 0.006));
            let dark = strokes(seed, 60, at, 12, 0.3, 0.2);
            let value =
                1. + 0.3 * (own(seed, 51, board, along.floor().rem_euclid(2.)) - 0.5) - 0.2 * dark;
            flat(
                (0.8 - 0.15 * dark) * (1. - gap),
                tone(value * (1. - 0.6 * gap)),
                0.85,
            )
        }
        P::Tiles => {
            const TILES: f32 = 8.;
            let row = TILES * v;
            let course = row.floor().rem_euclid(TILES);
            let col = TILES * u + 0.5 * course.rem_euclid(2.);
            let tile = col.floor().rem_euclid(TILES);
            let of = |k| own(seed, k, tile, course);
            // Each hangs a little off its course, its foot rounded.
            let aside = 2. * (col - col.floor() - 0.5);
            let down = row - row.floor() + 0.12 * (of(70) - 0.5) + 0.1 * aside * aside;
            let foot = smoothstep(0.86, 0.94, down);
            let under = 1. - smoothstep(0.1, 0.2, down);
            let gap = line(col, 0.04) * f32::from(of(71) < 0.6);
            let shade = foot.max(0.7 * under).max(0.7 * gap);
            let value = 1. + 0.12 * ((3. * of(72)).floor() - 1.);
            flat(
                (0.35 + 0.6 * down) * (1. - shade),
                tone(value * (1. - 0.42 * shade)),
                0.9,
            )
        }
        P::Brick => {
            let (edge, own) = bricks(seed, at, [4., 8.], |_, n| n < 0.45);
            let value = 1. + 0.06 * wash(seed, 1, at, 2, 2) + 0.36 * own;
            flat(0.7 - 0.4 * edge, tone(value * (1. - 0.4 * edge)), 0.9)
        }
        P::Plaster => {
            let value = 1. + 0.035 * wash(seed, 1, at, 2, 2);
            // An old wall shows its brick here and there, a few together.
            let old = d.weathering > 0.25 && d.size.min_element() >= 1.5;
            let across = (d.size.x / 0.34).round().max(1.);
            let up = 2. * (d.size.y / 0.3).round().max(1.);
            let (edge, own) = bricks(seed, at, [across, up], |[x, y], n| {
                old && n < 0.8 && perlin2_periodic(seed ^ 80, x * 3., y * 3., 3, 3) > 0.26
            });
            let bare = f32::from(own != 0.);
            let value = value * (1. - 0.26 * edge) + 0.14 * own - 0.06 * bare;
            flat(0.7 - 0.3 * edge, tone(value), 0.95)
        }
        P::Concrete => {
            let value = 1. + 0.08 * wash(seed, 1, at, 3, 3);
            let chip = strokes(seed, 90, [v, u], 6, 0.35, 0.1);
            flat(0.7 - 0.3 * chip, tone(value - 0.18 * chip), 0.92)
        }
        P::Metal => Grain {
            metal: 1.,
            ..flat(0.6, [1. + 0.06 * wash(seed, 1, at, 2, 2); 3], 0.45)
        },
        _ => {
            let value = 0.95 + 0.05 * wash(seed, 1, at, 2, 2);
            flat(0.6, tone(value), 0.9)
        }
    }
}
