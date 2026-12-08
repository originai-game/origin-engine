// The overlay: sprites and text in screen space (CSS pixels, origin top
// left, y down), drawn after every post effect straight into the output with
// no depth test, alpha blended over the finished frame. Colours are linear;
// an sRGB output encodes them in hardware, any other output (a WebGPU
// canvas's Bgra8Unorm) here. Each instance carries its clip rectangle
// (overlay space, x0 y0 x1 y1); fragments outside it are discarded.

// After ui_common.wgsl (encode, ink_cover).

struct OverlayFrame {
  // x, y: the output in device pixels; z: device pixels per CSS pixel;
  // w: 1 when the shader encodes sRGB (a non-sRGB output).
  output: vec4<f32>,
};
@group(0) @binding(0) var<uniform> frame: OverlayFrame;

struct SpriteParams {
  // x: a glyph atlas page's distance range in its pixels (0: a plain
  // sprite, -1: a page of colour glyph pairs, foreground_mix), yz: its
  // size in pixels; w: -1 for a glyph atlas colour page (premultiplied
  // sRGB, color_glyph).
  msdf: vec4<f32>,
};
@group(1) @binding(0) var sprite_tex: texture_2d<f32>;
@group(1) @binding(1) var sprite_sampler: sampler;
@group(1) @binding(2) var<uniform> sprite_params: SpriteParams;

struct OverlayIn {
  @location(0) position_rotation: vec4<f32>,  // xy: anchor position (CSS px), w: rotation, clockwise
  @location(1) size_anchor: vec4<f32>,        // xy: size, zw: anchor (fraction from the top left)
  @location(2) uv_rect: vec4<f32>,            // u0, v0, u1, v1 (v down)
  @location(3) color: vec4<f32>,
  @location(4) clip: vec4<f32>,               // x0, y0, x1, y1 in CSS px
};

struct OverlayOut {
  @builtin(position) position: vec4<f32>,
  @location(0) uv: vec2<f32>,
  @location(1) color: vec4<f32>,
  @location(2) clip: vec4<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32, s: OverlayIn) -> OverlayOut {
  var corners = array<vec2<f32>, 6>(
    vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
  let c = corners[vi];
  let local = (c - s.size_anchor.zw) * s.size_anchor.xy;
  let cs = cos(s.position_rotation.w);
  let sn = sin(s.position_rotation.w);
  // y grows downwards, so this turns clockwise on screen.
  let rotated = vec2<f32>(local.x * cs - local.y * sn, local.x * sn + local.y * cs);
  let device = (s.position_rotation.xy + rotated) * frame.output.z;
  var o: OverlayOut;
  o.position = vec4<f32>(device.x / frame.output.x * 2.0 - 1.0, 1.0 - device.y / frame.output.y * 2.0, 0.0, 1.0);
  // The top of the quad (c.y = 0) samples the top of the region.
  o.uv = vec2<f32>(mix(s.uv_rect.x, s.uv_rect.z, c.x), mix(s.uv_rect.y, s.uv_rect.w, c.y));
  o.color = s.color;
  o.clip = s.clip * frame.output.z;
  return o;
}

// The output's encoding of a straight-alpha linear colour, discarded
// outside the clip rectangle.
fn finish(rgb: vec3<f32>, a: f32, at: vec2<f32>, clip: vec4<f32>) -> vec4<f32> {
  if (at.x < clip.x || at.y < clip.y || at.x >= clip.z || at.y >= clip.w || a <= 0.0) {
    discard;
  }
  if (frame.output.w > 0.5) {
    return vec4<f32>(encode(rgb), a);
  }
  return vec4<f32>(rgb, a);
}

// A colour glyph in the text's colour (MsdfFont::foreground): the glyph
// painted with a black foreground and its white-foreground twin half the
// page to the right, mixed channel by channel by the text's colour `fg`
// in sRGB, where the cook painted them: exact wherever the paint is
// affine in the foreground (fills, gradients, Porter-Duff composites).
fn foreground_mix(black: vec4<f32>, uv: vec2<f32>, fg: vec3<f32>) -> vec4<f32> {
  let white = textureSample(sprite_tex, sprite_sampler, uv + vec2<f32>(0.5, 0.0));
  return vec4<f32>(decode(mix(encode(black.rgb), encode(white.rgb), encode(fg))), black.a);
}

@fragment
fn fs(in: OverlayOut) -> @location(0) vec4<f32> {
  var c = textureSample(sprite_tex, sprite_sampler, in.uv);
  if (sprite_params.msdf.x < 0.0) {
    c = foreground_mix(c, in.uv, in.color.rgb) * vec4<f32>(1.0, 1.0, 1.0, in.color.a);
  } else {
    if (sprite_params.msdf.w < -0.5) {
      // A colour glyph (overlay text's emoji): straight linear colour.
      let g = color_glyph(c);
      c = vec4<f32>(srgb_decode(g.rgb), g.a);
    }
    c *= in.color;
  }
  return finish(c.rgb, c.a, in.position.xy, in.clip);
}

fn median(r: f32, g: f32, b: f32) -> f32 {
  return max(min(r, g), min(max(r, g), b));
}

// A text's glyph from its distance field in the glyph atlas: the field's
// range scaled to the screen, the edge where the median crosses half.
@fragment
fn fs_msdf(in: OverlayOut) -> @location(0) vec4<f32> {
  let m = textureSample(sprite_tex, sprite_sampler, in.uv);
  let unit_range = vec2<f32>(sprite_params.msdf.x) / sprite_params.msdf.yz;
  let screen_tex_size = vec2<f32>(1.0) / fwidthFine(in.uv);
  let screen_px_range = max(0.5 * dot(unit_range, screen_tex_size), 1.0);
  let fill = clamp(screen_px_range * (median(m.r, m.g, m.b) - 0.5) + 0.5, 0.0, 1.0);
  return finish(in.color.rgb, ink_cover(fill, in.color.rgb) * in.color.a, in.position.xy, in.clip);
}
