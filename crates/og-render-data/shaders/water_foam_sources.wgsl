// The foam field's sources' raster (foam/sources.rs): once a frame the bodies the field steps over that the sea's waves
// do not make, drawn from above into each level's window (one square of the atlas a level, its texels the level's): a
// river's ribbon and a lake's outline (rg the current, m/s in the frame's xz; b its white water: the flow map's
// whiteness and where the current runs faster than its depth's waves, a Froude number past 0.8; a 1 + river depth),
// then each fall's impact added over them (b its white water, rg the pool's outflow spreading from it). The field's
// step reads it (water_foam_step.wgsl). Prepended by the library.

struct FoamSlot {
  // The body's world from its mesh (frame coordinates).
  model: mat4x4<f32>,
  // xy: the frame xz of the level's window's corner (its first texel's), z: its edge (m), w: the sea's level (m; far
  // under everything where there is none), for the impacts.
  window: vec4<f32>,
  // x: a river's fastest current (m/s), y: its deepest (m), z: 1 with its flow map, w unused.
  // For the impacts and the contacts, x: the level's texel (m).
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
  let depth = r.w * slot.flow.y;
  return vec4<f32>(v, river_white(v, depth, r.z), 1.0 + depth);
}

struct FoamImpactOut {
  @builtin(position) clip: vec4<f32>,
  // Where the pixel lies from the impact's centre (m).
  @location(0) offset: vec2<f32>,
  // x: the impact's radius (m), y: its strength (0..1), z: its outflow's speed (m/s), w: the foot's height.
  @location(1) shape: vec4<f32>,
  // How far over or under its foot the water it lands in may stand (m).
  @location(2) @interpolate(flat, either) within: f32,
  // The line it lands along, from its centre to its left end (m).
  @location(3) @interpolate(flat, either) line: vec2<f32>,
};

// An impact (`a`: its centre in the frame's xz, its radius, its strength; `b`: its outflow's speed, its foot's height
// and how far from that its water may stand) as a square thrice its radius about it (quad_corner's six corners).
@vertex
fn vs_impact(@builtin(vertex_index) i: u32, @location(0) a: vec4<f32>, @location(1) b: vec4<f32>, @location(2) line: vec2<f32>) -> FoamImpactOut {
  let reach = 3.0 * a.z;
  let c = (quad_corner(i) * 2.0 - 1.0) * reach;
  return FoamImpactOut(foam_window_clip(a.xy + c), c, vec4<f32>(a.zw, b.xy), b.z, line);
}

// The highest and the negated lowest water of the bodies in the texel at `clip` (fs_body_bounds): binding 1 is that
// raster here, not a river's flow map.
fn receiver_bounds(clip: vec4f) -> vec2f {
  return textureLoad(flow_map, vec2i(clip.xy), 0).xy;
}

struct ContactOut {
  @builtin(position) clip: vec4f,
  @location(0) offset: vec3f,
  @location(1) impulse: vec4f,
};

// Bilinear particle-to-grid transfer. These are integrals, not rates: volume,
// horizontal momentum and kinetic energy per density per unit plan area.
@vertex
fn vs_contact(@builtin(vertex_index) i: u32, @location(0) hit: vec4f, @location(1) incoming: vec4f) -> ContactOut {
  // Unused entries are zero. The raster drains the queue, regardless of age.
  if (incoming.w <= 0.0) {
    return ContactOut(vec4f(2,2,2,1), vec3f(0), vec4f(0));
  }
  let cell = slot.flow.x;
  let c = quad_corner(i) * 2.0 - 1.0;
  let dh = incoming.w / (cell * cell);
  let impulse = dh * vec4f(1.0, incoming.xz, 0.5 * dot(incoming.xyz, incoming.xyz));
  return ContactOut(foam_window_clip(hit.xz + c * cell), vec3f(c, hit.y), impulse);
}

@fragment
fn fs_contact(in: ContactOut) -> @location(0) vec4f {
  let bounds = receiver_bounds(in.clip);
  if (any(abs(bounds - vec2f(in.offset.z, -in.offset.z)) > vec2f(0.1))) { discard; }
  let weight = max(vec2f(1) - abs(in.offset.xy), vec2f(0));
  return in.impulse * (weight.x * weight.y);
}

// The plunge's white water over the impact, and the pool's outflow: rising across the impact, then spreading thinner
// as one over the distance (a radial current's continuity), gone by thrice the radius. Added over the bodies, and only
// over the water it lands in: a solved pool stands over or under its course, and the reach it fell from, which its
// radius reaches back over, stands higher still.
@fragment
fn fs_impact(in: FoamImpactOut) -> @location(0) vec4<f32> {
  let bounds = receiver_bounds(in.clip);
  let water = select(vec2f(slot.window.w, -slot.window.w), bounds, bounds.x + bounds.y >= 0.0);
  if (any(abs(water - vec2f(in.shape.w, -in.shape.w)) > vec2f(in.within))) { discard; }
  let d = length(in.offset);
  let r = d / max(in.shape.x, 1e-3);
  // Whitest along the line it lands on, as far off it as its plume reaches past its ends.
  let t = clamp(dot(in.offset, in.line) / max(dot(in.line, in.line), 1e-6), -1.0, 1.0);
  let lands = 1.0 - smoothstep(0.0, max(1.6 * (in.shape.x - length(in.line)), 0.1), length(in.offset - in.line * t));
  let white = in.shape.y * (1.0 - smoothstep(0.5, 1.3, r)) + (1.0 - in.shape.y) * in.shape.y * lands * lands;
  let speed = in.shape.z * smoothstep(0.0, 0.7, r) * min(1.0, 1.0 / max(r, 1e-3)) * (1.0 - smoothstep(2.2, 3.0, r));
  return vec4<f32>(in.offset / max(d, 1e-4) * speed, white, 0.0);
}
