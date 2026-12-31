//! A field's chunks as the GPU holds them: the pool of their blades in
//! pages, their rank tables, the frame's list of the shown blades, and
//! the buffers the fill, the list's passes and the draws bind.

use super::*;
use std::collections::BTreeMap;

/// A chunk held in the pool.
#[derive(Clone, Copy, Debug)]
pub(super) struct Chunk {
    /// The level it was filled at ([`plan::level_of`]).
    pub(super) level: u32,
    /// Its pages: the first and how many.
    pub(super) first_page: u32,
    pub(super) pages: u32,
    /// Its rank table.
    pub(super) table: u32,
    /// The terrain's level-0 tiles under it as the GPU held them when it
    /// was filled; `None` once an edit of its terrain away from it kept it:
    /// it takes those the GPU holds when it is next drawn.
    pub(super) tiles: Option<u64>,
    /// The shade over it changed since it was filled.
    pub(super) shaded: bool,
    /// The last frame it was drawn.
    pub(super) seen: u64,
}

/// Where the pool, or the list of shown blades, lives: a storage buffer
/// the vertex stage reads, or a data texture.
pub(super) enum Pool {
    Buffer(wgpu::Buffer),
    Texture(crate::gpu::data_texture::DataTexture),
}

impl Pool {
    fn binding(&self) -> wgpu::BindingResource<'_> {
        match self {
            Pool::Buffer(b) => b.as_entire_binding(),
            Pool::Texture(t) => wgpu::BindingResource::TextureView(&t.view),
        }
    }
}

/// A field's chunks and buffers.
pub(super) struct FieldCache {
    /// Includes the buffers held only by the fill and show bind groups.
    buffer_bytes: u64,
    /// What its chunks were filled from ([`fill_key`]), and its terrain
    /// data's revision then.
    pub(super) key: u64,
    pub(super) revision: u64,
    /// The trees' shade its job holds.
    pub(super) shade: crate::systems::cover::edits::Uploaded,
    pub(super) chunks: BTreeMap<[u32; 2], Chunk>,
    /// Which pages hold a chunk's blades.
    pub(super) used: Vec<bool>,
    pub(super) free_tables: Vec<u32>,
    /// The share of the table's blades the plan keeps (a power of two):
    /// below 1 when the pool cannot hold the view at full density.
    pub(super) density: f32,
    pub(super) frame: u64,
    pub(super) fill_uniform: wgpu::Buffer,
    /// The placement kernel's job (og-cover): the field's rule on its terrain.
    pub(super) job: wgpu::Buffer,
    pub(super) draw_uniform: wgpu::Buffer,
    pub(super) show_uniform: wgpu::Buffer,
    pub(super) work: wgpu::Buffer,
    /// Slices the scratch, the work and the slices' counts hold.
    pub(super) slice_cap: u32,
    pub(super) records: wgpu::Buffer,
    /// Per drawn chunk where each level's blades start in its part of the
    /// list, then the list's passes' words per slice
    /// (cover_blades_show.wgsl `starts`).
    pub(super) starts: wgpu::Buffer,
    /// The draws' arguments: four a drawn chunk, one a level.
    pub(super) args: wgpu::Buffer,
    pub(super) pool: Pool,
    /// The shown blades, sharing the fill scratch on the storage path.
    pub(super) list: Pool,
    pub(super) pose_capacity: u32,
    /// The light grid (cover_blades_light.wgsl), and its group by the
    /// irradiance field's buffer and moments it was made over.
    pub(super) light: wgpu::TextureView,
    /// What it was gathered with: [`GrassField::light_key`] and the
    /// irradiance field's revision.
    pub(super) light_key: std::cell::Cell<Option<(u64, u64)>>,
    pub(super) light_cache:
        crate::gpu::bind_cache::SingleBindCache<(wgpu::Buffer, wgpu::TextureView)>,
    pub(super) blade_tex: wgpu::TextureView,
    pub(super) fill_group: wgpu::BindGroup,
    pub(super) growth_group: wgpu::BindGroup,
    pub(super) show_group: wgpu::BindGroup,
    pub(super) draw_group: wgpu::BindGroup,
    pub(super) maps_cache:
        crate::gpu::bind_cache::SingleBindCache<(wgpu::TextureView, wgpu::TextureView)>,
}

