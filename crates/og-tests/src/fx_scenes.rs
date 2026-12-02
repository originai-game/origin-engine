//! The effect scenes of the E1 round: particles (GPU and CPU paths), 2D
//! lighting with glow and 2D particles, trails and beams, decals, the grading
//! stack, ambient occlusion, depth of field, god rays, motion blur, the
//! stylised look and GPU skinning. Every texture is generated here, so the
//! scenes need no assets beyond the two glTF models.

use crate::scenes::{ground, texture};
use glam::{Mat4, Vec3};
use og_render::{
    Background, Bloom, Burst, Camera, ChromaticAberration, ColorCurve, ColorGrading, ColorLut,
    ColorSpace, Curve, DirectionalLight, EmitterHandle, EmitterShape, Environment, FilmGrain,
    JointPalette, LightDesc, Material, MeshData, Mips, ParticleAlign, ParticleBlend,
    ParticleCollision, ParticleEmitter, ParticleNoise, ParticleSystem, ProceduralSky, RenderScene,
    SheetMode, SimulationSpace, SkinData, SpriteSheet, TextureData, TextureHandle, Vertex,
    Vignette, shapes,
};

mod crowds;
mod models;
mod particles;
mod post;

pub use crowds::*;
pub use models::*;
pub use particles::*;
pub use post::*;

/// Advances every clock of the scene to `tick`: the scene's, each particle
/// system's and each trail's.
pub fn tick_all(scene: &mut RenderScene, tick: u64) {
    scene.frame.tick = tick;
    for p in &mut scene.effects.particles {
        p.tick = tick;
    }
    for t in &mut scene.effects.trails {
        t.tick = tick;
    }
}

pub(crate) fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed;
    h = (h ^ (h >> 13)).wrapping_mul(0x85eb_ca6b);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

/// Smooth 2D value noise in 0..1.
pub(crate) fn noise2(x: f32, y: f32, seed: u32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = hash2(ix, iy, seed);
    let b = hash2(ix + 1, iy, seed);
    let c = hash2(ix, iy + 1, seed);
    let d = hash2(ix + 1, iy + 1, seed);
    let top = a + (b - a) * ux;
    let bottom = c + (d - c) * ux;
    top + (bottom - top) * uy
}

/// Value noise on a lattice that wraps every `period` cells (tiles).
fn noise2_periodic(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let w = |i: i32| i.rem_euclid(period);
    let a = hash2(w(ix), w(iy), seed);
    let b = hash2(w(ix + 1), w(iy), seed);
    let c = hash2(w(ix), w(iy + 1), seed);
    let d = hash2(w(ix + 1), w(iy + 1), seed);
    let top = a + (b - a) * ux;
    let bottom = c + (d - c) * ux;
    top + (bottom - top) * uy
}

/// Four octaves of tiling noise over the unit square, `period` cells first.
pub(crate) fn tiling_fbm(u: f32, v: f32, period: i32, seed: u32) -> f32 {
    let mut value = 0.0;
    let mut amp = 0.5;
    let mut p = period;
    for o in 0..4 {
        value += noise2_periodic(u * p as f32, v * p as f32, p, seed + o) * amp;
        p *= 2;
        amp *= 0.5;
    }
    value
}

pub(crate) fn fbm(x: f32, y: f32, seed: u32) -> f32 {
    let mut v = 0.0;
    let mut amp = 0.5;
    let mut f = 1.0;
    for o in 0..4 {
        v += noise2(x * f, y * f, seed + o) * amp;
        f *= 2.0;
        amp *= 0.5;
    }
    v
}

/// A ground of packed dirt and patchy grass (tiling every 4 m), instead
/// of the harness's checker: the effect scenes should read as a game.
pub fn terrain(scene: &mut RenderScene, size: f32) {
    let tex = scene.add_texture(texture(512, ColorSpace::Srgb, |u, v| {
        let grass = smooth(0.45, 0.62, tiling_fbm(u, v, 4, 3));
        let detail = tiling_fbm(u, v, 24, 9);
        let pebbles = smooth(0.7, 0.76, tiling_fbm(u, v, 48, 13));
        let dirt = [96.0, 76.0, 56.0];
        let green = [62.0, 84.0, 40.0];
        let mut c = [0.0f32; 3];
        for i in 0..3 {
            c[i] = (dirt[i] + (green[i] - dirt[i]) * grass) * (0.7 + 0.6 * detail);
            c[i] = c[i] * (1.0 - pebbles * 0.35) + 130.0 * pebbles * 0.35;
        }
        [c[0] as u8, c[1] as u8, c[2] as u8, 255]
    }));
    let material = scene.add_material(Material {
        base_color_texture: Some(tex),
        roughness: 0.92,
        ..Default::default()
    });
    let mesh = scene.add_mesh(shapes::plane(size, size / 4.0));
    scene.add_instance(mesh, material, Mat4::IDENTITY);
}

/// A soft, billowing smoke puff (white, alpha-shaped).
pub fn smoke_texture(scene: &mut RenderScene) -> TextureHandle {
    scene.add_texture(texture(64, ColorSpace::Srgb, |u, v| {
        let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
        let n = fbm(u * 4.0, v * 4.0, 7);
        let a = (1.0 - smooth(0.35, 1.0, d + (n - 0.5) * 0.5)) * (0.55 + 0.45 * n);
        let shade = (200.0 + 55.0 * n) as u8;
        [shade, shade, shade, (a.clamp(0.0, 1.0) * 255.0) as u8]
    }))
}

