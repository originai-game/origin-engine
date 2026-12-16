// 3D particle fluids drawn as a screen-space surface (og-physics'
// og.Fluid3D, fluid3d.rs): the particles, uploaded by the CPU each frame
// as instances, are drawn as sphere imposters twice, once for the nearest
// view depth (a depth test, its own target) and once added up for the
// thickness and colour (each sphere's chord through the pixel, weighted
// by the fluid's optical density). fluid3d_blur.wgsl smooths the depth
// with the narrow-range filter, and the composite, drawn in the main
// pass after the scene is copied, rebuilds the surface from it: normals
// from the smoothed depth, the copied scene seen along the ray refracted
// through its thickness and absorbed per channel (Beer-Lambert), the sun (with its shadows), the image-based
// light and the clustered local lights scattered by its colour, the
// environment reflected by Schlick's Fresnel, and fog. It writes its
// depth, so what is drawn after it sorts against it. No storage buffer,
// no compute. Prepended by frame.wgsl,
// lighting.wgsl and the light tables (clusters.rs).

struct FluidUniform {
  right: vec4<f32>,    // xyz: the camera's right, w: pixels per metre at view depth 1 (perspective) or per metre (orthographic)
  up: vec4<f32>,       // xyz: the camera's up, w: reflectivity
  screen: vec4<f32>,   // w, h, 1/w, 1/h
  look: vec4<f32>,     // x: refraction, y: 1 orthographic, z: optical density per metre of fluid, w: particle radius
};

@group(1) @binding(0) var<uniform> fluid: FluidUniform;
@group(1) @binding(1) var fluid_depth: texture_2d<f32>;   // the smoothed view depth (FAR_DEPTH: none)
@group(1) @binding(2) var fluid_thick: texture_2d<f32>;   // rgb: colour x density, a: optical depth
@group(1) @binding(3) var scene_color: texture_2d<f32>;   // the scene drawn so far
@group(1) @binding(4) var fluid_sampler: sampler;
@group(1) @binding(5) var scene_depth: texture_2d<f32>;   // the prepass's view depth

const NONE: f32 = 1.0e8;

struct SphereOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) corner: vec2<f32>,
  @location(1) center: vec3<f32>,
  @location(2) radius: f32,
  @location(3) color_k: vec4<f32>,
};

@vertex
fn vs_sphere(@builtin(vertex_index) vi: u32, @location(0) center_radius: vec4<f32>, @location(1) color_k: vec4<f32>) -> SphereOut {
  let c = quad_corner(vi) * 2.0 - 1.0;
  let r = center_radius.w;
  let world = center_radius.xyz + (fluid.right.xyz * c.x + fluid.up.xyz * c.y) * r;
  var o: SphereOut;
  o.clip = frame.view_proj * vec4<f32>(world, 1.0);
  o.corner = c;
  o.center = center_radius.xyz;
  o.radius = r;
  o.color_k = color_k;
  return o;
}

fn view_depth(p: vec3<f32>) -> f32 {
  return dot(p - frame.view_pos.xyz, frame.view_forward.xyz);
}

struct DepthOut {
  @location(0) depth: vec4<f32>,
  @builtin(frag_depth) frag: f32,
};

// The nearest point of the spheres: its view depth, tested in depth.
@fragment
fn fs_depth(in: SphereOut) -> DepthOut {
  let rr = dot(in.corner, in.corner);
  let z = sqrt(max(1.0 - rr, 0.0));
  let on_quad = in.center + (fluid.right.xyz * in.corner.x + fluid.up.xyz * in.corner.y) * in.radius;
  let front = on_quad - frame.view_forward.xyz * (in.radius * z);
  let d = view_depth(front);
  let scene = textureLoad(scene_depth, vec2<i32>(in.clip.xy), 0).r;
  if (rr > 1.0 || d > scene) { discard; }
  let c = frame.view_proj * vec4<f32>(front, 1.0);
  var o: DepthOut;
  o.depth = vec4<f32>(d, 1.0, 0.0, 0.0);
  o.frag = clamp(c.z / max(abs(c.w), 1e-6), 0.0, 1.0);
  return o;
}

