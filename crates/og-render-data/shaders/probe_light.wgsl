// The irradiance field gathered once a 2 x 2 pixels of the prepass
// (post/probe_light.rs), for the lit passes to read instead of weighing the
// probes at every fragment (screen_ao.wgsl `screen_probes`). A field's light
// changes over its probes' spacing, far wider than two pixels, and its
// harmonics are linear in the direction, so a fragment still evaluates them
// along its own normal and reflected ray.
//
// A texel takes one of its four pixels' surfaces, by turns over the texels
// the nearest and the farthest: a needle a pixel wide has a texel of its own
// and so has what stands behind it, and a fragment finds its surface among
// the four texels round it.
//
// Each texel is gathered twice: for the prepass's normal and for its
// reverse, which a leaf lit through and a surface facing the other way
// beside it read. Both go into two layers of the AO's array, each layer
// four tiles of half the frame's size:
//   layer 2: front r, front g / front b, back r
//   layer 3: back g, back b / (the front's weight, the back's, the view
//            depth, how far in depth the texel stands for), (oct normal)
// The light is held in the frame's exposure (a night's is under a half
// float's range). Prepended by fxpost_uniform.wgsl, line_geometry.wgsl,
// gi_common.wgsl and gi_sample.wgsl.

@group(0) @binding(0) var<uniform> fxp: FxPost;
@group(0) @binding(1) var tex_depth: texture_2d<f32>;
@group(0) @binding(2) var tex_gbuffer: texture_2d<f32>;
@group(0) @binding(3) var<storage, read> probe_data: ProbeWords;
@group(0) @binding(4) var gi_moments: texture_2d_array<f32>;
@group(0) @binding(5) var moments_sampler: sampler;
@group(0) @binding(6) var out_front: texture_storage_2d<rgba16float, write>;
@group(0) @binding(7) var out_back: texture_storage_2d<rgba16float, write>;

// The share of the probes' spacing a texel's light stands for in depth.
const PROBE_LIGHT_REACH: f32 = 0.25;

fn gi_moment_read(uv: vec2<f32>, layer: u32) -> vec2<f32> {
  return textureSampleLevel(gi_moments, moments_sampler, uv, layer, 0.0).rg;
}

fn held(c: vec4<f32>) -> vec4<f32> {
  return finite_half(c * fxp.exposure.x);
}

@compute @workgroup_size(8, 8)
fn cs_probe_light(@builtin(global_invocation_id) id: vec3<u32>) {
  let half = vec2<i32>(textureDimensions(out_front)) / 2;
  let q = vec2<i32>(id.xy);
  if (any(q >= half)) { return; }
  let right = vec2<i32>(half.x, 0);
  let down = vec2<i32>(0, half.y);
  let last = vec2<i32>(textureDimensions(tex_depth)) - 1;
  let nearest = ((q.x ^ q.y) & 1) == 0;
  var px = q * 2;
  var d = -1.0;
  for (var i = 0; i < 4; i++) {
    let at = min(q * 2 + vec2<i32>(i & 1, i >> 1u), last);
    let z = textureLoad(tex_depth, at, 0).r;
    if (z >= fxp.cam.x * 0.999) { continue; }
    if (d < 0.0 || (z < d) == nearest) {
      d = z;
      px = at;
    }
  }
  if (d < 0.0) {
    // No surface: a depth no fragment is near.
    textureStore(out_back, q + down, vec4<f32>(0.0, 0.0, -1.0, 0.0));
    textureStore(out_back, q + down + right, vec4<f32>(0.0));
    return;
  }
  let packed = textureLoad(tex_gbuffer, px, 0).xy;
  let n = oct_decode(packed);
  let uv = (vec2<f32>(px) + 0.5) * fxp.screen.zw;
  let to_world = transpose(mat3x3<f32>(fxp.view[0].xyz, fxp.view[1].xyz, fxp.view[2].xyz));
  let p = to_world * (view_point(fxp.inv_proj, uv, d) - fxp.view[3].xyz);
  let axis = to_world * vec3<f32>(0.0, 0.0, 1.0);
  let v = select(safe_normalize(-(to_world * fxp.view[3].xyz) - p, axis), axis, fxp.cam.y > 0.5);
  let front = gi_gather(p, n, v, true);
  let back = gi_gather(p, -n, -v, true);
  // Past every entry the light is the sky's, the same all round.
  var reach = d;
  let entries = min(u32(probe_data.v[GI_HEADER_AT].x), GI_ENTRIES);
  let regions = u32(probe_data.v[GI_HEADER_AT + 1u].x);
  for (var c = 0u; c < entries; c++) {
    let e = gi_entry(c, c < regions, p, n, v);
    if (e.edge > 0.0) {
      reach = e.r0.w * PROBE_LIGHT_REACH;
      break;
    }
  }
  textureStore(out_front, q, held(front.r));
  textureStore(out_front, q + right, held(front.g));
  textureStore(out_front, q + down, held(front.b));
  textureStore(out_front, q + down + right, held(back.r));
  textureStore(out_back, q, held(back.g));
  textureStore(out_back, q + right, held(back.b));
  textureStore(out_back, q + down, vec4<f32>(front.w, back.w, d, reach));
  textureStore(out_back, q + down + right, vec4<f32>(packed, 0.0, 0.0));
}
