//! The outlines' colours. The prepass's outline target has 15 bits for a line's colour beside its width and its
//! object, too few for a colour: it holds the colour's row in this table instead (lighting.wgsl `outline_bytes`), and
//! the outline passes read the row back as it was given (fxpost.wgsl `line_color`).

/// The material style's line, for surfaces without a material (terrain_lit.wgsl). Row 0 is the scene's own outline,
/// which the passes have in their uniform.
const STYLE: usize = 1;
/// The first material's row.
const MATERIALS: usize = 2;
/// The rows 15 bits count.
const ROWS: usize = 1 << 15;
/// Texels across the table (fxpost.wgsl `line_color`).
const WIDTH: usize = 256;

/// The row of the scene's material `index`; one past the table's end takes the style's.
pub(crate) fn material_row(index: usize) -> usize {
    let row = MATERIALS + index;
    if row < ROWS { row } else { STYLE }
}

pub(crate) struct LineColors {
    pub view: wgpu::TextureView,
    texture: wgpu::Texture,
    /// Counts the texture's remakes: what binds its view rebinds.
    pub generation: u64,
    held: Vec<[f32; 4]>,
}

fn texture(device: &wgpu::Device, rows: usize) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("line colours"),
        size: wgpu::Extent3d {
            width: WIDTH as u32,
            height: rows.div_ceil(WIDTH) as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

impl LineColors {
    pub(crate) fn new(device: &wgpu::Device) -> LineColors {
        let texture = texture(device, 1);
        LineColors {
            view: texture.create_view(&Default::default()),
            texture,
            generation: 0,
            held: Vec::new(),
        }
    }

    /// Holds the style's line colour and each material's, written when one changed.
    pub(crate) fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        style: [f32; 3],
        materials: impl Iterator<Item = [f32; 3]>,
    ) {
        let mut colors: Vec<[f32; 4]> = [[0.0; 3], style]
            .into_iter()
            .chain(materials)
            .take(ROWS)
            .map(|c| {
                let [r, g, b] = c.map(|v| v.clamp(0.0, 1.0));
                [r, g, b, 1.0]
            })
            .collect();
        colors.resize(colors.len().next_multiple_of(WIDTH), [0.0; 4]);
        if colors == self.held {
            return;
        }
        let height = (colors.len() / WIDTH) as u32;
        if self.texture.height() != height {
            self.texture = texture(device, colors.len());
            self.view = self.texture.create_view(&Default::default());
            self.generation += 1;
        }
        crate::traffic::write_texture(
            queue,
            self.texture.as_image_copy(),
            bytemuck::cast_slice(&colors),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some((WIDTH * std::mem::size_of::<[f32; 4]>()) as u32),
                rows_per_image: Some(height),
            },
            self.texture.size(),
        );
        self.held = colors;
    }
}