// Each sphere's chord through the pixel, cut where it passes behind the
// scene, weighted by its optical density (color_k.w: -ln(1 - opacity) per
// metre times the particle's share of the volume), added up.
@fragment
fn fs_thick(in: SphereOut) -> @location(0) vec4<f32> {
  let rr = dot(in.corner, in.corner);
  let z = sqrt(max(1.0 - rr, 0.0));
  let center_depth = view_depth(in.center);
  let front = center_depth - in.radius * z;
  let scene = textureLoad(scene_depth, vec2<i32>(in.clip.xy), 0).r;
  let chord = clamp(scene - front, 0.0, 2.0 * in.radius * z);
  if (rr > 1.0 || chord <= 0.0) { discard; }
  let w = chord * in.color_k.w;
  return vec4<f32>(in.color_k.rgb * w, w);
}

struct FullOut { @builtin(position) pos: vec4<f32> };

@vertex
fn vs_full(@builtin(vertex_index) i: u32) -> FullOut {
  var o: FullOut;
  o.pos = fullscreen_clip(i);
  return o;
}

// The point at pixel `px` (its centre) and view depth `d`, from the eye: a
// few metres long wherever the camera stands. As a world point it is
// rounded at the camera's distance from the frame's zero (half a millimetre
// 5.8 km out), and the surface's tangents, each the difference of two such
// points a pixel apart, were that rounding: the surface drew faceted and
// lost its highlights.
fn from_eye(px: vec2<f32>, d: f32) -> vec3<f32> {
  let uv = px * fluid.screen.zw;
  let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
  let forward = frame.view_forward.xyz;
  if (fluid.look.y > 0.5) {
    // Orthographic: the pixel's point on the near plane (the plane's middle
    // taken from the eye before the pixel's place on it is added), moved
    // along the view to the depth.
    let near = frame.inv_view_proj[0].xyz * ndc.x + frame.inv_view_proj[1].xyz * ndc.y
      + (frame.inv_view_proj[3].xyz - frame.view_pos.xyz);
    return near + forward * (d - dot(near, forward));
  }
  let dir = pixel_ray(ndc);
  return dir * (d / max(dot(dir, forward), 1e-6));
}

// The smoothed depth (negated where only the coverage reached, from the
// surface that reached it) and the coverage (fluid3d_blur.wgsl).
fn smoothed_at(px: vec2<i32>) -> vec2<f32> {
  let size = vec2<i32>(fluid.screen.xy);
  return textureLoad(fluid_depth, clamp(px, vec2<i32>(0), size - vec2<i32>(1)), 0).rg;
}

// The surface's depth at `px`: NONE off it.
fn depth_at(px: vec2<i32>) -> f32 {
  let d = smoothed_at(px).r;
  return select(d, NONE, d < 0.0);
}

// The surface's tangent along `step` (a pixel offset) at the pixel's point
// `rel` from the eye: the two one-sided differences weighted towards the
// side whose depth differs less, so silhouettes keep their own slope. The weight is continuous: where both
// sides differ alike (anywhere the surface is smooth) they count half each,
// and a last-bit difference in depth moves the normal by as little. Taking
// the lesser side outright flipped there between GPUs, and the specular
// drew the flips as stripes over the whole body.
fn tangent(px: vec2<i32>, rel: vec3<f32>, d: f32, step: vec2<i32>) -> vec3<f32> {
  let df = depth_at(px + step);
  let db = depth_at(px - step);
  let pc = vec2<f32>(px) + vec2<f32>(0.5);
  if (df < NONE && db < NONE) {
    let ef = (df - d) * (df - d);
    let eb = (db - d) * (db - d);
    let w = select(0.5, eb / (ef + eb), ef + eb > 0.0);
    let forward = from_eye(pc + vec2<f32>(step), df) - rel;
    let back = rel - from_eye(pc - vec2<f32>(step), db);
    return mix(back, forward, w);
  }
  if (df < NONE) {
    return from_eye(pc + vec2<f32>(step), df) - rel;
  }
  if (db < NONE) {
    return rel - from_eye(pc - vec2<f32>(step), db);
  }
  return from_eye(pc + vec2<f32>(step), d) - rel;
}

