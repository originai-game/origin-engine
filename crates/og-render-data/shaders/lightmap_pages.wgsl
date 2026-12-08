// The lightmap pages of a lightmapped batch's scene (lightmap.rs), at group
// 3 beside the skinned palette's bindings (0 and 1), which no lightmapped
// pipeline binds (lightmapped meshes are never skinned). In the standard
// and physical lit modules, before their lightmapped entry points
// (lightmap.wgsl, lightmap_physical.wgsl).

@group(3) @binding(4) var lightmap_pages: texture_2d_array<f32>;
@group(3) @binding(5) var lightmap_sampler: sampler;

// The mesh's lightmap uv (0..1 on its page) and the page, per vertex.
struct LightmapIn {
  @location(9) lightmap: vec3<f32>,
};

// The baked light at a lightmap coordinate (uv and page) on a surface
// whose interpolated normal is `geo` (the normal it was baked along), into
// `baked_lightmap` (irradiance over π, a 1) and `baked_direction` (the
// direction it arrives from, and what weighs it along `geo`), which
// `ambient_irradiance` reads along the shading normal. A page is two
// layers (og-bundle's `page_layers`): its irradiance, then its direction.
fn lightmap_texel(l: vec3<f32>, geo: vec3<f32>) {
  let page = 2 * i32(l.z + 0.5);
  baked_lightmap = vec4<f32>(textureSample(lightmap_pages, lightmap_sampler, l.xy, page).rgb, 1.0);
  let d = textureSample(lightmap_pages, lightmap_sampler, l.xy, page + 1).xyz;
  baked_direction = vec4<f32>(d, lightmap_lean(d, normalize(geo)));
}