impl FieldCache {
    /// Rebuilds the draw bind group when the blade texture view changes.
    pub(super) fn set_blade_texture(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        wind_field: &wgpu::TextureView,
        trample: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
        tex: &wgpu::TextureView,
    ) {
        if self.blade_tex == *tex {
            return;
        }
        self.blade_tex = tex.clone();
        self.draw_group = build_draw_group(
            device,
            layout,
            &self.draw_uniform,
            &self.pool,
            &self.records,
            wind_field,
            trample,
            &self.blade_tex,
            sampler,
            &self.list,
            &self.starts,
            &self.light,
        );
    }
    /// Pages the pool holds.
    pub(super) fn pages(&self) -> u32 {
        self.used.len() as u32
    }

    /// Forgets every chunk.
    pub(super) fn flush(&mut self) {
        self.chunks.clear();
        self.used.fill(false);
        self.free_tables = (0..MAX_CHUNKS).rev().collect();
    }

    /// Frees the chunks whose rectangle (`rect`, the terrain's space) meets
    /// one of `regions` an edit of the terrain changed
    /// ([`crate::systems::cover::edits`]); the others keep their blades.
    pub(super) fn edited(
        &mut self,
        regions: &[(Vec2, Vec2)],
        rect: impl Fn([u32; 2]) -> (Vec2, Vec2),
    ) {
        let stale: Vec<[u32; 2]> = self
            .chunks
            .keys()
            .filter(|at| {
                let (lo, hi) = rect(**at);
                crate::systems::cover::edits::touches(regions, lo, hi)
            })
            .copied()
            .collect();
        for at in stale {
            self.evict(at);
        }
        for c in self.chunks.values_mut() {
            c.tiles = None;
        }
    }

    /// Frees chunk `at`'s pages and table.
    pub(super) fn evict(&mut self, at: [u32; 2]) {
        if let Some(c) = self.chunks.remove(&at) {
            self.used[c.first_page as usize..(c.first_page + c.pages) as usize].fill(false);
            self.free_tables.push(c.table);
        }
    }

    /// The first run of `pages` free pages, taken.
    pub(super) fn take_pages(&mut self, pages: u32) -> Option<u32> {
        let n = pages as usize;
        let mut run = 0;
        for i in 0..self.used.len() {
            run = if self.used[i] { 0 } else { run + 1 };
            if run == n {
                let first = i + 1 - n;
                self.used[first..=i].fill(true);
                return Some(first as u32);
            }
        }
        None
    }
}

/// What a field's fill reads, hashed: a change refills every chunk.
pub(super) fn fill_key(parts: &[&[u8]]) -> u64 {
    let mut h = og_core::hash::GOLDEN64;
    for p in parts {
        for c in p.chunks(8) {
            let mut w = [0u8; 8];
            w[..c.len()].copy_from_slice(c);
            h = og_core::hash::mix64(h ^ u64::from_le_bytes(w));
        }
        h = og_core::hash::mix64(h ^ p.len() as u64);
    }
    h
}

#[allow(clippy::too_many_arguments)]
fn build_draw_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    draw_uniform: &wgpu::Buffer,
    pool: &Pool,
    records: &wgpu::Buffer,
    wind_field: &wgpu::TextureView,
    trample: &wgpu::TextureView,
    blade_tex: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    list: &Pool,
    starts: &wgpu::Buffer,
    light: &wgpu::TextureView,
) -> wgpu::BindGroup {
    const _: () = assert!(MAX_CHUNKS == 2048);
    let half = u64::from(MAX_CHUNKS / 2) * 16;
    let half_size = std::num::NonZeroU64::new(half);
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("grass"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: draw_uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: pool.binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: records,
                    offset: 0,
                    size: half_size,
                }),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(wind_field),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(trample),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(blade_tex),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: list.binding(),
            },
            // The drawn chunks' words of it (low half: chunks 0..1024).
            wgpu::BindGroupEntry {
                binding: 8,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: starts,
                    offset: 0,
                    size: half_size,
                }),
            },
            wgpu::BindGroupEntry {
                binding: 9,
                resource: wgpu::BindingResource::TextureView(light),
            },
            wgpu::BindGroupEntry {
                binding: 10,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: records,
                    offset: half,
                    size: half_size,
                }),
            },
            wgpu::BindGroupEntry {
                binding: 11,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: starts,
                    offset: half,
                    size: half_size,
                }),
            },
        ],
    })
}

impl GrassRenderer {
    /// Only resources owned here: the field's light grid, not its source
    /// irradiance field, and no borrowed maps, blade textures or wind.
    pub(crate) fn memory(&self) -> crate::GpuMemory {
        let mut bytes = crate::GpuMemory {
            buffers: self.tile.size() + self.indices.size(),
            textures: crate::view_bytes(&self.white),
            ..Default::default()
        };
        for field in &self.fields {
            bytes.buffers += field.buffer_bytes;
            bytes.textures += crate::view_bytes(&field.light);
            for pool in [&field.pool, &field.list] {
                if let Pool::Texture(t) = pool {
                    bytes.textures += crate::texture_bytes(&t.texture);
                }
            }
        }
        bytes
    }