// The thickness and colour about pixel `pos` at view depth `d`, through a Gaussian over a particle's drawn radius as
// seen there (screen-space fluid rendering: van der Laan, Green and Sainz, "Screen Space Fluid Rendering with
// Curvature Flow", I3D 2009; Green, "Screen Space Fluid Rendering for Games", GDC 2010, blur the thickness as
// well as the depth). The sum of the spheres' chords is a heap of caps, each falling to nothing at its rim with an
// infinite slope; the refraction's path is read from it, and read per pixel it shifted what is seen through the
// fluid by a different length every few pixels: the edges of anything under it drew as rows of teeth. Taps off the
// fluid count as none, so the column also thins smoothly to the silhouette.
fn thickness_at(pos: vec2<f32>, d: f32) -> vec4<f32> {
  var r = fluid.right.w * fluid.look.w;
  if (fluid.look.y < 0.5) { r /= max(d, 1e-3); }
  r = clamp(r, 1.0, 24.0);
  var sum = textureSampleLevel(fluid_thick, fluid_sampler, pos * fluid.screen.zw, 0.0);
  var wsum = 1.0;
  // Four rings of eight, each turned half a step from the last, out to twice the radius (sigma the radius, the
  // coverage's: fluid3d_blur.wgsl), so the column thins to the smoothed outline, not to the spheres' scallops.
  // A tap whose column the scene cuts short where this pixel's runs on (or the other way about) is left out: a
  // film over a ball took the pool's column around it. Surfaces far behind the fluid cut neither.
  let reach = d + 4.0 * fluid.look.w;
  let cut = textureLoad(scene_depth, vec2<i32>(pos), 0).r < reach;
  for (var k = 0; k < 32; k++) {
    let ring = f32(k / 8);
    let a = (f32(k % 8) + 0.5 * f32(k / 8 % 2)) * (PI / 4.0);
    let dist = 0.5 + 0.5 * ring;
    let at = pos + vec2<f32>(cos(a), sin(a)) * (r * dist);
    let over = textureLoad(scene_depth, clamp(vec2<i32>(at), vec2<i32>(0), vec2<i32>(fluid.screen.xy) - 1), 0).r;
    let w = select(0.0, exp(-0.5 * dist * dist) * dist, (over < reach) == cut);
    sum += textureSampleLevel(fluid_thick, fluid_sampler, at * fluid.screen.zw, 0.0) * w;
    wsum += w;
  }
  return sum / wsum;
}

struct CompositeOut {
  @location(0) color: vec4<f32>,
  @builtin(frag_depth) depth: f32,
};

