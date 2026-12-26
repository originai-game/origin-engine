import re
R='/tmp/wl/crates/'
def sub(f,pairs):
    s=open(R+f).read()
    for a,b in pairs:
        assert s.count(a)==1,(f,s.count(a),a[:70]); s=s.replace(a,b)
    open(R+f,'w').write(s)
sub('og-render-data/shaders/caustics.wgsl',[
("""share of CAUSTIC_H (finer near zero, where most of the sea's curvature lies).
struct""","""share of CAUSTIC_H (finer near zero, where most of the sea's curvature lies); after its rows, the surface's height
// over its rest level on a wider grid about the same centre, two half floats a word.
struct"""),
("""// A sea's long waves' curvature over `p`,""","""fn caustic_height(i: vec2<i32>, n: i32) -> f32 {
  let half = n / 2;
  let c = clamp(i, vec2<i32>(0), vec2<i32>(half - 1));
  let k = u32(n * n + c.y * (half / 2) + c.x / 2);
  return unpack2x16float(caustic_grid.w[k / 4u][k % 4u])[c.x % 2];
}

// How far `p` lies under the drawn surface (m; not above 0 out of the water): under the waves where the grid holds
// them, some 35 m about the camera, and past it under half their significant height below the rest level, so what
// stands dry in a trough is not lit as a bed.
fn water_depth(p: vec3<f32>) -> f32 {
  let rest = frame.caustics.x - p.y;
  let swing = frame.caustics_cells[1].z;
  if (swing <= 0.0 || rest <= -3.0 * swing) { return rest; }
  if (frame.caustics_cells[1].w < 0.5) { return rest - swing; }
  let g = frame.caustics_cells[0];
  let n = i32(g.w);
  let half = f32(n / 2);
  // The Hessian's texel by 6, about the same centre (water_caustics.wgsl).
  let u = (p.xz - g.xy) / (6.0 * g.z) + half / 3.0;
  let i = vec2<i32>(floor(u));
  let f = fract(u);
  let h = mix(mix(caustic_height(i, n), caustic_height(i + vec2<i32>(1, 0), n), f.x),
              mix(caustic_height(i + vec2<i32>(0, 1), n), caustic_height(i + vec2<i32>(1, 1), n), f.x), f.y);
  let edge = max(abs(u.x / half - 0.5), abs(u.y / half - 0.5)) * 2.0;
  return rest + mix(h, -swing, smoothstep(0.75, 0.92, edge));
}

// A sea's long waves' curvature over `p`,"""),
("  let depth = c.x - p.y;\n","  let depth = water_depth(p);\n"),
("fading out at the grid's edge (it holds 25.6 m about the","fading out at the grid's edge (it holds 24 m about the"),
])
sub('og-render-data/shaders/frame.wgsl',[
("a sea: [0] its grid, [1].xy that origin, [1].w 1","with a grid: [0] its grid, [1].xy that origin, [1].w 1; [1].z half the waves' significant height (m)"),
])
sub('og-render-data/shaders/water_caustics.wgsl',[
("""// at the mip whose texel is the grid's. The open water's (the seabed's shoaling is left out). Prepended by the library
// and water_waves.wgsl.
""","""// at the mip whose texel is the grid's. The open water's (the seabed's shoaling is left out).
//
// After the Hessian's rows, how high the drawn surface stands over its rest level: what decides whether a point is in
// the water at all. On half as many texels an edge, each six of the Hessian's, about the same centre, over the seabed.
// Prepended by the library and water_waves.wgsl.
"""),
("""  grid: vec4<f32>,
};""","""  grid: vec4<f32>,
  // The seabed: xy its texel (0, 0)'s centre (frame xz), z its texel (m).
  seabed: vec4<f32>,
  // xy its texels along x and z (0 without one).
  extent: vec4<f32>,
};"""),
("""// The seabed under a point, for water_waves.wgsl: the open water's (none).
fn shore_at(p: vec2<f32>) -> ShoreSample {
  return NO_SHORE;
}
""","""// Depth, signed distance to the waterline, the distance's gradient (og_env::shore).
@group(0) @binding(4) var seabed: texture_2d<f32>;

// The seabed under frame point p, bilinear (og_env::shore::Shore::sample, as the surface's own shore_at).
fn shore_at(p: vec2<f32>) -> ShoreSample {
  let g = (p - water.seabed.xy) / max(water.seabed.z, 1e-6);
  if (any(g < vec2<f32>(0.0)) || any(g > water.extent.xy - 1.0)) { return NO_SHORE; }
  let size = vec2<i32>(water.extent.xy);
  let i = clamp(vec2<i32>(floor(g)), vec2<i32>(0), size - 2);
  let f = clamp(g - vec2<f32>(i), vec2<f32>(0.0), vec2<f32>(1.0));
  let a = textureLoad(seabed, i, 0);
  let b = textureLoad(seabed, i + vec2<i32>(1, 0), 0);
  let c = textureLoad(seabed, i + vec2<i32>(0, 1), 0);
  let d = textureLoad(seabed, i + vec2<i32>(1, 1), 0);
  return shore_between(g, vec2<f32>(size), a, b, c, d, f);
}
"""),
("""@compute @workgroup_size(8, 8, 1)
""","""// The drawn surface's height over its rest level above the frame's xz `at`: of the rest point its waves carry there.
fn surface_over(at: vec2<f32>, cell: f32) -> f32 {
  var rest = at;
  for (var i = 0; i < 3; i++) { rest = at - wave_vertex(rest, cell).d.xz; }
  return wave_vertex(rest, cell).d.y;
}

@compute @workgroup_size(8, 8, 1)
"""),
("""  let ts = water.grid.z;
  let p = water.grid.xy + vec2<f32>(id.xy) * ts;
""","""  let ts = water.grid.z;
  let half = n / 2u;
  if (id.x < half / 2u && id.y < half) {
    let wide = 6.0 * ts;
    let first = water.grid.xy - f32(half) / 3.0 * wide;
    let at = first + vec2<f32>(f32(2u * id.x), f32(id.y)) * wide;
    // (Waves down to some two texels long, which the reader's filter holds.)
    let pair = vec2<f32>(surface_over(at, 0.5 * wide), surface_over(at + vec2<f32>(wide, 0.0), 0.5 * wide));
    hessian[n * n + id.y * (half / 2u) + id.x] = pack2x16float(pair);
  }
  let p = water.grid.xy + vec2<f32>(id.xy) * ts;
"""),
])
sub('og-render/src/systems/water/waves/mod.rs',[("    no_seabed: wgpu::TextureView,","    pub(super) no_seabed: wgpu::TextureView,")])
sub('og-render/src/systems/water/fields.rs',[
("""        let pass = self
            .caustics""","""        let body = &bodies[caustic_body(bodies, eye).unwrap_or(0)];
        let pass = self
            .caustics"""),
("""            view,
            &gpu,
            caustic_grid""","""            (view, seabed),
            &gpu,
            super::shore::sea_shore(body).filter(|_| held),
            caustic_grid"""),
])
sub('og-render/src/systems/water/caustics.rs',[
("""about the camera, each the drawn surface's Hessian in one word.
/// (16 KB, the downlevel limit of a uniform binding the renderer asks for.)
pub(crate) const CAUSTIC_RES: u32 = 64;
pub(crate) const CAUSTIC_TEXEL: f64 = 0.4;
""","""about the camera, each the drawn surface's Hessian in one word; then
/// the surface's height on a grid of half as many texels an edge, each
/// [`CAUSTIC_WIDE`] of those, two to a word.
pub(crate) const CAUSTIC_RES: u32 = 60;
pub(crate) const CAUSTIC_TEXEL: f64 = 0.4;
const CAUSTIC_WIDE: u32 = 6;
/// Both grids' bytes: the downlevel limit of a uniform binding the renderer
/// asks for.
const CAUSTIC_BYTES: u64 = 16384;
const _: () = assert!(
    (CAUSTIC_RES * CAUSTIC_RES + CAUSTIC_RES * CAUSTIC_RES / 8) as u64 * 4 <= CAUSTIC_BYTES
);
"""),
("            size: u64::from(CAUSTIC_RES * CAUSTIC_RES) * 4,\n","            size: CAUSTIC_BYTES,\n"),
("""/// xz, snapped to whole texels of the absolute world (so the grid does not
/// swim as the camera moves), the texel, the texels along an edge.""","""/// xz, snapped to whole texels of the heights' grid in the absolute world
/// (so neither swims as the camera moves), the texel, the texels along an
/// edge."""),
("""    let first = window::first_cell(camera, CAUSTIC_TEXEL, CAUSTIC_RES);
    let corner = window::corner_from(first, CAUSTIC_TEXEL, origin);""","""    let wide = CAUSTIC_TEXEL * f64::from(CAUSTIC_WIDE);
    let first = window::first_cell(camera, wide, CAUSTIC_RES / CAUSTIC_WIDE);
    let corner = window::corner_from(first, wide, origin);"""),
("""/// with the curvature `grid` drawn this frame, the grid's place and then
/// that place again and a 1.""","""/// with the `grid` drawn this frame, the grid's place and then that place
/// again and a 1; beside it half a sea's significant height, how far its
/// level swings about its rest."""),
("""        rows[2] = place;
    }
""","""        rows[2] = place;
    }
    if let WaterForm::Sea(sea) = &w.form {
        rows[3][2] = 0.5
            * og_env::ocean::SeaSpectrum::of(&sea.state)
                .significant_height()
                .max(0.0);
    }
"""),
("""    grid: [f32; 4],
}
""","""    grid: [f32; 4],
    seabed: [f32; 4],
    extent: [f32; 4],
}
"""),
("""                    buffer(wgpu::BufferBindingType::Storage { read_only: false }),
                ),
            ],""","""                    buffer(wgpu::BufferBindingType::Storage { read_only: false }),
                ),
                entry(
                    4,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],"""),
("SingleBindCache<(wgpu::TextureView, wgpu::Buffer)>","SingleBindCache<(wgpu::TextureView, wgpu::TextureView, wgpu::Buffer)>"),
("""    /// its cascades) and block `waves` into the grid `out` placed at `grid`
    /// ([`caustic_grid`]),""","""    /// its cascades) with the texture of its `seabed` (a placeholder without
    /// a `shore`) and block `waves` into the grid `out` placed at `grid`
    /// ([`caustic_grid`]),"""),
("""        field: &wgpu::TextureView,
        waves: &WavesGpu,
""","""        (field, seabed): (&wgpu::TextureView, &wgpu::TextureView),
        waves: &WavesGpu,
        shore: Option<&super::body::WaterShore>,
"""),
("""            waves: *waves,
            grid,
""","""            waves: *waves,
            grid,
            seabed: shore.map_or([0.0; 4], super::bodies::shore_map),
            extent: shore.map_or([0.0; 4], |s| {
                [s.field.columns as f32, s.field.rows as f32, 0.0, 0.0]
            }),
"""),
("(field.clone(), out.clone())","(field.clone(), seabed.clone(), out.clone())"),
("""                            resource: out.as_entire_binding(),
                        },
""","""                            resource: out.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::TextureView(seabed),
                        },
"""),
("dispatch_workgroups(CAUSTIC_RES / 8, CAUSTIC_RES / 8, 1)","dispatch_workgroups(CAUSTIC_RES.div_ceil(8), CAUSTIC_RES.div_ceil(8), 1)"),
])
f=R+'og-render/src/systems/water/fields.rs'; s=open(f).read()
a=s.index("        let Some((view, gpu)) = caustic_body(bodies, eye)"); b=s.index("        let pass = self\n            .caustics")
s=s[:a]+"""        let Some(i) = caustic_body(bodies, eye) else {
            return;
        };
        let Some((view, gpu)) = self.waves.field(i) else {
            return;
        };
        let seabed = shore_view(&self.shores, &bodies[i]);
"""+s[b:]
s=s.replace("(view, seabed),","(view, seabed.unwrap_or(&self.waves.no_seabed)),").replace("super::shore::sea_shore(body).filter(|_| held),","super::shore::sea_shore(&bodies[i]).filter(|_| seabed.is_some()),")
open(f,'w').write(s)
