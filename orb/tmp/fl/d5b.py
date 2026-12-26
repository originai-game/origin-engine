R='/tmp/wl/crates/'
def sub(f,a,b,n=1):
    s=open(R+f).read(); assert s.count(a)==n,(f,a[:70],s.count(a)); open(R+f,'w').write(s.replace(a,b))
L='og-render-data/shaders/water_waterline.wgsl'
s=open(R+L).read()
s=s.replace("""// water the surface draws up on a lens. The blend takes one share of what lies under it: its luminance's.
""","""// water the surface draws up on a lens. It is drawn twice: once to take from each colour what the water takes of it,
// then to add the water's light. (One blend has one share for all three, and the reds of the bed came through it.)
""")
i=s.index("@fragment\nfn fs_waterline")
s=s[:i]+"""// What the waterline finds at a pixel: the ray it is seen along and the water's level there; how much of the pixel
// is under the surface, and how much of it the meniscus.
struct LineAt {
  ray: FogRay,
  level: f32,
  under: f32,
  band: f32,
};

fn waterline_at(in: LineOut) -> LineAt {
  let n4 = frame.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
  let near = n4.xyz / n4.w;
  let s = near.y - waterline_height(near.xz);
  // Its distance from the line in pixels (the height's change across a pixel).
  let px = s / max(fwidthFine(s), 1e-7);
  // What lies under it: seen through the water over its distance (the view depth along the view's ray of what lies
  // under the surfaces), lit as deep as it lies.
  let dir = pixel_ray(in.ndc);
  let depth = textureLoad(under_depth, under_texel(in.clip.xy * water.body.screen.zw), 0).r;
  let dist = min(depth / max(dot(dir, frame.view_forward.xyz), 1e-3), 1e5);
  return LineAt(
    FogRay(frame.view_pos.xyz, dir, dist), near.y - s, 1.0 - smoothstep(-0.5, 0.5, px),
    (1.0 - smoothstep(0.5 * MENISCUS, MENISCUS, abs(px))) * 0.85,
  );
}

fn waterline_path(ray: FogRay, level: f32) -> MediaPath {
  let b = water.body.scattering.rgb;
  let c = max(water.body.absorption.rgb + b, vec3<f32>(1e-5));
  return water_path(ray, level, b, c, 0.0, 0.0);
}

// What of the frame drawn so far still comes through, colour by colour: multiplied into it.
@fragment
fn fs_waterline_through(in: LineOut) -> @location(0) vec4<f32> {
  let at = waterline_at(in);
  let through = mix(vec3<f32>(1.0), waterline_path(at.ray, at.level).through, at.under);
  return vec4<f32>(through * (1.0 - at.band), 1.0);
}

// The light the water adds.
@fragment
fn fs_waterline(in: LineOut) -> @location(0) vec4<f32> {
  let at = waterline_at(in);
  let dir = at.ray.dir;
  let path = waterline_path(at.ray, at.level);
  var lamps = vec3<f32>(0.0);
  if (at.under > 0.0) {
    let eye = vec3<f32>(frame.view_pos.x, min(frame.view_pos.y, at.level), frame.view_pos.z);
    let wet = select(at.ray.d, min(at.ray.d, (at.level - eye.y) / max(dir.y, 1e-6)), dir.y > 0.0);
    lamps = water_lamps(every_light(), water_medium(), eye, dir, at.level, wet, 0.5, LINE_LAMP_TAPS, 0.5);
  }
  // The meniscus: a dark band along the line, the water's own colour seen edge on through the lens of it.
  let colour = waterline_path(FogRay(frame.view_pos.xyz, vec3<f32>(dir.x, 0.0, dir.z), 1e5), at.level).light;
  return vec4<f32>(exposed(mix((path.light + lamps) * at.under, colour * 0.25, at.band)), 0.0);
}
"""
open(R+L,'w').write(s)
P='og-render/src/systems/water/pipelines.rs'
sub(P,"""    /// The falls' curtains (culled back faces) and mist (instanced), and
    /// the waterline (a full-screen triangle, untested): premultiplied over
    /// the frame, writing no depth.
""","""    /// The falls' curtains (culled back faces) and mist (instanced),
    /// premultiplied over the frame, writing no depth.
""")
sub(P,"    pub waterline: Sampled<wgpu::RenderPipeline>,\n","""    /// The waterline (a full-screen triangle, untested): what it takes from
    /// the frame, then what it adds.
    pub waterline: [Sampled<wgpu::RenderPipeline>; 2],
""")
sub(P,"                    compare: wgpu::CompareFunction| {","                    compare: wgpu::CompareFunction,\n                    blend: wgpu::BlendState| {")
sub(P,"blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),","blend: Some(blend),")
sub(P,"                wgpu::CompareFunction::Greater,\n            ),","                wgpu::CompareFunction::Greater,\n                wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,\n            ),",2)
s=open(R+P).read()
i=s.index("            waterline: over("); j=s.index("            ),\n",i)+len("            ),\n")
s=s[:i]+"""            waterline: [
                ("fs_waterline_through", wgpu::BlendFactor::Zero, wgpu::BlendFactor::Src),
                ("fs_waterline", wgpu::BlendFactor::One, wgpu::BlendFactor::One),
            ]
            .map(|(fs, src_factor, dst_factor)| {
                over(
                    "water waterline",
                    "vs_waterline",
                    fs,
                    &[],
                    None,
                    wgpu::CompareFunction::Always,
                    wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor,
                            dst_factor,
                            operation: wgpu::BlendOperation::Add,
                        },
                        // (The frame's own alpha stays.)
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Zero,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    },
                )
            }),
"""+s[j:]
s=s.replace("[&self.curtain, &self.mist, &self.waterline]","[&self.curtain, &self.mist]\n            .into_iter()\n            .chain(&self.waterline)\n        ")
open(R+P,'w').write(s)
Q='og-render/src/systems/water/prepare.rs'
sub(Q,"            cell(&self.pipelines.waterline, marked).start();","            for p in &self.pipelines.waterline {\n                cell(p, marked).start();\n            }")
sub(Q,"            cell(&p.waterline, marked),","            cell(&p.waterline[0], marked),\n            cell(&p.waterline[1], marked),")
D='og-render/src/systems/water/draw.rs'
sub(D,"&& let Some(waterline) = pick(&self.pipelines.waterline, marked)","&& let [Some(through), Some(light)] =\n                self.pipelines.waterline.each_ref().map(|p| pick(p, marked))")
sub(D,"""                pass.set_pipeline(waterline);
                pass.set_bind_group(1, &d.group, &[]);
                pass.draw(0..3, 0..1);
                calls += 1;
""","""                pass.set_bind_group(1, &d.group, &[]);
                for pipeline in [through, light] {
                    pass.set_pipeline(pipeline);
                    pass.draw(0..3, 0..1);
                    calls += 1;
                }
""")