/// A 4x4 sheet of flame frames: a teardrop whose flicker drifts per frame.
pub fn flame_sheet(scene: &mut RenderScene) -> TextureHandle {
    scene.add_texture(texture(256, ColorSpace::Srgb, |u, v| {
        let (fu, fv) = ((u * 4.0).fract(), (v * 4.0).fract());
        let frame = (u * 4.0) as u32 + 4 * (v * 4.0) as u32;
        let t = frame as f32 / 16.0;
        let x = (fu - 0.5) * 2.0;
        let y = 1.0 - fv;
        let width = (1.0 - y).powf(0.6) * 0.75 * (1.0 - y * 0.2);
        let wobble = (fbm(fu * 3.0, fv * 3.0 - t * 4.0, 11) - 0.5) * 0.5;
        let inside = 1.0 - smooth(width * 0.6, width + 0.05, (x + wobble * y).abs());
        let a = inside * smooth(0.0, 0.15, y) * (1.0 - smooth(0.75, 1.0, y));
        let heat = (1.0 - y) * inside;
        let r = 255.0;
        let g = 90.0 + 165.0 * heat.powf(1.5);
        let b = 30.0 + 200.0 * heat.powi(4);
        [r as u8, g as u8, b as u8, (a.clamp(0.0, 1.0) * 255.0) as u8]
    }))
}

/// A bright point with a soft halo.
pub fn spark_texture(scene: &mut RenderScene) -> TextureHandle {
    scene.add_texture(texture(32, ColorSpace::Srgb, |u, v| {
        let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
        let a = (1.0 - d).clamp(0.0, 1.0).powi(2) + (1.0 - smooth(0.0, 0.25, d)) * 0.5;
        [255, 255, 255, (a.min(1.0) * 255.0) as u8]
    }))
}

/// Energy stripes along u (beams scroll it).
pub fn beam_texture(scene: &mut RenderScene) -> TextureHandle {
    let mut t = texture(128, ColorSpace::Srgb, |u, v| {
        let core = 1.0 - smooth(0.05, 0.45, (v - 0.5).abs());
        let pulse = 0.55 + 0.45 * (u * std::f32::consts::TAU * 3.0).sin().abs();
        let n = fbm(u * 8.0, v * 2.0, 3);
        let a = core * (0.5 + 0.5 * pulse) * (0.7 + 0.3 * n);
        [255, 255, 255, (a.clamp(0.0, 1.0) * 255.0) as u8]
    });
    t.mips = Mips::Generate;
    scene.add_texture(t)
}

/// A 2x2 decal sheet: scorch mark, glowing rune circle, cracks, paint splat.
pub fn decal_sheet(scene: &mut RenderScene) -> TextureHandle {
    scene.add_texture(texture(512, ColorSpace::Srgb, |u, v| {
        let (qu, qv) = ((u * 2.0).fract(), (v * 2.0).fract());
        let q = (u >= 0.5) as u32 + 2 * (v >= 0.5) as u32;
        let (x, y) = (qu - 0.5, qv - 0.5);
        let d = (x * x + y * y).sqrt() * 2.0;
        let n = fbm(qu * 6.0, qv * 6.0, 21 + q);
        match q {
            // Scorch: dark, ragged edge.
            0 => {
                let a = 1.0 - smooth(0.45, 0.95, d + (n - 0.5) * 0.6);
                [18, 14, 12, (a * 235.0) as u8]
            }
            // Rune circle: rings and spokes.
            1 => {
                let ring = (1.0 - smooth(0.0, 0.04, (d - 0.8).abs()))
                    .max(1.0 - smooth(0.0, 0.03, (d - 0.55).abs()));
                let ang = y.atan2(x);
                let spokes = (1.0 - smooth(0.0, 0.08, (ang * 3.0).sin().abs()))
                    * smooth(0.55, 0.6, d)
                    * (1.0 - smooth(0.75, 0.8, d));
                let a = ring.max(spokes);
                [120, 220, 255, (a * 255.0) as u8]
            }
            // Cracks: thin dark lines from a noise field's ridges.
            2 => {
                let r = (fbm(qu * 3.0, qv * 3.0, 5) - 0.5).abs();
                let a = (1.0 - smooth(0.0, 0.035, r)) * (1.0 - smooth(0.6, 1.0, d));
                [25, 22, 20, (a * 240.0) as u8]
            }
            // Paint splat.
            _ => {
                let a = 1.0 - smooth(0.5, 0.65, d + (n - 0.5) * 0.7);
                [220, 40, 60, (a * 255.0) as u8]
            }
        }
    }))
}

/// The four quadrants of [`decal_sheet`].
pub const DECAL_SCORCH: [f32; 4] = [0.0, 0.0, 0.5, 0.5];
pub const DECAL_RUNE: [f32; 4] = [0.5, 0.0, 1.0, 0.5];
pub const DECAL_CRACK: [f32; 4] = [0.0, 0.5, 0.5, 1.0];
pub const DECAL_PAINT: [f32; 4] = [0.5, 0.5, 1.0, 1.0];
