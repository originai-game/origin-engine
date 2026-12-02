//! The aurora's texture (the sky group's binding 6), written by the CPU:
//! its rows, [`MAP_WIDTH`] texels each, as `sky_aurora.wgsl` reads them
//! (its constants are these):
//! - [`HEAD_ROW`]: texel 0 the display's light on the clouds from above,
//!   1 from the side (per line, `light.rs`), 2 the samples across a sheet
//!   and the rays' seed;
//! - [`TABLE_ROW`]: the deposition table, a row per characteristic energy
//!   ([`table`]), then at [`CUMULATIVE_ROW`] its sums up each column
//!   ([`cumulative`]);
//! - [`STRIP_ROW`]: the Kelvin–Helmholtz strip's levels along, summed across
//!   ([`strip_atlas`]);
//! - [`POINTS_ROW`]: per curtain two rows, its control points and their
//!   strip coordinates (`curtains.rs`);
//! - [`BIN_ROW`]: per sector round the viewer its first entry (in two
//!   parts, half floats being exact to 2048) and count, and from
//!   [`ENTRY_ROW`] the entries, two a texel (`bins.rs`).
//!
//! The table and the strip are written when the texture is made (the
//! strip again for a new seed); the rest each frame the display or the
//! viewer moves, every other frame at the low budget.

use super::bins::{BINS, bins};
use super::light::cloud_light;
use super::strip::{STRIP_ATLAS_H, STRIP_ATLAS_W};
use super::*;

const MAP_WIDTH: u32 = 1024;
const HEAD_ROW: u32 = 0;
const TABLE_ROW: u32 = 1;
const CUMULATIVE_ROW: u32 = TABLE_ROW + TABLE_ROWS;
const STRIP_ROW: u32 = CUMULATIVE_ROW + TABLE_ROWS;
const POINTS_ROW: u32 = STRIP_ROW + STRIP_ATLAS_H as u32;
const BIN_ROW: u32 = POINTS_ROW + 2 * MAX_CURTAINS as u32;
const ENTRY_ROW: u32 = BIN_ROW + BINS as u32 / MAP_WIDTH;
const ENTRY_ROWS: u32 = 48;
const MAP_HEIGHT: u32 = ENTRY_ROW + ENTRY_ROWS;

/// The texture the sky pass reads, and what was last written to it: a 1×1
/// placeholder until a frame has an aurora.
pub(crate) struct AuroraMap {
    pub view: wgpu::TextureView,
    texture: wgpu::Texture,
    made: Option<Made>,
    /// The inputs of the curves last written, so paused and still frames
    /// write nothing.
    last_key: Option<MapKey>,
    /// Frames since the texture was made (the low budget's alternation).
    frames: u32,
}

struct Made {
    seed: u32,
    /// The strip's mean dye per snapshot ([`strip_mean`]).
    mean: [f32; 4],
    /// The table's columns ([`columns`]).
    columns: [[f32; 4]; 2 * TABLE_ROWS as usize],
}

#[derive(Clone, Copy, PartialEq)]
struct MapKey {
    aurora: Aurora,
    seconds: f64,
    viewer: Vec3,
    radius_km: f32,
    budget: AuroraBudget,
}

