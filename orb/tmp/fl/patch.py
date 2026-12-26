import re
p='crates/og-env/src/shore.rs';s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(a,s.count(a));s=s.replace(a,b)
r('''    pub slopes: Vec<f32>,
}
''','''    pub slopes: Vec<f32>,
    /// Per sample, as `texels`: how far the trains may sweep the water there
    /// (m) without its surface folding over itself ([`reaches`]).
    pub reaches: Vec<f32>,
}
''')
r('''    pub slope: f32,
    /// How much the field''','''    pub slope: f32,
    /// How far (m) the trains may sweep the water there at most.
    pub reach: f32,
    /// How much the field''')
r('''        let slopes = beach_slopes(depth, &distance, c, cell);
''','''        let slopes = beach_slopes(depth, &distance, c, cell);
        let reaches = reaches(&texels, c, cell);
''')
r('''            texels,
            slopes,
        })''','''            texels,
            slopes,
            reaches,
        })''')
r('''        let slope = |x: usize, z: usize| self.slopes[z * c + x];
        let lo = slope(x, z) + (slope(x + 1, z) - slope(x, z)) * t.x;
        let hi = slope(x, z + 1) + (slope(x + 1, z + 1) - slope(x, z + 1)) * t.x;
''','''        let between = |of: &[f32]| {
            let at = |x: usize, z: usize| of[z * c + x];
            let lo = at(x, z) + (at(x + 1, z) - at(x, z)) * t.x;
            let hi = at(x, z + 1) + (at(x + 1, z + 1) - at(x, z + 1)) * t.x;
            lo + (hi - lo) * t.y
        };
''')
r('''            slope: lo + (hi - lo) * t.y,
''','''            slope: between(&self.slopes),
            reach: between(&self.reaches),
''')
r('''/// The slope of the beach at each sample of a seabed: the mean''','''/// How much farther (m a metre) the trains may sweep the water from one place
/// to the next, and the farthest they may anywhere (m).
const REACH_GROWTH: f32 = 0.5;
pub const REACH_MOST: f32 = 16.0;

/// How far the trains may sweep the water at each sample of a seabed. Points
/// swept metres along the trains' travel cross over, and the surface folds,
/// where the ones beside them are swept another way or not as far: where the
/// travel turns, most of all where two shores' trains meet in a bay, and
/// towards a steep shore's waterline. So the reach is a share of the radius
/// the travel turns by, none at the waterline, and from any place to the next
/// it grows by that share of the way at most.
fn reaches(texels: &[Vec4], columns: usize, cell: f32) -> Vec<f32> {
    let travel: Vec<Vec2> = texels.iter().map(|v| v.zw().normalize_or_zero()).collect();
    let mut out: Vec<f32> = (texels.iter())
        .map(|v| (REACH_GROWTH * v.y).clamp(0.0, REACH_MOST))
        .collect();
    let rows = texels.len() / columns;
    for i in 0..texels.len() {
        let (x, z) = (i % columns, i / columns);
        for next in [(x + 1 < columns).then_some(i + 1), (z + 1 < rows).then_some(i + columns)] {
            let Some(next) = next else { continue };
            // (Over the water: the land's own creases turn nothing.)
            if texels[i].x > 0.0 && texels[next].x > 0.0 {
                let turned = travel[i].distance(travel[next]).max(1e-6);
                let reach = REACH_GROWTH * cell / turned;
                out[i] = out[i].min(reach);
                out[next] = out[next].min(reach);
            }
        }
    }
    // Two sweeps over the grid, each sample from the neighbours before it.
    let step = REACH_GROWTH * cell;
    let mut from = |i: usize, x: usize, back: bool| {
        let of = |by: usize| if back { i.checked_sub(by) } else { Some(i + by) };
        let (first, last) = (x == 0, x + 1 == columns);
        let (behind, ahead) = if back { (first, last) } else { (last, first) };
        let near = [
            (!behind, 1, step),
            (true, columns, step),
            (!behind, columns + 1, step * std::f32::consts::SQRT_2),
            (!ahead, columns - 1, step * std::f32::consts::SQRT_2),
        ];
        for (on, by, far) in near {
            if let Some(&v) = of(by).filter(|_| on).and_then(|j| out.get(j)) {
                out[i] = out[i].min(v + far);
            }
        }
    };
    for i in 0..texels.len() {
        from(i, i % columns, true);
    }
    for i in (0..texels.len()).rev() {
        from(i, i % columns, false);
    }
    out
}

/// The slope of the beach at each sample of a seabed: the mean''')
r('use og_core::glam::{Vec2, Vec4};','use og_core::glam::{Vec2, Vec4, Vec4Swizzles};')
open(p,'w').write(s)
p='crates/og-env/src/ocean.rs';s=open(p).read()
r('''                .min(q / k)
                .min(fastest);''','''                .min(q / k)
                .min(fastest)
                .min(sp.reach);''')
