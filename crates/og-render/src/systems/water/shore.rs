//! A sea's seabed as the renderer draws it: its texture (the form map the
//! surface and the clipmap's fill shoal the waves by, the foam field's
//! surf), and the shore its surf wets (`FrameUniform::caustics` rows 4-5
//! and `FrameUniform::shore_mask`, weather_surface.wgsl `shore_wetness`).

use super::body::{WaterBody, WaterForm, WaterShore};
use glam::{Vec2, Vec3};
use std::sync::Arc;

/// The seabed of `body`, a sea with one.
pub(super) fn sea_shore(body: &WaterBody) -> Option<&WaterShore> {
    match &body.form {
        WaterForm::Sea(s) => s.shore.as_ref(),
        _ => None,
    }
}

/// The seabed's texture: per sample its depth, distance and the distance's
/// gradient, rgba32float (read with textureLoad and filtered in
/// water_surface.wgsl `shore_at`, as `Shore::sample` filters them, so both
/// read the same).
pub(super) fn shore_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    field: &og_env::ocean::Shore,
) -> wgpu::TextureView {
    let size = wgpu::Extent3d {
        width: field.columns.max(1),
        height: field.rows.max(1),
        depth_or_array_layers: 1,
    };
    let t = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("water shore"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    if field.columns * field.rows > 0 {
        let texels: Vec<[f32; 4]> = field.texels.iter().map(|v| v.to_array()).collect();
        crate::traffic::write_texture(
            queue,
            t.as_image_copy(),
            bytemuck::cast_slice(&texels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(field.columns * 16),
                rows_per_image: None,
            },
            size,
        );
    }
    t.create_view(&Default::default())
}

/// How much a wet shore is darkened at full wetness (weather_surface.wgsl:
/// a porous surface's albedo times 1 - 0.7 of this; wet sand is about half
/// as bright as dry).
const SHORE_WET: f32 = 0.7;

/// Side resolution of the packed 4-bit coastal proximity mask in
/// `FrameUniform::shore_mask` (64 × 64 × 4 bits = 2048 bytes).
const SHORE_MASK_RES: usize = 64;

/// The shore the first sea with a seabed wets (W1, weather_surface.wgsl
/// `shore_wetness`): its rest level, the band its surf runs up (half the
/// sea's significant height times the trains' strength, the run-up of a
/// gentle beach: Stockdon et al. 2006's R2 ≈ 0.4–0.6 Hs), how wet; and the
/// seabed's xz rectangle in the frame. Zero without one.
pub(super) fn shore_wet(bodies: &[WaterBody]) -> [[f32; 4]; 2] {
    let Some((w, s)) = bodies.iter().find_map(|w| Some((w, sea_shore(w)?))) else {
        return [[0.0; 4]; 2];
    };
    let at = w.transform.transform_point3(Vec3::ZERO);
    // The trains' amplitude is a quarter of Hs times their strength.
    let band = (2.0 * s.trains.amplitude).max(0.15);
    let hi = s.origin
        + Vec2::new(
            (s.field.columns.max(1) - 1) as f32,
            (s.field.rows.max(1) - 1) as f32,
        ) * s.field.cell;
    [
        [at.y, band, SHORE_WET, 1.0],
        [s.origin.x, s.origin.y, hi.x, hi.y],
    ]
}

/// Ocean-connected coastal horizontal proximity mask for `weather_surface.wgsl`
/// `shore_wetness`: 64×64 4-bit values packed into `[[u32; 4]; 128]`.
///
/// Flood-fills wet (`depth > 0`) cells connected to the seabed grid's open
/// boundary so inland basins/valleys that happen to dip below sea level stay
/// dry instead of turning dark and glossy. Cached per `(Shore, band)`.
pub(crate) fn shore_wet_mask(bodies: &[WaterBody]) -> [[u32; 4]; 128] {
    use std::collections::VecDeque;
    use std::sync::{Mutex, OnceLock, Weak};

    type CacheEntry = (Weak<og_env::ocean::Shore>, u32, [[u32; 4]; 128]);
    static CACHE: OnceLock<Mutex<Vec<CacheEntry>>> = OnceLock::new();

    let Some(s) = bodies.iter().find_map(sea_shore) else {
        return [[0; 4]; 128];
    };
    let band = (2.0 * s.trains.amplitude).max(0.15);
    let band_bits = band.to_bits();
    let cache = CACHE.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut guard) = cache.lock() {
        guard.retain(|(w, _, _)| w.strong_count() > 0);
        if let Some((_, _, mask)) = guard.iter().find(|(w, b, _)| {
            *b == band_bits && w.upgrade().is_some_and(|arc| Arc::ptr_eq(&arc, &s.field))
        }) {
            return *mask;
        }
    }

    let cols = s.field.columns as usize;
    let rows = s.field.rows as usize;
    let mask = if cols < 2 || rows < 2 || s.field.texels.len() < cols * rows {
        [[u32::MAX; 4]; 128]
    } else {
        const N: usize = SHORE_MASK_RES;
        let mut wet = [false; N * N];
        for gz in 0..N {
            let r0 = (gz * rows) / N;
            let r1 = (((gz + 1) * rows) / N).max(r0 + 1).min(rows);
            for gx in 0..N {
                let c0 = (gx * cols) / N;
                let c1 = (((gx + 1) * cols) / N).max(c0 + 1).min(cols);
                let mut any_wet = false;
                'block: for r in r0..r1 {
                    let row_off = r * cols;
                    for c in c0..c1 {
                        if s.field.texels[row_off + c].x > 0.0 {
                            any_wet = true;
                            break 'block;
                        }
                    }
                }
                wet[gz * N + gx] = any_wet;
            }
        }
        // Flood-fill wet cells reachable from the seabed rectangle's outer edges.
        let mut ocean = [false; N * N];
        let mut q = VecDeque::with_capacity(N * 4);
        for g in 0..N {
            for &(x, z) in &[(g, 0), (g, N - 1), (0, g), (N - 1, g)] {
                let idx = z * N + x;
                if wet[idx] && !ocean[idx] {
                    ocean[idx] = true;
                    q.push_back((x, z));
                }
            }
        }
        if q.is_empty() {
            // Landlocked body with no edge contact: every wet cell is part of the body.
            ocean = wet;
        } else {
            while let Some((x, z)) = q.pop_front() {
                for (dx, dz) in [(-1isize, 0), (1, 0), (0, -1), (0, 1)] {
                    let nx = x as isize + dx;
                    let nz = z as isize + dz;
                    if nx >= 0 && nx < N as isize && nz >= 0 && nz < N as isize {
                        let idx = nz as usize * N + nx as usize;
                        if wet[idx] && !ocean[idx] {
                            ocean[idx] = true;
                            q.push_back((nx as usize, nz as usize));
                        }
                    }
                }
            }
        }
        // Distance transform (8-connected chamfer, metres) outward from ocean-connected cells.
        let step_x = ((cols - 1) as f32 * s.field.cell) / (N - 1) as f32;
        let step_z = ((rows - 1) as f32 * s.field.cell) / (N - 1) as f32;
        let step_d = (step_x * step_x + step_z * step_z).sqrt();
        let mut dist = [f32::INFINITY; N * N];
        for i in 0..N * N {
            if ocean[i] {
                dist[i] = 0.0;
            }
        }
        // Forward pass
        for z in 0..N {
            for x in 0..N {
                let mut d = dist[z * N + x];
                if x > 0 {
                    d = d.min(dist[z * N + (x - 1)] + step_x);
                }
                if z > 0 {
                    d = d.min(dist[(z - 1) * N + x] + step_z);
                    if x > 0 {
                        d = d.min(dist[(z - 1) * N + (x - 1)] + step_d);
                    }
                    if x + 1 < N {
                        d = d.min(dist[(z - 1) * N + (x + 1)] + step_d);
                    }
                }
                dist[z * N + x] = d;
            }
        }
        // Backward pass
        for z in (0..N).rev() {
            for x in (0..N).rev() {
                let mut d = dist[z * N + x];
                if x + 1 < N {
                    d = d.min(dist[z * N + (x + 1)] + step_x);
                }
                if z + 1 < N {
                    d = d.min(dist[(z + 1) * N + x] + step_z);
                    if x > 0 {
                        d = d.min(dist[(z + 1) * N + (x - 1)] + step_d);
                    }
                    if x + 1 < N {
                        d = d.min(dist[(z + 1) * N + (x + 1)] + step_d);
                    }
                }
                dist[z * N + x] = d;
            }
        }
        let reach = (band * 8.0).max(step_x.max(step_z) * 2.5).max(4.0);
        let mut packed = [[0u32; 4]; 128];
        for (k, &d) in dist.iter().enumerate() {
            let t = (1.0 - d / reach).clamp(0.0, 1.0);
            let smooth = t * t * (3.0 - 2.0 * t);
            let nibble = ((smooth * 15.0).round() as u32).min(15);
            packed[k >> 5][(k >> 3) & 3] |= nibble << ((k & 7) * 4);
        }
        packed
    };

    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= 4 {
            guard.remove(0);
        }
        guard.push((Arc::downgrade(&s.field), band_bits, mask));
    }
    mask
}
