p='crates/og-render-data/shaders/weather_surface.wgsl';s=open(p).read()
def sub(a,b):
    global s
    assert s.count(a)==1,a[:60]
    s=s.replace(a,b)
sub('''  let q = p + frame.origin.xyz;
  let ragged = weather_fbm(q.xz * 0.35) - 0.5;
  for (var i = 0u; i < 4u; i++) {''','''  for (var i = 0u; i < 4u; i++) {''')
sub('''    let h = p.y - e.x + ragged * 0.6 * top;
''','''    let h = p.y - e.x + shore_ragged(p) * 0.6 * top;
''')
sub('''  if (frame.river_shores[1].z <= 0.0) { return o; }
  // (Finer than a pixel sees, the frayed line is its mean.)
  let frayed = (weather_fbm(q.xz * 2.8 + 19.0) - 0.5) * (1.0 - smoothstep(0.03, 0.1, footprint));
  let uneven = ragged * 0.6 + frayed * 1.4 + (cavity - 0.5) * 0.8;
''','''  if (frame.river_shores[1].z <= 0.0 || held <= 0.0) { return o; }
''')
sub('''  if (at.y < -(wet.z + damp)) { return o; }
  // The bank's wet thins out from the water's edge to its reach, and up from the water to the driest it draws it.
  let near = held * (1.0 - smoothstep(0.5 * SHORE_BANK, SHORE_BANK, at.x - water.z));
''','''  // The bank's wet thins out from the water's edge to its reach, and up from the water to the driest it draws it.
  let near = held * (1.0 - smoothstep(0.5 * SHORE_BANK, SHORE_BANK, at.x - water.z));
  // Most of a view is no bank: only one, as high as `uneven` at its least still wets, takes the noise.
  if (near <= 0.0 || at.y < -(wet.z + damp) || at.y > 2.4 * max(damp, film)) { return o; }
  // (Finer than a pixel sees, the frayed line is its mean.)
  let q = p + frame.origin.xyz;
  let frayed = (weather_fbm(q.xz * 2.8 + 19.0) - 0.5) * (1.0 - smoothstep(0.03, 0.1, footprint));
  let uneven = shore_ragged(p) * 0.6 + frayed * 1.4 + (cavity - 0.5) * 0.8;
''')
sub('''// How wet the water's shores leave `p` (frame''','''// How far off its mean height a shore's wet line lies at `p` (-0.5..0.5).
fn shore_ragged(p: vec3<f32>) -> f32 {
  return weather_fbm((p.xz + frame.origin.xz) * 0.35) - 0.5;
}

// How wet the water's shores leave `p` (frame''')
open(p,'w').write(s)