fn map_texture(device: &wgpu::Device, width: u32, height: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("aurora"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// Writes `texels` from (0, `y`), `width` a row (the last row padded).
fn write_rows(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    y: u32,
    width: u32,
    texels: &[[f32; 4]],
) {
    if texels.is_empty() {
        return;
    }
    let rows = (texels.len() as u32).div_ceil(width);
    let mut bytes: Vec<u8> = texels
        .iter()
        .flat_map(|t| t.map(crate::lightmap::f16_bits))
        .flat_map(u16::to_le_bytes)
        .collect();
    bytes.resize((rows * width * 8) as usize, 0);
    crate::traffic::write_texture(
        queue,
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d { x: 0, y, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        &bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 8),
            rows_per_image: Some(rows),
        },
        wgpu::Extent3d {
            width,
            height: rows,
            depth_or_array_layers: 1,
        },
    );
}

impl AuroraMap {
    pub(crate) fn placeholder(device: &wgpu::Device, queue: &wgpu::Queue) -> AuroraMap {
        let texture = map_texture(device, 1, 1);
        write_rows(queue, &texture, 0, 1, &[[0.0; 4]]);
        AuroraMap {
            view: texture.create_view(&Default::default()),
            texture,
            made: None,
            last_key: None,
            frames: 0,
        }
    }

    /// Whether the full texture exists (the sky group must be made again
    /// the frame it does).
    pub(crate) fn made(&self) -> bool {
        self.made.is_some()
    }

    /// Makes the texture and its table (once), and the strip again when the
    /// seed changed.
    fn ensure(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, seed: u32) {
        if self.made.as_ref().is_some_and(|m| m.seed == seed) {
            return;
        }
        let columns = match &self.made {
            Some(made) => made.columns,
            None => {
                self.texture = map_texture(device, MAP_WIDTH, MAP_HEIGHT);
                self.view = self.texture.create_view(&Default::default());
                let table = table(MAP_WIDTH as usize);
                write_rows(queue, &self.texture, TABLE_ROW, MAP_WIDTH, &table);
                write_rows(
                    queue,
                    &self.texture,
                    CUMULATIVE_ROW,
                    MAP_WIDTH,
                    &cumulative(&table, MAP_WIDTH as usize),
                );
                columns(&table, MAP_WIDTH as usize)
            }
        };
        let strip = kh_strip(seed);
        write_rows(
            queue,
            &self.texture,
            STRIP_ROW,
            STRIP_ATLAS_W as u32,
            &strip_atlas(&strip),
        );
        self.made = Some(Made {
            seed,
            mean: strip_mean(&strip),
            columns,
        });
        self.last_key = None;
    }

    /// Writes the curves of `aurora` (`scene`'s) at the frame's time about
    /// its camera, on the planet of its sky's air, at its sky budget
    /// ([`AuroraBudget`]).
    pub(crate) fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        aurora: &Aurora,
        scene: &crate::RenderScene,
    ) {
        self.ensure(device, queue, aurora.seed);
        let budget = AuroraBudget::of(scene.frame.quality.sky);
        let seconds = scene.frame.render_time_s();
        let viewer = scene.frame.camera.position + scene.frame.origin;
        // The planet the frame's aurora block stands on (AtmosphereGpu::new).
        let radius_km = scene
            .lighting
            .environment
            .sky
            .sky
            .air
            .planet_radius
            .clamp(10.0, 1.0e5);
        let key = MapKey {
            aurora: *aurora,
            seconds,
            viewer,
            radius_km,
            budget,
        };
        if self.last_key == Some(key) {
            return;
        }
        self.frames = self.frames.wrapping_add(1);
        if budget.alternate && self.frames % 2 == 0 && self.last_key.is_some() {
            return;
        }
        self.last_key = Some(key);
        let made = self.made.as_ref().expect("made above");
        let curtains = aurora.curtains(
            seconds,
            Vec2::new(viewer.x, viewer.z) * 0.001,
            budget.points,
        );
        let light = cloud_light(
            aurora,
            &curtains,
            made.mean,
            &made.columns,
            radius_km,
            viewer.y.max(0.0) * 0.001,
        );
        let head = [
            light[0],
            light[1],
            [budget.samples as f32, (aurora.seed & 1023) as f32, 0.0, 0.0],
        ];
        write_rows(queue, &self.texture, HEAD_ROW, head.len() as u32, &head);
        for (c, curtain) in curtains.iter().enumerate() {
            let row = POINTS_ROW + 2 * c as u32;
            let width = curtain.points.len() as u32;
            write_rows(queue, &self.texture, row, width, &curtain.points);
            write_rows(queue, &self.texture, row + 1, width, &curtain.along);
        }
        let bins = bins(&curtains, (ENTRY_ROWS * MAP_WIDTH * 2) as usize);
        let heads: Vec<[f32; 4]> = bins
            .first
            .iter()
            .zip(&bins.count)
            .map(|(&first, &count)| {
                [
                    (first / MAP_WIDTH) as f32,
                    (first % MAP_WIDTH) as f32,
                    count.min(2047) as f32,
                    0.0,
                ]
            })
            .collect();
        write_rows(queue, &self.texture, BIN_ROW, MAP_WIDTH, &heads);
        let entries: Vec<[f32; 4]> = bins
            .entries
            .chunks(2)
            .map(|pair| {
                let second = pair.get(1).copied().unwrap_or([0, 0]);
                [
                    f32::from(pair[0][0]),
                    f32::from(pair[0][1]),
                    f32::from(second[0]),
                    f32::from(second[1]),
                ]
            })
            .collect();
        write_rows(queue, &self.texture, ENTRY_ROW, MAP_WIDTH, &entries);
    }
}