    /// Field `slot`'s cache, made (again, empty) when it lacks one, its
    /// pool holds fewer than `pages` pages, its work fewer than `slices`
    /// slices, its job fewer than `job` bytes or its light grid fewer than
    /// `light` cells a side. Also keeps the draw bind group synced to
    /// `blade_tex`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn field_cache(
        &mut self,
        device: &wgpu::Device,
        slot: usize,
        pages: u32,
        slices: u32,
        job: u64,
        light: u32,
        blade_tex: &wgpu::TextureView,
    ) -> &mut FieldCache {
        let fits = self.fields.get(slot).is_some_and(|f| {
            f.pages() >= pages
                && f.slice_cap >= slices
                && f.job.size() >= job
                && f.light.texture().height() >= light
        });
        if !fits {
            let (old_pages, old_slices, old_light) = (self.fields.get(slot))
                .map_or((0, 0, 0), |f| {
                    (f.pages(), f.slice_cap, f.light.texture().height())
                });
            let (pages, slices) = field_cache_capacity(pages, old_pages, slices, old_slices);
            let f = self.make_cache(
                device,
                pages,
                slices,
                job.next_power_of_two(),
                light.max(old_light),
                blade_tex,
            );
            if slot < self.fields.len() {
                self.fields[slot] = f;
            } else {
                self.fields.push(f);
            }
        } else {
            self.fields[slot].set_blade_texture(
                device,
                &self.draw_layout,
                &self.wind_field,
                &self.trample,
                &self.map_sampler,
                blade_tex,
            );
        }
        &mut self.fields[slot]
    }

    fn make_cache(
        &self,
        device: &wgpu::Device,
        pages: u32,
        slice_cap: u32,
        job_bytes: u64,
        light_cells: u32,
        blade_tex: &wgpu::TextureView,
    ) -> FieldCache {
        // Count at creation, not per binding: scratch is also the list.
        let mut buffer_bytes = 0;
        let mut make = |label, size: u64, usage| {
            buffer_bytes += size;
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size,
                    usage,
                    mapped_at_creation: false,
                },
            )
        };
        let storage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        let uniform = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let fill_uniform = make("grass fill", std::mem::size_of::<FillGpu>() as u64, uniform);
        let draw_uniform = make("grass", std::mem::size_of::<DrawGpu>() as u64, uniform);
        // The job's header and the words it carries (og-cover `Job::bytes`).
        let job = make("grass job", job_bytes, storage);
        let show_uniform = make("grass show", ShowGpu::BYTES, storage);
        // Two words a job (a slice's at most) and one a slice.
        let work = make("grass work", u64::from(slice_cap) * 3 * 16, storage);
        let scratch = make(
            "grass scratch",
            u64::from(slice_cap) * u64::from(SLICE) * 16,
            wgpu::BufferUsages::STORAGE,
        );
        let tally = make(
            "grass tally",
            (u64::from(MAX_CHUNKS * BUCKETS) + u64::from(slice_cap)) * 4,
            wgpu::BufferUsages::STORAGE,
        );
        let blades = pages * PAGE;
        let pool = if self.vertex_storage {
            Pool::Buffer(make(
                "grass pool",
                u64::from(blades) * 16,
                wgpu::BufferUsages::STORAGE,
            ))
        } else {
            Pool::Texture(crate::gpu::data_texture::DataTexture::new(
                device,
                "grass pool",
                wgpu::TextureFormat::Rgba32Uint,
                blades,
                wgpu::TextureUsages::STORAGE_BINDING,
            ))
        };
        // Compact finishes reading scratch before mark/place/list. Reserve
        // one index per possible survivor, then eight more words per cached
        // pose and colour. Even at the fill cap all pool indices fit.
        let pose_capacity = ((slice_cap * SLICE * 4 - blades) / 8).min(blades);
        let list = if self.vertex_storage {
            Pool::Buffer(scratch.clone())
        } else {
            Pool::Texture(crate::gpu::data_texture::DataTexture::new(
                device,
                "grass list",
                wgpu::TextureFormat::R32Uint,
                blades,
                wgpu::TextureUsages::STORAGE_BINDING,
            ))
        };
        // Four texels a cell, side by side.
        let light = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("grass light"),
                size: wgpu::Extent3d {
                    width: light_cells * 4,
                    height: light_cells,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba32Float,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());
        let blocks = make(
            "grass blocks",
            u64::from(1 + blades / SHOW_BLOCK) * 4,
            wgpu::BufferUsages::STORAGE,
        );
        let starts = make(
            "grass starts",
            u64::from(MAX_CHUNKS + blades / SHOW_SLICE) * 16,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::UNIFORM,
        );
        let records = make(
            "grass records",
            u64::from(MAX_CHUNKS) * 16,
            wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::UNIFORM
                | wgpu::BufferUsages::COPY_DST,
        );
        let args = make(
            "grass args",
            u64::from(MAX_CHUNKS) * 4 * 20,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT,
        );
        let group = |label, layout, entries: &[wgpu::BindingResource]| {
            let entries: Vec<_> = entries
                .iter()
                .enumerate()
                .map(|(i, r)| wgpu::BindGroupEntry {
                    binding: i as u32,
                    resource: r.clone(),
                })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout,
                entries: &entries,
            })
        };
        let fill_group = group(
            "grass fill",
            &self.fill_layout,
            &[
                fill_uniform.as_entire_binding(),
                self.tile.as_entire_binding(),
                work.as_entire_binding(),
                scratch.as_entire_binding(),
                tally.as_entire_binding(),
                pool.binding(),
                job.as_entire_binding(),
            ],
        );
        let show_group = group(
            "grass show",
            &self.show_layout,
            &[
                draw_uniform.as_entire_binding(),
                pool.binding(),
                records.as_entire_binding(),
                show_uniform.as_entire_binding(),
                tally.as_entire_binding(),
                blocks.as_entire_binding(),
                starts.as_entire_binding(),
                args.as_entire_binding(),
                list.binding(),
                wgpu::BindingResource::TextureView(&self.wind_field),
                wgpu::BindingResource::TextureView(&self.trample),
            ],
        );
        let blade_tex = blade_tex.clone();
        let draw_group = build_draw_group(
            device,
            &self.draw_layout,
            &draw_uniform,
            &pool,
            &records,
            &self.wind_field,
            &self.trample,
            &blade_tex,
            &self.map_sampler,
            &list,
            &starts,
            &light,
        );
        FieldCache {
            buffer_bytes,
            key: 0,
            revision: 0,
            shade: Default::default(),
            chunks: BTreeMap::new(),
            used: vec![false; pages as usize],
            free_tables: (0..MAX_CHUNKS).rev().collect(),
            density: 1.0,
            frame: 0,
            fill_uniform,
            growth_group: self.growth.group(device, &job, job_bytes, &scratch),
            job,
            draw_uniform,
            show_uniform,
            work,
            slice_cap,
            records,
            starts,
            args,
            pool,
            list,
            pose_capacity,
            light,
            light_key: Default::default(),
            light_cache: Default::default(),
            blade_tex,
            fill_group,
            show_group,
            draw_group,
            maps_cache: Default::default(),
        }
    }
}