r('''    /// with the open sea's and never sweeping faster than one and a half
    /// times the shallow water's wave speed `√(g d)`.''','''    /// with the open sea's, never sweeping faster than one and a half
    /// times the shallow water's wave speed `√(g d)` and never past the
    /// shore's own reach ([`ShorePoint::reach`]).''')
open(p,'w').write(s)
p='crates/og-render/src/systems/water/shore.rs';s=open(p).read()
r('''gradient ([`pack_gradient`]) and the beach's slope, rgba32float (read with
/// textureLoad and''','''gradient ([`pack_gradient`]), the beach's slope and the trains' reach
/// ([`pack_beach`]), rgba32float (read with textureLoad and''')
r('''        let texels: Vec<[f32; 4]> = (field.texels.iter().zip(&field.slopes))
            .map(|(v, &slope)| [v.x, v.y, pack_gradient(v.zw()), slope])
            .collect();''','''        let texels: Vec<[f32; 4]> = (field.texels.iter())
            .zip(field.slopes.iter().zip(&field.reaches))
            .map(|(v, (&slope, &reach))| {
                [v.x, v.y, pack_gradient(v.zw()), pack_beach(slope, reach)]
            })
            .collect();''')
r('''use crate::frame::{RIVER_SHORES, SHORES};
''','''/// A beach's slope (0 to 1) and the trains' reach (m, to
/// [`og_env::shore::REACH_MOST`]), each to 1/4095 of its most, as one whole
/// number a float holds exactly (water_waves.wgsl `shore_beach`).
fn pack_beach(slope: f32, reach: f32) -> f32 {
    let of = |v: f32| (v.clamp(0.0, 1.0) * 4095.0).round();
    of(slope) + 4096.0 * of(reach / og_env::shore::REACH_MOST)
}

use crate::frame::{RIVER_SHORES, SHORES};
''')
open(p,'w').write(s)
p='crates/og-render-data/shaders/water_waves.wgsl';s=open(p).read()
r('''// its grid (0 at its edge, 1 from 8 texels in: the rest fades to the open sea); and the slope of the beach there.''','''// its grid (0 at its edge, 1 from 8 texels in: the rest fades to the open sea); the slope of the beach there and how
// far (m) the trains may sweep the water at most.''')
r('''  slope: f32,
};

const NO_SHORE: ShoreSample = ShoreSample(1e4, 1e4, vec2<f32>(0.0), false, 0.0, 0.0);''','''  slope: f32,
  reach: f32,
};

const NO_SHORE: ShoreSample = ShoreSample(1e4, 1e4, vec2<f32>(0.0), false, 0.0, 0.0, 0.0);''')
r('''// The seabed at sample `g` of a grid of `size`,''','''// The beach's slope and the trains' reach a seabed's texel holds as one number (water/shore.rs pack_beach).
fn shore_beach_of(w: f32) -> vec2<f32> {
  let y = floor(w / 4096.0);
  return vec2<f32>(w - 4096.0 * y, 16.0 * y) / 4095.0;
}

// The seabed at sample `g` of a grid of `size`,''')
r('''  let v = mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
''','''  let v = mix(mix(a.xy, b.xy, f.x), mix(c.xy, d.xy, f.x), f.y);
  let beach = mix(mix(shore_beach_of(a.w), shore_beach_of(b.w), f.x), mix(shore_beach_of(c.w), shore_beach_of(d.w), f.x), f.y);
''')
r('smoothstep(0.0, 8.0, edge), v.w);','smoothstep(0.0, 8.0, edge), beach.x, beach.y);')
r('''its speed within 1.5 √(g d).''','''its speed within 1.5 √(g d), and the whole within the
    // shore's reach.''')
r('''    let scale = min(min(own + (q / t.x - own) * standing, q / t.x), fastest) / max(own, 1e-6);''','''    let scale = min(min(min(own + (q / t.x - own) * standing, q / t.x), fastest), sp.reach) / max(own, 1e-6);''')
open(p,'w').write(s)
