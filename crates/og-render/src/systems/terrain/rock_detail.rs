//! The grain and pits every layer without maps shows on its rock near the
//! eye (terrain_macro.wgsl `rock_detail`): one map all of them read, made
//! here and stored nowhere. It holds nothing wider than a thirtieth of its
//! side, so no shape in it gives its repeat away, and its mean is level and
//! grey: from afar its mips leave the rock as it was.

use glam::{IVec2, Vec2, Vec3};

/// The map's side in texels: about a millimetre each at a layer's default
/// `tile` and `detail`.
const SIDE: usize = 512;

/// The steepest slope a texel holds (terrain_macro.wgsl `rock_detail`).
const STEEPEST: f32 = 1.5;

/// Three numbers in [0, 1) for each of `across`² cells over the map, which
/// meets itself at its edges.
struct Cells {
    across: i32,
    own: Vec<Vec3>,
}

impl Cells {
    fn new(across: i32, salt: u32) -> Cells {
        let mut h = salt.wrapping_mul(0x9e37_79b9) | 1;
        let mut next = || {
            // xorshift32 (Marsaglia, 2003).
            h ^= h << 13;
            h ^= h >> 17;
            h ^= h << 5;
            (h >> 8) as f32 / 16_777_216.0
        };
        let own = (0..across * across).map(|_| Vec3::new(next(), next(), next()));
        Cells {
            across,
            own: own.collect(),
        }
    }

    /// The cell `at` lies in, and how far into it. A map before the first is
    /// as far back as any reach (a cast rounds down only from 0 up).
    fn place(&self, at: Vec2) -> (IVec2, Vec2) {
        let q = (at + 1.0) * self.across as f32;
        let cell = q.as_ivec2();
        (cell - self.across, q - cell.as_vec2())
    }

    /// `cell`'s numbers, at most a map outside it.
    fn at(&self, cell: IVec2) -> Vec3 {
        let wrap = |c: i32| {
            let c = if c < 0 { c + self.across } else { c };
            if c >= self.across { c - self.across } else { c }
        };
        self.own[(wrap(cell.y) * self.across + wrap(cell.x)) as usize]
    }

    /// Gradient noise, about -1 to 1.
    fn noise(&self, at: Vec2) -> f32 {
        let (first, f) = self.place(at);
        let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
        let corner = |x: i32, y: i32| {
            let h = self.at(first + IVec2::new(x, y)).truncate();
            2.1 * (2.0 * h - 1.0).dot(f - Vec2::new(x as f32, y as f32))
        };
        let low = corner(0, 0) * (1.0 - u.x) + corner(1, 0) * u.x;
        let high = corner(0, 1) * (1.0 - u.x) + corner(1, 1) * u.x;
        low * (1.0 - u.y) + high * u.y
    }

    /// The crystal at `at`: its tone, 0 to 1, and how far its edge is (0 on
    /// it).
    fn crystal(&self, at: Vec2) -> (f32, f32) {
        let (first, f) = self.place(at);
        let (mut nearest, mut second, mut tone) = (f32::MAX, f32::MAX, 0.0);
        for k in 0..9 {
            let near = IVec2::new(k % 3 - 1, k / 3 - 1);
            let h = self.at(first + near);
            let away = (near.as_vec2() + h.truncate()).distance_squared(f);
            if away < nearest {
                (second, nearest, tone) = (nearest, away, h.z);
            } else {
                second = second.min(away);
            }
        }
        (tone, second.sqrt() - nearest.sqrt())
    }

    /// How deep the pits are at `at`, 0 to 1: a `share` of the cells have
    /// one, no two alike.
    fn pits(&self, at: Vec2, share: f32) -> f32 {
        let (first, f) = self.place(at);
        let mut deep: f32 = 0.0;
        for k in 0..9 {
            let near = IVec2::new(k % 3 - 1, k / 3 - 1);
            let h = self.at(first + near);
            if h.z >= share {
                continue;
            }
            let own = (h.z * 64.0).fract();
            let size = 0.16 + 0.34 * own * own;
            let off = near.as_vec2() + h.truncate() - f;
            if off.length_squared() > 1.6 * size * size {
                continue;
            }
            let turn = Vec2::from_angle(std::f32::consts::TAU * (h.z * 4096.0).fract());
            let out = (turn.rotate(off) * Vec2::new(1.0, 1.0 + 0.9 * h.x)).length() / size;
            let t = (1.25 - out).clamp(0.0, 1.0);
            deep = deep.max(t * t * (3.0 - 2.0 * t) * (0.4 + 0.6 * own));
        }
        deep
    }
}

