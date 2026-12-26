p='crates/og-render/src/renderer/render/pass_probes.rs'
s=open(p).read()
def sub(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
sub('''                // The face's pass; with water it ends after the
                // sky (`first`), keeping its colour and depth,
                // and goes on over the face's copy.
                let begin = |encoder: &mut Encoder, first: bool| {
                    // Resolve straight into the water's copy. The final
                    // resolve alone writes the cube face.
                    let keep = copy.is_some() && first;
                    let resolve_target = if s.msaa.is_none() {
                        None
                    } else if keep {
                        copy
''','''                // The face's pass; with water it ends after the
                // sky (`first`), keeping its colour and depth
                // (`keep`), and goes on over the face's copy.
                let begin = |encoder: &mut Encoder, first: bool, keep: bool| {
                    // Resolve straight into the water's copy. The later
                    // parts, which may read that copy, write the cube face.
                    let resolve_target = if s.msaa.is_none() {
                        None
                    } else if first && keep {
                        copy
''')
sub('''                if let Some(copy) = copy {
                    drop(pass);
                    if s.msaa.is_none() {
                        encoder.copy_texture_to_texture(
                            wgpu::TexelCopyTextureInfo {
                                texture: &s.capture,
                                mip_level: 0,
                                origin: wgpu::Origin3d {
                                    x: 0,
                                    y: 0,
                                    z: face as u32,
                                },
                                aspect: wgpu::TextureAspect::All,
                            },
                            copy.texture().as_image_copy(),
                            wgpu::Extent3d {
                                width: s.size,
                                height: s.size,
                                depth_or_array_layers: 1,
                            },
                        );
                    }
                    pass = begin(encoder, false);
''','''                if let Some(copy) = copy {
                    drop(pass);
                    let copy_face = |encoder: &mut Encoder| {
                        encoder.copy_texture_to_texture(
                            wgpu::TexelCopyTextureInfo {
                                texture: &s.capture,
                                mip_level: 0,
                                origin: wgpu::Origin3d {
                                    x: 0,
                                    y: 0,
                                    z: face as u32,
                                },
                                aspect: wgpu::TextureAspect::All,
                            },
                            copy.texture().as_image_copy(),
                            wgpu::Extent3d {
                                width: s.size,
                                height: s.size,
                                depth_or_array_layers: 1,
                            },
                        );
                    };
                    if s.msaa.is_none() {
                        copy_face(encoder);
                    }
                    let over_water = water.is_some() && fluid.is_some();
                    pass = begin(encoder, false, over_water);
''')
sub('''                    if let Some(f) = fluid {
                        stats.draw_calls += self
''','''                    // The fluid sees the water through it (pass_main.rs).
                    if over_water {
                        drop(pass);
                        copy_face(encoder);
                        pass = begin(encoder, false, false);
                        pass.set_bind_group(0, &face_groups[k], &[]);
                    }
                    if let Some(f) = fluid {
                        stats.draw_calls += self
''')
open(p,'w').write(s)
