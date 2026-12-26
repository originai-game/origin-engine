def sub(p,pairs):
    s=open(p).read()
    for a,b in pairs:
        assert s.count(a)==1,(p,s.count(a),a[:80])
        s=s.replace(a,b)
    open(p,'w').write(s)
p='crates/og-render/src/systems/water/river.rs'
s=open(p).read()
a=s.index("// The sweep can extend past the hydraulic section"); b=s.index("/// A river's ribbon and flow map on the GPU",a)
s=s[:a]+'''// The sweep can extend past the hydraulic section on a bend, and past the
// water where the bed stands out of it. Carry the nearest solved level on,
// into the rock that rises there and to the skirt, instead of climbing back
// to the authored level. Where the ground (known on the dry section) falls
// away below it the ribbon goes under that, and at a `lip`, whose rock ends
// in the open, under both.
// Keep the current zero outside the section and never bridge a dry row.
fn extend_banks(row: &mut [Vertex], sampled: &[bool], ground: &[Option<f32>], lip: bool) {
    let last = row.len() - 1;
    for k in (0..=last).filter(|&k| !sampled[k]) {
        let Some(edge) = (0..=last)
            .filter(|&e| sampled[e])
            .min_by_key(|e| e.abs_diff(k))
        else {
            return;
        };
        let level = row[edge].position[1];
        let under = ground[k].map_or(level, |ground| ground.min(level));
        let sinks = lip || under < level || k == 0 || k == last;
        row[k].position[1] = under - if sinks { SKIRT_DEPTH } else { 0.0 };
        row[k].normal = row[edge].normal;
    }
}

'''+s[b:]
open(p,'w').write(s)
sub(p,[('extend_banks(&mut vertices[start..], &sampled, &ground);','extend_banks(&mut vertices[start..], &sampled, &ground, lip);')])
sub('crates/og-render/src/systems/water/prepare.rs',[
('''                (planar.is_some(), frame.traced, level),
''','''                (planar.is_some(), frame.traced, level, within),
'''),
('''            let mut body_foam = foam.gpu.for_body(sea == Some(i));
''','''            let within = surface_height(body, Vec2::new(eye.x, eye.z), frame.seconds, origin)
                .is_some_and(|height| eye.y < height);
            let mut body_foam = foam.gpu.for_body(sea == Some(i));
'''),
])
sub('crates/og-render/src/systems/water/bodies.rs',[
('(planar, traced, level): (bool, bool, f32)','(planar, traced, level, within): (bool, bool, f32, bool)'),
('look, planar, traced, level)','look, planar, traced, level, within)'),
])
sub('crates/og-render/src/systems/water/uniform.rs',[
('''    level: f32,
) -> BodyGpu {''','''    level: f32,
    within: bool,
) -> BodyGpu {'''),
('''/// level at the eye (the waterline's).
pub(crate) fn body_gpu(''','''/// level at the eye (the waterline's), `within` with the eye under it.
pub(crate) fn body_gpu('''),
('level, 0.0],\n        screen','level, f32::from(u8::from(within))],\n        screen'),
('''    /// mesh the surface's level at the eye (the waterline's).
''','''    /// mesh the surface's level at the eye (the waterline's), w 1 with the
    /// eye under it.
'''),
])
sub('crates/og-render-data/shaders/water_surface.wgsl',[
("the eye (world y; the waterline's), w unused.","the eye (world y; the waterline's), w: 1 with the eye under it."),
('''fn water_shade(in: WaterOut) -> WaterShade {
''','''// Whether a river's surface is seen from below by an eye that is not in it: through the open end of a reach over a
// fall. What closes that end is the falling water, which is drawn as itself.
fn through_open_end(in: WaterOut) -> bool {
  let lie = vec3<f32>(-in.bed_slope.x, 1.0, -in.bed_slope.y);
  return water_is(FORM_RIVER) && water.body.clock.w < 0.5 && dot(lie, toward_eye(in.world)) < 0.0;
}

fn water_shade(in: WaterOut) -> WaterShade {
'''),
('''fn fs(in: WaterOut) -> @location(0) vec4<f32> {
  return vec4<f32>(water_shade(in).color, 1.0);''','''fn fs(in: WaterOut) -> @location(0) vec4<f32> {
  let color = water_shade(in).color;
  if (through_open_end(in)) { discard; }
  return vec4<f32>(color, 1.0);'''),
('''  let s = water_shade(in);
  return MarkedOut''','''  let s = water_shade(in);
  if (through_open_end(in)) { discard; }
  return MarkedOut'''),
('''  let md = pack_motion_depth(in.now, in.prev);
''','''  let md = pack_motion_depth(in.now, in.prev);
  if (through_open_end(in)) { discard; }
'''),
])
