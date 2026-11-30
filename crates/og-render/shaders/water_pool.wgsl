// A plunge pool's foam (water_pool.rs): per fall a square of the river's surface around where its jet lands, a layer
// of the state each. The jet drives a radial wall current out from its impact that the channel turns downstream over
// the pool; the foam is carried on it (semi-Lagrangian, Stam 1999), made where the jet strikes and decaying as its
// bubbles rise and burst. Picture only: nothing reads it back.

struct Pool {
  // xy: the square's centre (the surface's frame xz), z: its half side (m), w: the step (s; 0 calms it)
  at: vec4<f32>,
  // xy: the channel's heading below the pool, z: the jet's half width where it lands (m), w: its impact speed (m/s)
  jet: vec4<f32>,
  // x: the wall current's speed at the jet's edge (m/s), y: the channel's speed (m/s), z: the radius over which the
  // channel takes the current (m), w: the foam's half-life (s)
  flow: vec4<f32>,
};

struct Params {
  pools: array<Pool, 8>,
  // x: the water's clock (s, folded), the eddies' drift
  clock: vec4<f32>,
};

@group(0) @binding(0) var<uniform> params: Params;
// Per texel: (foam, how freshly aerated it is, 0, 0).
@group(0) @binding(1) var state_in: texture_2d_array<f32>;
@group(0) @binding(2) var state_out: texture_storage_2d_array<rgba16float, write>;

const SIDE: i32 = 128;

// The state at texel coordinate `g` (continuous), bilinear; none off the square.
fn state_at(g: vec2<f32>, layer: i32) -> vec2<f32> {
  let b = floor(g - 0.5);
  let f = g - 0.5 - b;
  let i = vec2<i32>(b);
  var s = vec2<f32>(0.0);
  for (var k = 0; k < 4; k++) {
    let o = vec2<i32>(k & 1, k >> 1);
    let c = i + o;
    let w = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
    if (all(c >= vec2<i32>(0)) && all(c < vec2<i32>(SIDE))) {
      s += textureLoad(state_in, c, layer, 0).xy * w;
    }
  }
  return s;
}

// The pool's current at `p` (m from the square's centre, the surface's frame): out from under the jet, slowing as it
// spreads (a radial wall jet's speed falls about as 1/r: Poreh, Tsuei & Cermak 1967), the channel's own heading taking
// it over the pool's radius, and an eddy of the same order stirring it so the foam tears into streaks and lumps.
fn current(pool: Pool, p: vec2<f32>, t: f32) -> vec2<f32> {
  let r = length(p);
  let edge = max(pool.jet.z, 0.25);
  let out = p / max(r, 1e-3) * pool.flow.x * min(edge / max(r, 1e-3), 1.0) * smoothstep(0.0, edge * 0.5, r);
  let down = pool.jet.xy * pool.flow.y;
  let taken = smoothstep(0.0, pool.flow.z, r + dot(p, pool.jet.xy));
  // The eddies: the perpendicular gradient of a noise (divergence free), drifting with the water.
  let q = (p - down * t) * 0.6;
  let e = 0.05;
  let nx = value_noise2(q + vec2<f32>(e, 0.0), 5) - value_noise2(q - vec2<f32>(e, 0.0), 5);
  let ny = value_noise2(q + vec2<f32>(0.0, e), 5) - value_noise2(q - vec2<f32>(0.0, e), 5);
  let eddy = vec2<f32>(ny, -nx) / (2.0 * e) * 0.35 * pool.flow.x;
  return mix(out, down, taken) + eddy;
}

@compute @workgroup_size(8, 8, 1)
fn advect(@builtin(global_invocation_id) id: vec3<u32>) {
  if (id.x >= u32(SIDE) || id.y >= u32(SIDE)) { return; }
  let layer = i32(id.z);
  let pool = params.pools[layer];
  let dt = pool.at.w;
  let cell = 2.0 * pool.at.z / f32(SIDE);
  let g = vec2<f32>(id.xy) + 0.5;
  let p = (g / f32(SIDE) - 0.5) * 2.0 * pool.at.z;
  if (dt <= 0.0) {
    textureStore(state_out, vec2<i32>(id.xy), layer, vec4<f32>(0.0));
    return;
  }
  // Back along the current over the step.
  let back = p - current(pool, p, params.clock.x + f32(id.z) * 7.3) * dt;
  var s = state_at(back / cell + f32(SIDE) * 0.5, layer);
  // The jet whitens the water it strikes and a ring about it where its air boils back up (Chanson, *Air Bubble
  // Entrainment in Free-Surface Turbulent Shear Flows*, 1997, ch. 6: the plunge point's bubble plume), more the faster
  // it strikes.
  let r = length(p);
  let edge = max(pool.jet.z, 0.25);
  let ring = exp(-pow((r - edge * 1.3) / (edge * 0.35 + 0.1), 2.0));
  let core = 1.0 - smoothstep(edge * 0.6, edge * 1.1, r);
  let made = clamp(pool.jet.w / 6.0, 0.2, 1.2) * max(ring * 0.7, core);
  let keep = exp2(-dt / max(pool.flow.w, 1e-3));
  // Made so that, held still, it settles at the made share, integrated exactly over the step (decay and making
  // together relax it toward `made` by 1 - keep), so a long settling step lands where many short ones do: only the
  // struck water closes white; the rest is the lace the current carries off.
  let foam = min(s.x * keep + made * (1.0 - keep), 1.5);
  let fresh = max(s.y * exp2(-dt / 0.35), min(made, 1.0));
  // Nothing is carried in from past the square's edge.
  let rim = smoothstep(0.0, 0.08, 0.5 - max(abs(g.x / f32(SIDE) - 0.5), abs(g.y / f32(SIDE) - 0.5)));
  textureStore(state_out, vec2<i32>(id.xy), layer, vec4<f32>(foam * rim, fresh * rim, 0.0, 0.0));
}
