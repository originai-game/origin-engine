// The main camera's lit pass over the prepass's own depth (single-sampled,
// scatter.rs EQUAL_KIND past IMPOSTOR_KIND): the prepass found each pixel's
// surface (its view depth in `imp_view_depth`), so the lit stage takes it
// instead of searching the frames again, and writes no depth.
@group(2) @binding(5) var imp_view_depth: texture_storage_2d<rg32float, read>;

// Before the atlas march: even the nearest surface imp_owned accepts
// cannot win against a closer foreground pixel. Project the transformed
// shell on the view axis (also valid for shear), including this pixel's sway.
@fragment
fn fs_impostor_behind_prepass(in: ImpostorOut) -> ImpostorPrepass {
  imp_set_level(in.uv01.xy);
  let axis = frame.view_forward.xyz;
  let axes = imp_inverse_transpose(mat3x3f(in.m0, in.m1, in.m2));
  let reach = length(transpose(axes) * axis) * scatter.impostor.w * IMP_SHELL;
  let centre = in.centre + (in.world - in.rest);
  let near = dot(centre - frame.view_pos.xyz, axis) - reach;
  let depth = textureLoad(imp_view_depth, vec2i(in.clip.xy)).x;
  return imp_prepass(in, !is_sky_depth(depth) && depth + 0.01 < near);
}

// The card's colour where the prepass kept the surface it stands for: that
// point rebuilt from the view depth along the line the prepass found it on
// (imp_ray, which leaves the eye's ray where the eye stands under the
// card), and the pixel kept where the card owns it (imp_owned, which the
// prepass asked of the same point; another surface won the prepass there
// otherwise). The
// prepass's dither (imp_cut) already chose the covered share: dithering
// again here, on coverage rebuilt a little apart, would hole what it kept.
@fragment
fn fs_impostor_kept(in: ImpostorOut) -> @location(0) vec4<f32> {
  imp_set_level(in.uv01.xy);
  let t = textureLoad(imp_view_depth, vec2<i32>(in.clip.xy)).r;
  let dir = -normalize(imp_ray(in).along);
  let along = dot(in.world - frame.view_pos.xyz, frame.view_forward.xyz);
  let world = in.world + dir * (t - along) / max(dot(dir, frame.view_forward.xyz), 1e-4);
  let own = imp_owned(in, world, IMP_KEPT_GIVE);
  if (is_sky_depth(t) || !own.owned || dither_cut(in.fade, in.clip.xy, frame.drawn.w)) {
    discard;
  }
  // The prepass cut the fallen leaves; this pass draws only what it kept.
  let surface = imp_surface_of(in, own.c, world);
  return imp_shade(in, imp_leaf_surface(surface, imp_leaf(in, surface)), 1.0);
}
