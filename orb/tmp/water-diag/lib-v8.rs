//! Origin Engine's device layer: what is made on a wgpu device and how,
//! below the renderer (og-render) and the UI's paint pass (og-ui-paint),
//! which a page draws without the renderer (og-ui-preview).
//!
//! - [`deferred`]: the pipeline cache. Every pipeline is an entry made when
//!   it is first asked for, by the host's compiler.
//! - [`traffic`]: what moves between the CPU and the GPU, counted where it
//!   moves. A crate that draws makes its buffers, uploads and pipelines
//!   through it (its clippy.toml bans the wgpu calls).
//! - [`pipeline_cache`]: compiled pipelines kept across runs.
//! - [`data_texture`]: rows a vertex stage reads from a texture.
//! - Shader modules as the device compiles them ([`shader_module`]),
//!   buffers with contents ([`buffer_init`]), target textures and the
//!   sprite's bind group, which the paint pass binds an image, a glyph page
//!   or a layer through.

pub mod data_texture;
pub mod deferred;
pub mod pipeline_cache;
pub mod pipeline_pool;
pub mod shader_composer;
pub mod traffic;

use wgpu::util::DeviceExt;

/// The float format a frame is drawn in before it is shown: the renderer's
/// HDR target, and a wide-gamut or HDR output.
pub const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// `wgsl` as a WebGPU compatibility device compiles it: the per-pixel
/// derivatives (`dpdxFine`, `dpdyFine`, `fwidthFine`, which every shader
/// takes so D3D12 filters as Metal does) as the plain ones, which that
/// mode allows alone (gpuweb's compatibility-mode proposal).
pub fn compat_wgsl(wgsl: &str) -> String {
    shader_composer::lower_compat(wgsl).into_owned()
}

/// Rewrites `wgsl` via [`compat_wgsl`] when `device` is a WebGPU
/// compatibility-mode device (lacking `core-features-and-limits`); returns
/// `wgsl` unchanged otherwise.
pub fn maybe_compat_wgsl<'a>(
    device: &wgpu::Device,
    wgsl: std::borrow::Cow<'a, str>,
) -> std::borrow::Cow<'a, str> {
    let mut wgsl = wgsl;
    if let Ok(v) = std::env::var("OG_DIAG") { for (k, from, to) in [
        ("1", "  if (kind.spray || kind.jet) {\n", "  if (kind.spray || (kind.jet && in.white.x > 0.5)) {\n"),
        ("2", "const CROWDING: f32 = 165.0;", "const CROWDING: f32 = 96.0;"),
        ("3", "  if (kind.spray || kind.jet) {\n", "  if ((kind.spray || kind.jet) && in.white.x * in.white.y > 0.0 && scene - center_depth + reach > 0.0 && all(abs(at) < vec2f(1.0))) {\n"),
        ("4", "  if (kind.spray || kind.jet) {\n", "  if ((kind.spray || kind.jet) && in.white.x * in.white.y > 0.0 && scene - center_depth + reach > 0.0 && all(abs(at) < vec2f(1.0))) {\n"),
        ("4", "      var share = mix(strand.z, 0.42, in.white.x) / f32(PACKETS);", "      let many = clamp(96.0 * in.white.x, 12.0, 48.0); if (kind.jet && f32(j) >= many) { break; }\n      var share = mix(strand.z, 0.42, in.white.x) * min(many - f32(j), 1.0) / many;"),
        ("5", "  if (kind.spray || kind.jet) {\n", "  if (false) {\n"),
        ("6", "  if (kind.spray || kind.jet) {\n", "  if ((kind.spray || kind.jet) && in.white.x * in.white.y > 0.0 && scene - center_depth + reach > 0.0 && all(abs(at) < vec2f(1.0))) {\n"),
        ("6", "  if (surfaced) {\n    color = vec4f(clear_color(in, d, here, slope, filled), 1.0) * edge;\n  }\n", "  var over = vec4f(0.0);\n  var under = vec4f(0.0);\n"),
        ("6", "    let over = veil * max(ahead, white_sheet_at(in.pos.xy).y);\n    color = over + color * (1.0 - over.a) + (veil - over) * (1.0 - edge);\n", "    over = veil * max(ahead, white_sheet_at(in.pos.xy).y);\n    under = veil - over;\n"),
        ("6", "fn clear_color(in: FullOut, d: f32, here: vec2f, slope: vec2f, filled: bool) -> vec3f {", "fn clear_color(in: FullOut, d: f32, here: vec2f, slope: vec2f, filled: bool, under: vec4f) -> vec3f {"),
        ("6", "  let background = unexposed(textureSampleLevel(scene_color, fluid_sampler, ruv, 0.0).rgb);", "  let background = under.rgb + (1.0 - under.a) * unexposed(textureSampleLevel(scene_color, fluid_sampler, ruv, 0.0).rgb);"),
        ("6", "    if (in_front) { nearest = d_w; }\n  }\n", "    if (in_front) { nearest = d_w; }\n  }\n  if (surfaced) { color = vec4f(clear_color(in, d, here, slope, filled, under), 1.0) * edge; }\n  color = over + color * (1.0 - over.a) + under * (1.0 - edge);\n"),
    ] { if v == k && wgsl.contains(from) { eprintln!("DIAG {k} applied"); wgsl = wgsl.replace(from, to).into(); } } }
    if cfg!(target_arch = "wasm32")
        && !device
            .features()
            .contains(wgpu::Features::CORE_FEATURES_AND_LIMITS)
        && device.adapter_info().backend == wgpu::Backend::BrowserWebGpu
    {
        match shader_composer::lower_compat(&wgsl) {
            std::borrow::Cow::Borrowed(_) => wgsl,
            std::borrow::Cow::Owned(s) => std::borrow::Cow::Owned(s),
        }
    } else {
        wgsl
    }
}

