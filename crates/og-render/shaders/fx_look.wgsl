// Effects' looks (og_render_data::FxLook, fx_look.rs): what a particle's,
// a strip's or an effect mesh's colour means and how it covers what lies
// behind it, for every effect module after effect.wgsl. A look reaches the
// shaders as four numbers (`FxLook::gpu`): x its kind, then its parameters.
//
// The ordered looks (emissive, medium, surface) are premultiplied: a
// fragment sends the light `over.rgb * over.a + emit` to the eye and hides
// `over.a` of what lies behind it (`fx_target`, blended One /
// OneMinusSrcAlpha). On the main camera they composite in depth order with
// every blended surface (oit.wgsl `oit_*_fx`), which keeps what an effect
// covers apart from the light it adds. Multiply and subtract are
// order-free and go over the composite; a distortion bends the image last.

const FX_EMISSIVE: u32 = 0u;
const FX_MEDIUM: u32 = 1u;
const FX_SURFACE: u32 = 2u;
const FX_DISTORT: u32 = 3u;
const FX_MULTIPLY: u32 = 4u;
const FX_SUBTRACT: u32 = 5u;

fn fx_kind(look: vec4<f32>) -> u32 {
  return u32(look.x + 0.5);
}

// An effect's fragment as its look draws it: `over` the straight colour
// of what it shows by its coverage and `over.a` the share of what lies
// behind that it hides; `emit` the light it adds (premultiplied). A glow
// covers nothing and is all `emit`; a medium or a surface is all `over`.
struct FxOut {
  over: vec4<f32>,
  emit: vec3<f32>,
};

// What an emissive look's light is scaled by for its exposure weight `w`
// (HDRP's): 1 at 1 (exposed with the scene), towards the inverse of the
// frame's exposure (frame.wgsl `exposed`: the one the frame before was
// shown with) at 0, where its colour reaches the screen as authored.
fn fx_exposure_scale(w: f32) -> f32 {
  return mix(frame.exposure.y, 1.0, clamp(w, 0.0, 1.0));
}

// An emissive look's fragment of straight colour `c` (c.a its coverage):
// its colour as light, and `look.y` (its opacity) of its coverage hiding
// what lies behind.
fn fx_emissive(c: vec4<f32>, look: vec4<f32>) -> FxOut {
  let a = clamp(c.a, 0.0, 1.0);
  return FxOut(vec4<f32>(0.0, 0.0, 0.0, a * clamp(look.y, 0.0, 1.0)), max(c.rgb, vec3<f32>(0.0)) * a * fx_exposure_scale(look.z));
}

// A fragment that covers: its lit (or own) straight colour `rgb` at
// coverage `a`.
fn fx_covering(rgb: vec3<f32>, a: f32) -> FxOut {
  return FxOut(vec4<f32>(rgb, clamp(a, 0.0, 1.0)), vec3<f32>(0.0));
}

// The air and the fog between the eye and `world` (pixel `frag`): the
// light they scatter in (`light`) and what they let through (`through`,
// per channel). The physical sky's air (aerial.wgsl), then the integrated
// froxel grid when active (`frame.vol_froxel.x > 0`), else the analytic
// fog (media.wgsl `apply_fog_over`, term for term).
struct FxAir {
  light: vec3<f32>,
  through: vec3<f32>,
};

fn fx_air(world: vec3<f32>, frag: vec2<f32>) -> FxAir {
  let air = air_to(world);
  if (frame.vol_froxel.x > 0.0) {
    let d = max(dot(world - frame.view_pos.xyz, frame.view_forward.xyz), 0.0);
    let f = sqrt(d / frame.vol_froxel.x);
    let slices = frame.vol_froxel.y;
    let uv = clamp(frag * frame.vol_froxel.zw, vec2<f32>(0.0), vec2<f32>(1.0));
    let z = clamp(f - 0.5 / slices, 0.5 / slices, 1.0 - 0.5 / slices);
    let s = textureSampleLevel(fx_froxel, ibl_sampler, vec3<f32>(uv, z), 0.0);
    let vol = mix(vec4<f32>(0.0, 0.0, 0.0, 1.0), s, clamp(f * slices, 0.0, 1.0));
    return FxAir(air.rgb * vol.a + vol.rgb, vec3<f32>(air.a * vol.a));
  }
  if (frame.fog_color.w > 1.5) {
    let w = underwater_path(world);
    return FxAir(air.rgb * w.through + w.light, air.a * w.through);
  }
  if (frame.fog_color.w > 0.5) {
    let f = fog_amount(world);
    return FxAir(air.rgb * (1.0 - f.a) + f.rgb * f.a, vec3<f32>(air.a * (1.0 - f.a)));
  }
  return FxAir(air.rgb, vec3<f32>(air.a));
}

// `o` seen through the air and the fog, as the frame holds it: what it
// covers takes their light and is dimmed, the light it adds is dimmed
// only; a multiply or subtract fades out (towards changing nothing) as
// they hide it. Its light in the frame's exposure (frame.wgsl `exposed`);
// a multiply's colour is a factor and a distortion's the image's own,
// exposed already.
fn fx_aired(o: FxOut, kind: u32, world: vec3<f32>, frag: vec2<f32>) -> FxOut {
  if (kind == FX_DISTORT) { return o; }
  let air = fx_air(world, frag);
  if (kind == FX_MULTIPLY || kind == FX_SUBTRACT) {
    let keep = dot(air.through, vec3<f32>(1.0 / 3.0));
    let rgb = select(o.over.rgb, exposed(o.over.rgb), kind == FX_SUBTRACT);
    return FxOut(vec4<f32>(rgb, o.over.a * keep), o.emit);
  }
  return FxOut(vec4<f32>(exposed(o.over.rgb * air.through + air.light), o.over.a), exposed(o.emit * air.through));
}

// What the fragment writes over the image with its look's blend
// (particles/blend.rs): premultiplied light and alpha for the ordered
// looks, a subtraction and a distortion; for a multiply its colour mixed
// towards white as its coverage falls (the blend multiplies by it).
fn fx_target(o: FxOut, kind: u32) -> vec4<f32> {
  let a = clamp(o.over.a, 0.0, 1.0);
  if (kind == FX_MULTIPLY) { return vec4<f32>(mix(vec3<f32>(1.0), o.over.rgb, a), a); }
  return vec4<f32>(o.over.rgb * a + o.emit, a);
}

// Its mark in the reactive target (oit.wgsl `reactive_of`'s numbers): the
// share it covers (r) and the light it adds or takes away (g).
fn fx_reactive(o: FxOut, kind: u32) -> vec4<f32> {
  let a = clamp(o.over.a, 0.0, 1.0);
  let luma = vec3<f32>(0.2126, 0.7152, 0.0722);
  if (kind == FX_MULTIPLY) {
    return vec4<f32>(a * (1.0 - clamp(min(o.over.r, min(o.over.g, o.over.b)), 0.0, 1.0)), 0.0, 0.0, 0.0);
  }
  if (kind == FX_SUBTRACT) {
    return vec4<f32>(0.0, dot(max(o.over.rgb, vec3<f32>(0.0)), luma) * a, 0.0, 0.0);
  }
  return vec4<f32>(a, dot(max(o.emit, vec3<f32>(0.0)), luma), 0.0, 0.0);
}

fn fx_marked(o: FxOut, kind: u32) -> Marked {
  return Marked(fx_target(o, kind), fx_reactive(o, kind));
}