/// The cells a side a field drawn to `distance` metres needs of its light
/// grid, in whole workgroups: past [`LIGHT_CELLS`] they widen instead.
pub(super) fn light_cells(distance: f32) -> u32 {
    let across = (2.0 * distance / LIGHT_CELL).ceil() as u32 + 2;
    across.next_multiple_of(32).min(LIGHT_CELLS)
}

fn field_cache_capacity(pages: u32, old_pages: u32, slices: u32, old_slices: u32) -> (u32, u32) {
    let max_pages = POOL_BLADES / PAGE;
    let pages = pages
        .max(old_pages)
        .min(max_pages)
        .next_power_of_two()
        .clamp(16, max_pages);
    let min_slices = (pages * PAGE).div_ceil(SLICE * 4).max(64);
    let slices = slices
        .max(old_slices)
        .min(FILL_SLICES)
        .next_power_of_two()
        .clamp(min_slices, FILL_SLICES);
    (pages, slices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_cache_capacity_covers_pool_indices() {
        let cases = [
            (0, 0, 0, 0),
            (1, 0, 128, 0),
            (2, 0, 192, 0),
            (16, 0, 64, 0),
            (1024, 0, 1, 0),
            (8, 32, 64, 128),
            (u32::MAX, 0, u32::MAX, 0),
        ];
        for (req_pages, old_pages, req_slices, old_slices) in cases {
            let (pages, slices) =
                field_cache_capacity(req_pages, old_pages, req_slices, old_slices);
            assert!(pages.is_power_of_two());
            assert!(slices.is_power_of_two());
            assert!((16..=POOL_BLADES / PAGE).contains(&pages));
            assert!(slices <= FILL_SLICES);
            assert!(slices * SLICE * 4 >= pages * PAGE);
            assert!(pages >= old_pages);
            assert!(slices >= old_slices);
        }
    }
}