/// Its texels: how much lighter the rock is than its mean, then its slope
/// along the map's two axes over [`STEEPEST`].
fn texels() -> Vec<Vec3> {
    let across = [40, 40, 30, 61, 190, 97, 32, 34, 71];
    let mut salt = 0;
    let [
        stray_x,
        stray_y,
        broad,
        mid,
        fine,
        crystals,
        weak,
        wide,
        small,
    ] = across.map(|n| {
        salt += 1;
        Cells::new(n, salt)
    });
    let mut texels = vec![Vec3::ZERO; SIDE * SIDE];
    let grain = |first: usize, texels: &mut [Vec3]| {
        for (i, texel) in (first..).zip(texels) {
            let at = (Vec2::new((i % SIDE) as f32, (i / SIDE) as f32) + 0.5) / SIDE as f32;
            // Pits and crystals stray a little from their round and straight
            // sides.
            let bent = at + 0.006 * Vec2::new(stray_x.noise(at), stray_y.noise(at));
            let (broad, mid, fine) = (broad.noise(at), mid.noise(bent), fine.noise(at));
            let (own, edge) = crystals.crystal(bent);
            let seam = 1.0 - (edge / 0.25).min(1.0);
            // Pits gather where the rock is weaker.
            let weak = 0.5 + 0.5 * weak.noise(at);
            let deep = (wide.pits(bent, 0.42 * weak)).max(0.7 * small.pits(bent, 0.6 * weak));
            let grain = 0.16 * broad + 0.14 * mid + 0.12 * fine + 0.45 * own;
            texel.x = grain - 0.1 * seam - 0.45 * deep;
            texel.z = 0.4 * broad + 0.3 * mid + 0.16 * fine + 0.12 * own - 0.1 * seam - 1.1 * deep;
        }
    };
    og_lanes::for_each_chunk_indexed(og_lanes::Site::Worldgen, &mut texels, 8 * SIDE, grain);
    let mean = texels.iter().map(|t| t.x).sum::<f32>() / texels.len() as f32;
    let height: Vec<f32> = texels.iter().map(|t| t.z).collect();
    let at = |x: usize, y: usize| height[(y % SIDE) * SIDE + x % SIDE];
    // A height of 1 is a 160th of the map's side.
    let k = 0.5 * SIDE as f32 / (160.0 * STEEPEST);
    for (i, texel) in texels.iter_mut().enumerate() {
        let (x, y) = (i % SIDE + SIDE, i / SIDE + SIDE);
        texel.x -= mean;
        texel.y = (at(x + 1, y) - at(x - 1, y)) * k;
        texel.z = (at(x, y + 1) - at(x, y - 1)) * k;
    }
    texels
}

/// The map as the GPU reads it, each level its box mean of the one above:
/// red how light, green and blue the slopes, all about a half.
pub(super) fn rock_detail(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    use wgpu::util::DeviceExt;
    let mut level = texels();
    let mut side = SIDE;
    let mut bytes = Vec::new();
    loop {
        for t in &level {
            let [r, g, b] = (*t * 0.5 + 0.5)
                .to_array()
                .map(|v| (v * 255.0).round() as u8);
            bytes.extend([r, g, b, 255]);
        }
        if side == 1 {
            break;
        }
        let texel = |i: usize| {
            let first = i / (side / 2) * 2 * side + i % (side / 2) * 2;
            (level[first] + level[first + 1] + level[first + side] + level[first + side + 1]) / 4.0
        };
        level = (0..side * side / 4).map(texel).collect();
        side /= 2;
    }
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("terrain rock detail"),
            size: wgpu::Extent3d {
                width: SIDE as u32,
                height: SIDE as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: SIDE.ilog2() + 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &bytes,
    );
    texture.create_view(&Default::default())
}
