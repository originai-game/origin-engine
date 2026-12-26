p='/tmp/wl/crates/og-render/src/renderer/init.rs'
s=open(p).read()
a="""        Self::build_on_device(BuildOnDeviceInputs {
            adapter,"""
assert s.count(a)==1
s=s.replace(a,"""        let pad: u32 = std::env::var("OG_PAD").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        eprintln!("OG_PAD {pad}");
        for _ in 0..pad {
            std::mem::forget(device.create_texture(&wgpu::TextureDescriptor {
                label: Some("pad"),
                size: wgpu::Extent3d { width: 64, height: 64, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            }));
        }
"""+a)
open(p,'w').write(s)