@fragment
fn fs_composite(in: FullOut) -> CompositeOut {
  let px = vec2<i32>(in.pos.xy);
  // The outline: where the smoothed coverage passes a half, anti-aliased over its pixel-wide slope. Inside it a
  // pixel no sphere drew (a notch between two) stands at the depth of the surface the coverage came from, facing
  // out along the outline. One discard only (Metal miscompiles fragments with several).
  let here = smoothed_at(px);
  let slope = vec2<f32>(
    smoothed_at(px + vec2<i32>(1, 0)).g - smoothed_at(px - vec2<i32>(1, 0)).g,
    smoothed_at(px + vec2<i32>(0, 1)).g - smoothed_at(px - vec2<i32>(0, 1)).g,
  ) * 0.5;
  var edge = saturate((here.g - 0.5) / max(length(slope), 1e-3) + 0.5);
  let filled = here.r < 0.0;
  let d = abs(here.r);
  // The flow shrinks a body no wider than the smoothing away (a lone drop's coverage peaks under a half): where
  // no fluid within two radii is covered past a half, a sphere keeps its own outline.
  if (!filled && d < NONE && edge < 1.0) {
    var reach = fluid.right.w * fluid.look.w;
    if (fluid.look.y < 0.5) { reach /= max(d, 1e-3); }
    var most = 0.0;
    for (var k = 0; k < 8; k++) {
      let a = f32(k) * (PI / 4.0);
      most = max(most, smoothed_at(px + vec2<i32>(round(vec2<f32>(cos(a), sin(a)) * 2.0 * reach))).g);
    }
    edge = max(edge, select(0.0, 1.0, most < 0.5));
  }
  // A notch is filled only in front of the scene (the spheres were cut by it as they drew).
  let hidden = filled && textureLoad(scene_depth, px, 0).r < d;
  if (edge <= 0.0 || here.r >= NONE || hidden) { discard; }
  let rel = from_eye(in.pos.xy, d);
  let p = frame.view_pos.xyz + rel;
  let tx = tangent(px, rel, d, vec2<i32>(1, 0));
  let ty = tangent(px, rel, d, vec2<i32>(0, 1));
  let v = toward_eye(p);
  // A pixel whose neighbours are all at its own point (a lone sphere's
  // rim) has no tangent plane: it faces the eye.
  // This is a front depth surface, not the full-screen triangle's side:
  // screen y runs down, so right cross down reversed faces the camera.
  let nc = cross(ty, tx);
  var n = select(v, nc * inverseSqrt(max(dot(nc, nc), 1e-30)), dot(nc, nc) > 1e-20);
  // Near the outline the surface faces out along it, down the coverage's slope (on screen, y down, and so in the
  // world): wholly in a filled notch, which has no depth of its own to turn, and blending in over the spheres' rims
  // inside it, which still turned away at the spheres' own outline and lit as seams along the notch.
  var toward_outline = select(saturate((0.75 - here.g) * 4.0), 1.0, filled);
  if (dot(slope, slope) <= 1e-12) { toward_outline = 0.0; }
  let out_px = -slope * inverseSqrt(max(dot(slope, slope), 1e-12));
  let n_outline = safe_normalize(fluid.right.xyz * out_px.x - fluid.up.xyz * out_px.y + v * 0.25, v);
  n = safe_normalize(mix(n, n_outline, toward_outline), v);

  let thick = thickness_at(in.pos.xy, d);
  let a = max(thick.a, 1e-5);
  let color = clamp(thick.rgb / a, vec3<f32>(0.0), vec3<f32>(1.0));
  // Beer-Lambert per channel: the colour is the light left after a unit
  // of optical depth, scaled so the channels' mean extinction is the
  // optical depth's. Shallow water stays clear, deep water darkens to its
  // colour, and a white body (foam) absorbs evenly.
  let ext = -log(clamp(color, vec3<f32>(0.02), vec3<f32>(0.98)));
  let mean_ext = (ext.r + ext.g + ext.b) / 3.0;
  let transmit3 = exp(-a * ext / max(mean_ext, 1e-4));
  let transmit = (transmit3.r + transmit3.g + transmit3.b) / 3.0;

  // What lies behind, seen along the ray refracted into the body (water's
  // index) to the far side of its thickness, unless that is in front of
  // the surface.
  let uv = in.pos.xy * fluid.screen.zw;
  let path = min(a / max(fluid.look.z, 1e-4), 2.0);
  // The refraction bends by the surface's slope over a particle's radius as seen there, not by the pixel's own:
  // its path is metres long, so the slope's last pixel-scale ripple (the smoothed spheres' residue) moved what is
  // seen through the fluid by whole pixels from one pixel to the next, and every edge under it tore into steps.
  var reach = fluid.right.w * fluid.look.w;
  if (fluid.look.y < 0.5) { reach /= max(d, 1e-3); }
  let k = i32(clamp(round(reach), 1.0, 16.0));
  let wc = cross(tangent(px, rel, d, vec2<i32>(0, k)), tangent(px, rel, d, vec2<i32>(k, 0)));
  let n_wide = safe_normalize(mix(select(n, wc * inverseSqrt(max(dot(wc, wc), 1e-30)), dot(wc, wc) > 1e-20), n_outline,
    toward_outline), n);
  let into = refract(-v, n_wide, 1.0 / 1.333);
  let exit = frame.view_proj * vec4<f32>(p + into * path * fluid.look.x, 1.0);
  var ruv = uv;
  if (exit.w > 1e-4) {
    ruv = clamp(vec2<f32>(exit.x, -exit.y) / exit.w * 0.5 + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
  }
  let behind = textureLoad(scene_depth, clamp(vec2<i32>(ruv * fluid.screen.xy), vec2<i32>(0), vec2<i32>(fluid.screen.xy) - 1), 0).r;
  if (behind < d) { ruv = uv; }
  let background = unexposed(textureSampleLevel(scene_color, fluid_sampler, ruv, 0.0).rgb);
  let through = background * transmit3;

  // Light scattered by the body: the sun, the image-based light, the local lights.
  var s: Surface;
  s.albedo = color;
  s.metallic = 0.0;
  s.roughness = 0.12;
  s.f0 = vec3<f32>(0.02);
  s.coat = 0.0;
  s.coat_roughness = 0.0;
  s.coat_normal = n;
  let l = safe_normalize(frame.light_dir.xyz, vec3<f32>(0.0, 1.0, 0.0));
  let n_dot_l = max(dot(n, l), 0.0);
  var shadow = 1.0;
  if (frame.light_dir.w > 0.5) { shadow = light_visibility(SUN_LIGHT, p, n, OFF_SURFACE); }
  let sun = StyleSun(brdf(s, n, v, l) * frame.light_color.rgb * shadow, 1.0);
  // The caustics, the local lights and the light around the body, as every
  // lit surface's (surface_shade.wgsl). It reads none of the screen's
  // occlusion or reflections: it lies over the surfaces those were made for.
  let at = ShadeAt(p, n, n, v, in.pos.xy, false, false, false);
  let lit = surface_shade(s, at, sun, n_dot_l * shadow, vec3<f32>(0.0), 1.0, 1.0);
  var out = through + (lit.direct + lit.diffuse) * (1.0 - transmit);

  // What the surface reflects of the light around it (the split sum at
  // water's reflectance) in place of what it lets through (Schlick).
  // Smoothing bends the silhouette towards the sky even where the
  // accumulated fluid column tends to zero. Over one particle diameter,
  // fade both reflected energy and its extinction of the background;
  // a vanishing column must not leave a fully reflective shell.
  let coverage = smoothstep(0.0, 2.0 * fluid.look.w, path);
  let n_dot_v = saturate(dot(n, v));
  let fresnel = clamp((0.02 + 0.98 * pow(1.0 - n_dot_v, 5.0)) * fluid.up.w, 0.0, 1.0) * coverage;
  out = out * (1.0 - fresnel) + lit.specular * fluid.up.w * coverage;
  let h = safe_normalize(l + v, n);
  out += frame.light_color.rgb * pow(max(dot(n, h), 0.0), 200.0) * 2.0 * fresnel * fluid.up.w * shadow
    * f32(n_dot_l > 0.0) * sun_cloud_restore(p);

  let c = frame.view_proj * vec4<f32>(p, 1.0);
  var o: CompositeOut;
  let behind_here = textureSampleLevel(scene_color, fluid_sampler, in.pos.xy * fluid.screen.zw, 0.0).rgb;
  o.color = finite_half(vec4<f32>(mix(behind_here, apply_fog(out, p), edge), 1.0));
  o.depth = clamp(c.z / max(abs(c.w), 1e-6), 0.0, 1.0);
  if (frame.light_color.w > 0.5) { o.color = debug_unsupported(in.pos.xy); }
  return o;
}
