p='crates/og-render/src/systems/water/shore.rs'
s=open(p).read()
s=s.replace('''/// alike; a fall's drop is not one.
fn reaches_of''','''/// alike; a fall's drop is not one, but the pool it lands in lies on behind
/// its foot to under its lip, as the ribbon's does (`super::river`). Their
/// ends stand at the solved water, the level the ribbon is drawn at.
fn reaches_of''')
s=s.replace('''    let mut found = Vec::new();
    let mut a = 0;
    while a + 1 < points.len() {
        if lips.contains(&a) {
            a += 1;
''','''    // The water's level at point `i`, in segment `seg` beside it.
    let level = |i: usize, seg: usize| {
        course
            .on_reach(points[i].xz(), seg..seg + 1)
            .filter(|water| water.wet)
            .map_or(points[i].y, |water| water.level)
    };
    let mut found = Vec::new();
    let mut a = 0;
    while a + 1 < points.len() {
        if lips.contains(&a) {
            let (lip, foot) = (points[a], points[a + 1]);
            if a + 2 < points.len() && !lips.contains(&(a + 1)) {
                let still = level(a + 1, a + 1);
                let film = bank_film(speeds[a + 1]);
                found.push([
                    [lip.x, lip.z, foot.x, foot.z],
                    [still, still, 0.5 * widths[a + 1], BANK_REACH],
                    [film * DAMP_OVER_FILM, film, depths[a + 1], 0.0],
                ]);
            }
            a += 1;
''')
s=s.replace("let (across, level) = off(a, b + 1);","let (across, bend) = off(a, b + 1);").replace("across > REACH_BEND || level > 0.25","across > REACH_BEND || bend > 0.25")
s=s.replace("[from.y, to.y, 0.5 * over(widths)","[level(a, a), level(b, b - 1), 0.5 * over(widths)")
open(p,'w').write(s)
p='crates/og-render-data/shaders/water_surface.wgsl'
s=open(p).read()
s=s.replace('''const FOAM_REACTIVE: f32 = 0.5;
''','''const FOAM_REACTIVE: f32 = 0.5;

// How high a mesh's water laps what stands in it (m), `speed` its current there: a still water's meniscus and lap and a
// share of the stream's velocity head, the film it leaves on its bank (shore.rs bank_film).
fn lap_height(speed: f32) -> f32 {
  return 0.03 + 0.2 * speed * speed / (2.0 * 9.81);
}
''')
s=s.replace('''  color = mix(color, foam_c, a) + lit_spec;

  // 7.''','''  color = mix(color, foam_c, a) + lit_spec;
  // A mesh's waves are its pixels' alone: its edge stands still where theirs would lap over it. Water shallower than
  // the lap covers the ground for a share of the time, and the ground shows for the rest.
  var held = 1.0;
  if (water_is(FORM_RIVER) || water_is(FORM_LAKE_MESH)) {
    held = smoothstep(0.0, lap_height(length(flow)), depth_under);
    if (held < 1.0) { color = mix(refracted_color(uv, 0.0, 0.0, pw.footprint), color, held); }
  }

  // 7.''')
s=s.replace("vec2<f32>(a * FOAM_REACTIVE, luma(exposed(lit_spec))));","held * vec2<f32>(a * FOAM_REACTIVE, luma(exposed(lit_spec))));")
open(p,'w').write(s)