/// `device.create_shader_module(desc)`, its WGSL rewritten by
/// [`maybe_compat_wgsl`] on a WebGPU device without `core-features-and-limits`,
/// a compatibility-mode device, which refuses the module otherwise.
pub fn shader_module(
    device: &wgpu::Device,
    mut desc: wgpu::ShaderModuleDescriptor,
) -> wgpu::ShaderModule {
    if let wgpu::ShaderSource::Wgsl(wgsl) = desc.source {
        desc.source = wgpu::ShaderSource::Wgsl(maybe_compat_wgsl(device, wgsl));
    }
    let label = desc.label;
    deferred::recorded_module(label, || device.create_shader_module(desc))
}

/// A buffer holding `desc.contents`, as `create_buffer_init` makes it.
///
/// On the web (fork s71) it is created unmapped and written with
/// `queue.writeBuffer` straight from wasm memory: `mappedAtCreation` copies
/// the bytes into a JS ArrayBuffer first, and Chrome's mapped-at-creation
/// path was most of the long GPU-process tasks of a large boot. The write
/// lands before the next submission, so every use of the buffer sees it.
/// A buffer that maps again (`MAP_READ` or `MAP_WRITE`) and natively, it is
/// `create_buffer_init`. Every buffer with initial contents in og-render is
/// made here (clippy.toml refuses `create_buffer_init`).
#[track_caller]
pub fn buffer_init(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    desc: &wgpu::util::BufferInitDescriptor,
) -> wgpu::Buffer {
    #[cfg(target_arch = "wasm32")]
    if !desc.contents.is_empty()
        && !desc
            .usage
            .intersects(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::MAP_WRITE)
    {
        // The size create_buffer_init gives it: the contents rounded up to
        // COPY_BUFFER_ALIGNMENT, the padding zero.
        let align = wgpu::COPY_BUFFER_ALIGNMENT as usize;
        let padded_len = desc.contents.len().div_ceil(align) * align;
        let whole = desc.contents.len() / align * align;
        let buffer = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: desc.label,
                size: padded_len as u64,
                usage: desc.usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        if whole == desc.contents.len() {
            crate::traffic::write_buffer(queue, &buffer, 0, desc.contents);
        } else if padded_len <= 4096 {
            let mut padded = [0u8; 4096];
            padded[..desc.contents.len()].copy_from_slice(desc.contents);
            crate::traffic::write_buffer(queue, &buffer, 0, &padded[..padded_len]);
        } else {
            if whole > 0 {
                crate::traffic::write_buffer(queue, &buffer, 0, &desc.contents[..whole]);
            }
            let mut tail = [0u8; wgpu::COPY_BUFFER_ALIGNMENT as usize];
            tail[..desc.contents.len() - whole].copy_from_slice(&desc.contents[whole..]);
            crate::traffic::write_buffer(queue, &buffer, whole as u64, &tail);
        }
        return buffer;
    }
    let _ = queue;
    let len = desc.contents.len() as u64;
    crate::traffic::made_with_contents(len.next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT), len);
    #[allow(clippy::disallowed_methods)]
    device.create_buffer_init(desc)
}

pub fn target_texture(
    device: &wgpu::Device,
    label: &str,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

pub fn bind_group(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    resources: &[wgpu::BindingResource],
) -> wgpu::BindGroup {
    let entries: Vec<_> = resources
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
}

/// The sprite's group: a texture, its filtering sampler and four floats
/// of parameters ([`sprite_bind_group`]). The renderer's sprites and the
/// paint pass bind an image, a glyph page or a layer through it.
pub fn sprite_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("sprite"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    })
}

pub fn sprite_bind_group(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    params: [f32; 4],
) -> wgpu::BindGroup {
    let buffer = crate::buffer_init(
        device,
        queue,
        &wgpu::util::BufferInitDescriptor {
            label: Some("sprite params"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        },
    );
    bind_group(
        device,
        "sprite",
        layout,
        &[
            wgpu::BindingResource::TextureView(view),
            wgpu::BindingResource::Sampler(sampler),
            buffer.as_entire_binding(),
        ],
    )
}

/// One code value of the output `format`, encoded: what a gradient's dither
/// spreads its pixels across so a shallow ramp shows no steps where the
/// output stores it. A float output is dithered for the 8 bits a display
/// or a capture reads it back at.
pub fn dither_step(format: wgpu::TextureFormat) -> f32 {
    use wgpu::TextureFormat as F;
    match format {
        F::Rgb10a2Unorm => 1.0 / 1023.0,
        F::Rgba16Unorm => 1.0 / 65535.0,
        _ => 1.0 / 255.0,
    }
}

#[cfg(test)]
mod tests {
    use super::compat_wgsl;

    #[test]
    fn compat_wgsl_lowers_fine_derivatives() {
        let src = "let a = dpdxFine(uv); let b = dpdyFine(uv); let c = fwidthFine(uv);";
        let out = compat_wgsl(src);
        assert!(!out.contains("dpdxFine"));
        assert!(!out.contains("dpdyFine"));
        assert!(!out.contains("fwidthFine"));
        assert!(out.contains("dpdx(uv)"));
        assert!(out.contains("dpdy(uv)"));
        assert!(out.contains("fwidth(uv)"));
    }
}
