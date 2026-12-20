// The foam field's sources' raster (foam/sources.rs): once a frame the bodies the field steps over that the sea's waves
// do not make, drawn from above into each level's window (one square of the atlas a level, its texels the level's): a
// river's ribbon and a lake's outline (rg the current, m/s in the frame's xz; b its white water: the flow map's
// whiteness and where the current runs faster than its depth's waves, a Froude number past 0.8; a 1 over the body),
// then each fall's impact added over them (b its white water, rg the pool's outflow spreading from it). The field's
// step reads it (water_foam_step.wgsl). Prepended by the library.

struct FoamSlot {
  // The body's world from its mesh (frame coordinates).
  model: mat4x4<f32>,
  // xy: the frame xz of the level's window's corner (its first texel's), z: its edge (m), w unused.
  window: vec4<f32>,
  // x: a river's fastest current (m/s), y: its deepest (m), z: 1 with its flow map, w unused.
  flow: vec4<f32>,
};

@group(0) @binding(0) var<uniform> slot: FoamSlot;
// A river's flow over its ribbon's uv (water_surface.wgsl river_at): rg its signed velocity over its fastest,
// b its whiteness, a its depth over its deepest; read with textureLoad.
@group(0) @binding(1) var flow_map: texture_2d<f32>;

// Frame point `xz` in the level's window, as clip space (the window's first row at the top).
fn foam_window_clip(xz: vec2<f32>) -> vec4<f32> {
  let t = (xz - slot.window.xy) / slot.window.z;
  return vec4<f32>(t.x * 2.0 - 1.0, 1.0 - t.y * 2.0, 0.5, 1.0);
}

struct FoamBodyOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) uv: vec2<f32>,
  @location(1) height: f32,
};

// Max blending (y, -y) gives the highest and negated lowest source, in either draw order.
@fragment
fn fs_body_bounds(in: FoamBodyOut) -> @location(0) vec2<f32> {
  return vec2<f32>(in.height, -in.height);
}

@vertex
fn vs_body(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>) -> FoamBodyOut {
  let world = slot.model * vec4<f32>(position, 1.0);
  return FoamBodyOut(foam_window_clip(world.xz), uv, world.y);
}

// The flow map bilinear at `uv`.
fn foam_flow_at(uv: vec2<f32>) -> vec4<f32> {
  let size = vec2<i32>(textureDimensions(flow_map));
  let top = max(size - 1, vec2<i32>(0));
  let g = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)) * vec2<f32>(top);
  let i = min(vec2<i32>(floor(g)), top);
  let j = min(i + 1, top);
  let f = g - vec2<f32>(i);
  let a = textureLoad(flow_map, i, 0);
  let b = textureLoad(flow_map, vec2<i32>(j.x, i.y), 0);
  let c = textureLoad(flow_map, vec2<i32>(i.x, j.y), 0);
  let d = textureLoad(flow_map, j, 0);
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

@fragment
fn fs_body(in: FoamBodyOut) -> @location(0) vec4<f32> {
  if (slot.flow.z < 0.5) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
  let r = foam_flow_at(in.uv);
  let v = r.xy * slot.flow.x;
  return vec4<f32>(v, river_white(v, r.w * slot.flow.y, r.z), 1.0);
}

struct FoamImpactOut {
  @builtin(position) clip: vec4<f32>,
  // Where the pixel lies from the impact's centre (m).
  @location(0) offset: vec2<f32>,
  // x: the impact's radius (m), y: its strength (0..1), z: its outflow's speed (m/s), w: the foot's height.
  @location(1) shape: vec4<f32>,
};

// An impact (`a`: its centre in the frame's xz, its radius, its strength; `b.x`: its outflow's speed) as a square
// thrice its radius about it (quad_corner's six corners).
@vertex
fn vs_impact(@builtin(vertex_index) i: u32, @location(0) a: vec4<f32>, @location(1) b: vec4<f32>) -> FoamImpactOut {
  let reach = 3.0 * a.z;
  let c = (quad_corner(i) * 2.0 - 1.0) * reach;
  return FoamImpactOut(foam_window_clip(a.xy + c), c, vec4<f32>(a.zw, b.xy));
}

// Sum discharge per area over the same tenth of a second as the pressure
// pass. Rock hits make airborne spray only, never a source on the river.
@vertex
fn vs_contact(@builtin(vertex_index) i: u32, @location(0) hit: vec4f, @location(1) incoming: vec4f) -> FoamImpactOut {
  if (incoming.w <= 0.0 || hit.w >= 0.1) {
    return FoamImpactOut(vec4f(2,2,2,1), vec2f(0), vec4f(0));
  }
  let radius = 0.45;
  let c = (quad_corner(i) * 2.0 - 1.0) * (3.0 * radius);
  let discharge = incoming.w / (PI * radius * radius * 0.1);
  let white = discharge * smoothstep(1.0, 9.0, -incoming.y);
  return FoamImpactOut(foam_window_clip(hit.xz + c), c, vec4f(radius, white, discharge, hit.y));
}

// The plunge's white water over the impact, and the pool's outflow: rising across the impact, then spreading thinner
// as one over the distance (a radial current's continuity), gone by thrice the radius. Added over the bodies.
@fragment
fn fs_impact(in: FoamImpactOut) -> @location(0) vec4<f32> {
  let d = length(in.offset);
  let r = d / max(in.shape.x, 1e-3);
  let white = in.shape.y * (1.0 - smoothstep(0.5, 1.3, r));
  let speed = in.shape.z * smoothstep(0.0, 0.7, r) * min(1.0, 1.0 / max(r, 1e-3)) * (1.0 - smoothstep(2.2, 3.0, r));
  return vec4<f32>(in.offset / max(d, 1e-4) * speed, white, 0.0);
}

@fragment
fn fs_impact_bounds(in: FoamImpactOut) -> @location(0) vec2<f32> {
  if (length(in.offset) >= 3.0 * in.shape.x) { discard; }
  return vec2<f32>(in.shape.w, -in.shape.w);
}
