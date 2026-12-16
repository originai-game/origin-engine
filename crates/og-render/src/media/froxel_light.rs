//! The froxel light grid: what a medium of unit albedo takes at each froxel
//! of the main camera's view, for the effects drawn as a lit medium
//! (particles, strips and effect meshes: froxel_light.wgsl `froxel_light`).
//!
//! The volumetric pass (volumetric.rs) fills it over the froxel grid: from
//! the fog's own samples where the fog is drawn, out to its reach
//! (volumetric_froxel.wgsl `inject_lit`), else with one sample a froxel out
//! to [`crate::volumetric::FOG_REACH`] (`inject_light`). A froxel holds, in
//! rgb, the mean radiance of the light arriving from every side (the
//! environment's and the irradiance field's, as the fog takes it) and of
//! the cluster's local lights through their shadows and cookies, spots
//! included; in a, the sun's visibility (its cascades × the clouds'
//! shadow), not its colour. Each frame's samples blend with the grid's
//! history as the fog's do (90 % kept, clamped to the neighbouring
//! froxels'): the inject writes the next grid beside the one it reads as
//! history and copies it over that one, so the effects read one texture.
//!
//! The frame makes it where its effects ask for it
//! (`FrameEffects::froxel_light`), the volume is the froxel grid, the
//! effects' quality is above low ([`crate::RenderQuality::effects`]) and
//! the camera is a perspective one above water; the frame uniform's
//! `vol_light` says whether it holds this frame's light.

/// froxel_light.wgsl: `froxel_light`, after frame.wgsl, with the grid
/// declared at the effect group's binding 8.
pub(crate) const FROXEL_LIGHT_WGSL: &str = wgsl!("froxel_light.wgsl");

/// The light grid's format: half floats, as the fog's volumes.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The entry a reader's layout gives the grid at `binding` (the effect
/// group's 8): a filterable 3D texture, read with the frame group's
/// `ibl_sampler`.
pub(crate) fn layout_entry(binding: u32, stages: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: stages,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D3,
            multisampled: false,
        },
        count: None,
    }
}

/// The grid's volumes at one size.
struct Volumes {
    /// What the effects read and the inject's history.
    grid: wgpu::TextureView,
    /// What the inject writes, copied over `grid`.
    next: wgpu::TextureView,
    /// The inject's group 2 (`light_out`, `light_history`).
    group: wgpu::BindGroup,
}

/// The light grid: the inject's group layout, its volumes once a frame
/// asks for them, and the frame it was last filled in.
pub(crate) struct LightGrid {
    /// The inject's group 2: the grid it writes and the grid it blends.
    pub layout: wgpu::BindGroupLayout,
    volumes: Option<Volumes>,
    filled: Option<u64>,
}

fn volume(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 3],
    usage: wgpu::TextureUsages,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: size[2],
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: FORMAT,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default())
}

impl LightGrid {
    pub fn new(device: &wgpu::Device) -> LightGrid {
        let compute = wgpu::ShaderStages::COMPUTE;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("froxel light"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: compute,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: FORMAT,
                        view_dimension: wgpu::TextureViewDimension::D3,
                    },
                    count: None,
                },
                layout_entry(1, compute),
            ],
        });
        LightGrid {
            layout,
            volumes: None,
            filled: None,
        }
    }

    /// Its volumes at `size` (froxels across, down and deep), made again
    /// when the size changes (and its history with them).
    pub fn ensure(&mut self, device: &wgpu::Device, size: [u32; 3]) {
        let current = self.volumes.as_ref().map(|v| {
            let s = v.grid.texture().size();
            [s.width, s.height, s.depth_or_array_layers]
        });
        if current == Some(size) {
            return;
        }
        let grid = volume(
            device,
            "froxel light",
            size,
            wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
        );
        let next = volume(
            device,
            "froxel light next",
            size,
            wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
        );
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("froxel light"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&next),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&grid),
                },
            ],
        });
        self.volumes = Some(Volumes { grid, next, group });
        self.filled = None;
    }

    /// Marks it filled in `frame`: the weight its history keeps there, 0
    /// unless it was filled the frame before and `kept` (the view moved on
    /// from that frame's, and the grid's depth is the same).
    pub fn fill(&mut self, frame: u64, kept: bool) -> f32 {
        let weight = if kept && self.filled == Some(frame.wrapping_sub(1)) {
            0.9
        } else {
            0.0
        };
        self.filled = Some(frame);
        weight
    }

    /// The inject's group 2, once the volumes are made.
    pub fn group(&self) -> Option<&wgpu::BindGroup> {
        self.volumes.as_ref().map(|v| &v.group)
    }

    /// The grid the effects read, once made.
    pub fn view(&self) -> Option<&wgpu::TextureView> {
        self.volumes.as_ref().map(|v| &v.grid)
    }

    /// After the inject: what it wrote over the grid the effects read.
    pub fn copy(&self, encoder: &mut wgpu::CommandEncoder) {
        if let Some(v) = &self.volumes {
            encoder.copy_texture_to_texture(
                v.next.texture().as_image_copy(),
                v.grid.texture().as_image_copy(),
                v.grid.texture().size(),
            );
        }
    }

    /// Forgets the grid's temporal history (camera cut, resize, scene switch).
    pub fn reset(&mut self) {
        self.filled = None;
    }

    /// Whether the grid holds history from the frame immediately before `frame`.
    pub fn has_history_for(&self, frame: u64) -> bool {
        self.filled.is_some_and(|f| f + 1 == frame)
    }

    pub fn set_filled(&mut self, frame: Option<u64>) {
        self.filled = frame;
    }

    /// Saves the grid texture on the GPU when it holds history for `frame`.
    pub fn save(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        frame: u64,
    ) -> Option<crate::GpuCopy> {
        if !self.has_history_for(frame) {
            return None;
        }
        let v = self.volumes.as_ref()?;
        Some(crate::GpuCopy::of(
            device,
            encoder,
            &[v.grid.texture()],
            &[],
        ))
    }

    /// Restores a saved grid texture into the current volume; false if the
    /// volume was not allocated or changed size.
    pub fn restore_grid(&self, encoder: &mut wgpu::CommandEncoder, copy: &crate::GpuCopy) -> bool {
        let Some(v) = &self.volumes else {
            return false;
        };
        copy.back(encoder, &[v.grid.texture()], &[])
    }

    /// GPU bytes of its volumes.
    pub fn bytes(&self) -> u64 {
        self.volumes.as_ref().map_or(0, |v| {
            crate::gpu::texture::view_bytes(&v.grid) + crate::gpu::texture::view_bytes(&v.next)
        })
    }
}
