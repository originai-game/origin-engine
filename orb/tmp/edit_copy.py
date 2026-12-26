p='crates/og-render/src/renderer/render/pass_main.rs'
s=open(p).read()
def sub(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
# one helper
sub('''        // Each part of the pass stores what a later part loads again: the
''','''        let copy_scene = |encoder: &mut crate::Encoder| {
            if let Some(copy) = self.graph.try_view(GraphTarget::SceneCopy) {
                encoder.copy_texture_to_texture(
                    hdr.texture().as_image_copy(),
                    copy.texture().as_image_copy(),
                    wgpu::Extent3d {
                        width: self.width,
                        height: self.height,
                        depth_or_array_layers: 1,
                    },
                );
            }
        };
        // Each part of the pass stores what a later part loads again: the
''')
sub('''            if water_copy && let Some(copy) = self.graph.try_view(GraphTarget::SceneCopy) {
                encoder.copy_texture_to_texture(
                    hdr.texture().as_image_copy(),
                    copy.texture().as_image_copy(),
                    size,
                );
            }
''','''            if water_copy {
                copy_scene(encoder);
            }
''')
sub('''            if let Some(copy) = self.graph.try_view(GraphTarget::SceneCopy) {
                encoder.copy_texture_to_texture(
                    hdr.texture().as_image_copy(),
                    copy.texture().as_image_copy(),
                    wgpu::Extent3d {
                        width: self.width,
                        height: self.height,
                        depth_or_array_layers: 1,
                    },
                );
            }
            pass = begin(encoder, false, false, "main (distortion)", target_config);
''','''            copy_scene(encoder);
            pass = begin(encoder, false, false, "main (distortion)", target_config);
''')
sub('''            pass = begin(
                encoder,
                false,
                keep,
                if serial || !water_draws.is_empty() {
''','''            let over_water = fluid_frame.is_some() && !water_draws.is_empty();
            pass = begin(
                encoder,
                false,
                keep || over_water,
                if serial || !water_draws.is_empty() {
''')
sub('''            if let Some(f) = fluid_frame {
                stats.draw_calls += self
''','''            // A fluid over a body of water is seen through onto its surface.
            // Refracting the copy the water itself refracted, it would show
            // the bed there: a hole in the water, cut to its outline.
            if over_water {
                drop(pass);
                copy_scene(encoder);
                pass = begin(encoder, false, keep, "main (fluid)", target_config);
                pass.set_bind_group(0, frame_bind_group, &[]);
                pass.set_bind_group(2, fx_group, &[]);
            }
            if let Some(f) = fluid_frame {
                stats.draw_calls += self
''')
open(p,'w').write(s)
