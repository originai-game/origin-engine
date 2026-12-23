// The puffs' optical depth towards the sun as the frame's shaders read it
// (particles/puff_depth.rs, frame.wgsl `puff_depth`): what the two draws
// from the sun left in render targets, packed two half floats to a texel
// into the layers of `cloud_shadow_map` past the clouds'. Each kind of value
// has a quarter of a layer: the depths the puffs over a texel begin and end
// at, then the optical depth down to each of eight planes between them.

// x: 1 - where they begin, y: where they end (of the box's depth; 0: none).
@group(0) @binding(0) var span: texture_2d<f32>;
@group(0) @binding(1) var near_planes: texture_2d<f32>;
@group(0) @binding(2) var far_planes: texture_2d<f32>;
@group(0) @binding(3) var packed: texture_storage_2d_array<r32float, write>;

const SIDE: vec2<u32> = vec2<u32>(256u);
const LAYER: u32 = 3u;

// The larger value goes to the high half: a texel whose high half is zero
// and whose low half is not is a denormal, which a device may flush.
fn put(at: vec2<u32>, k: u32, low: f32, high: f32) {
  let quarter = vec2<u32>(k & 1u, (k >> 1u) & 1u) * SIDE;
  textureStore(packed, at + quarter, LAYER + (k >> 2u), vec4<f32>(bitcast<f32>(pack2x16float(vec2<f32>(low, high))), 0.0, 0.0, 1.0));
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
  let s = textureLoad(span, id.xy, 0).rg;
  let a = textureLoad(near_planes, id.xy, 0);
  let b = textureLoad(far_planes, id.xy, 0);
  put(id.xy, 0u, select(0.0, 1.0 - s.x, s.y > 0.0), s.y);
  put(id.xy, 1u, a.x, a.y);
  put(id.xy, 2u, a.z, a.w);
  put(id.xy, 3u, b.x, b.y);
  put(id.xy, 4u, b.z, b.w);
}
