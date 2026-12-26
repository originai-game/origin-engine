import re
def sub(path, pairs):
    s=open(path).read()
    for a,b in pairs:
        assert s.count(a)==1,(path,s.count(a),a)
        s=s.replace(a,b)
    open(path,'w').write(s)
R='/tmp/wl/crates/'
sub(R+'og-env/src/shore.rs',[
("""    /// shore where the field is one shore's, shorter where two meet).
    pub texels: Vec<Vec4>,
""","""    /// shore where the field is one shore's, shorter where two meet).
    pub texels: Vec<Vec4>,
    /// Per sample, as `texels`: the slope (rise over run) of the beach the
    /// trains' swash runs up there: the mean of the beaches by the
    /// waterline near it ([`beach_slopes`]).
    pub slopes: Vec<f32>,
"""),
("""    /// How much the field is one shore's (""","""    /// The slope (rise over run) of the beach there: one beach's is one
    /// slope over its bumps, in from the waterline and out from it.
    pub slope: f32,
    /// How much the field is one shore's ("""),
("""/// The squared distance of a sample with no target""","""/// How far to either side of the waterline (m) the ground is the beach
/// whose slope its swash runs up, and how far along it (m) that slope is
/// the mean over: more than the bumps and hollows the swash drowns, less
/// than the least land it turns to ([`HEADLAND`]).
const BEACH: f32 = 8.0;
const BEACH_MEAN: f32 = 3.0;

/// The least distance (m) a point's slope from the waterline is taken over,
/// and the least and the most slope of a beach.
const BEACH_NEAREST: f32 = 0.5;
const BEACH_SLOPES: [f32; 2] = [0.01, 1.0];

/// The squared distance of a sample with no target"""),
("""        Some(Shore {
            origin,
            cell,
            columns,
            rows,
            texels,
        })
""","""        let slopes = beach_slopes(depth, &distance, c, cell);
        Some(Shore {
            origin,
            cell,
            columns,
            rows,
            texels,
            slopes,
        })
"""),
("""        let v = lo + (hi - lo) * t.y;
""","""        let v = lo + (hi - lo) * t.y;
        let slope = |x: usize, z: usize| self.slopes[z * c + x];
        let lo = slope(x, z) + (slope(x + 1, z) - slope(x, z)) * t.x;
        let hi = slope(x, z + 1) + (slope(x + 1, z + 1) - slope(x, z + 1)) * t.x;
"""),
("""            coherence: smoothstep(0.5, 0.9, len),
""","""            slope: lo + (hi - lo) * t.y,
            coherence: smoothstep(0.5, 0.9, len),
"""),
("""/// The waves that roll in on a shore (""","""/// The slope of the beach at each sample of a seabed: the mean of the ground's
/// within [`BEACH`] of the waterline (each point's its height over the rest
/// level, or depth under it, over its distance), each point weighing
/// `exp(-r / BEACH_MEAN)` at `r` metres across and `r` metres along the grid.
/// That weight never ends, so far from every beach it is the nearest's, and
/// it changes smoothly everywhere: round a corner, where two shores meet, and
/// beside a rock. (Each point's own slope would follow every bump: the swash's
/// level, which goes as the slope, would then rise and fall with the ground it
/// runs over, and its edge lie along the grid's distances and not on the
/// ground's contours.)
fn beach_slopes(depth: &[f32], distance: &[f32], columns: usize, cell: f32) -> Vec<f32> {
    let [least, most] = BEACH_SLOPES;
    let beach = BEACH.max(2.0 * cell);
    // Per sample the slopes' weighted sum and the weights'.
    let mut sums: Vec<[f64; 2]> = (depth.iter().zip(distance))
        .map(|(&depth, &distance)| {
            let off = distance.abs();
            // (A rock in the shallows and a pool inland are no beach.)
            if off >= beach || !(depth * distance > 0.0) {
                return [0.0; 2];
            }
            let slope = (depth.abs() / off.max(BEACH_NEAREST)).clamp(least, most);
            let weight = f64::from(off * (1.0 - off / beach));
            [f64::from(slope) * weight, weight]
        })
        .collect();
    // The weight falls by one factor a sample: a running sum from each side.
    // At least a few samples to its mean, it does not underflow over a grid.
    let mean = BEACH_MEAN.max(3.0 * cell);
    let keep = f64::from(mean / (mean + cell));
    let run = |into: &mut [f64; 2], from: [f64; 2]| {
        into[0] += keep * from[0];
        into[1] += keep * from[1];
    };
    // (`x + k·x₋₁ + k²·x₋₂ …` from one side, then of that from the other: the
    // two-sided weight, but for a factor every sample shares.)
    for row in sums.chunks_exact_mut(columns) {
        for x in 1..columns {
            let from = row[x - 1];
            run(&mut row[x], from);
        }
        for x in (1..columns).rev() {
            let from = row[x];
            run(&mut row[x - 1], from);
        }
    }
    let rows = sums.len() / columns;
    for z in 1..rows {
        let (before, here) = sums.split_at_mut(z * columns);
        for (into, from) in here.iter_mut().zip(&before[(z - 1) * columns..]) {
            run(into, *from);
        }
    }
    for z in (1..rows).rev() {
        let (before, here) = sums.split_at_mut(z * columns);
        for (into, from) in before[(z - 1) * columns..].iter_mut().zip(here.iter()) {
            run(into, *from);
        }
    }
    sums.iter()
        .map(|&[slope, weight]| {
            if weight > 0.0 {
                (slope / weight) as f32
            } else {
                least
            }
        })
        .collect()
}

/// The waves that roll in on a shore ("""),
])
sub(R+'og-env/src/ocean.rs',[
("""            let slope = (sp.depth.abs() / sp.distance.abs().max(0.5)).clamp(0.01, 1.0);
            let reach = trains.run_up(height, slope) *""","""            let reach = trains.run_up(height, sp.slope) *"""),
("""    /// there ([`ShoreTrains::run_up`], the slope the mean from the
    /// waterline, depth over distance), up the beach""","""    /// there ([`ShoreTrains::run_up`], [`ShorePoint::slope`]), up the beach"""),
])
S=R+'og-render-data/shaders/'
sub(S+'water_waves.wgsl',[
("""  let slope = clamp(abs(sp.depth) / max(abs(sp.distance), 0.5), 0.01, 1.0);
  let length0""","""  let length0"""),
("  let xi = min(slope / sqrt","  let xi = min(sp.slope / sqrt"),
("// Hunt's run-up over the local beach, fading seaward over the inner surf zone.\n","""// The deepest water (m) the swash still moves (run_up's fade, in the trains' highest group): only there does a seabed's
// `shore_at` read the beach's slope.
fn swash_deepest() -> f32 { return 2.6 * water.waves.trains.z; }

// Hunt's run-up over the local beach, fading seaward over the inner surf zone.
"""),
])
def two(path,name_a):
    sub(path,[
("  inside: f32,\n};\n\nfn shore_at","  inside: f32,\n  // The beach's slope there (og_env::shore::Shore::slopes, the map's second half; 0 where no swash reaches).\n  slope: f32,\n};\n\n"+name_a+"fn shore_at"),
("vec2<f32>(0.0), false, 0.0);","vec2<f32>(0.0), false, 0.0, 0.0);"),
])
LOAD="""// The seabed's texels from row `first`, bilinear at sample `g` of its `size`.
fn seabed_from(g: vec2<f32>, size: vec2<i32>, first: i32) -> vec4<f32> {
  let c = clamp(vec2<i32>(floor(g)), vec2<i32>(0), size - 2);
  let f = clamp(g - vec2<f32>(c), vec2<f32>(0.0), vec2<f32>(1.0));
  let i = c + vec2<i32>(0, first);
  let a = textureLoad(seabed, i, 0);
  let b = textureLoad(seabed, i + vec2<i32>(1, 0), 0);
  let c0 = textureLoad(seabed, i + vec2<i32>(0, 1), 0);
  let d = textureLoad(seabed, i + vec2<i32>(1, 1), 0);
  return mix(mix(a, b, f.x), mix(c0, d, f.x), f.y);
}

""".replace("let c0","let e").replace("mix(c0,","mix(e,")
BODY="""  let i = clamp(vec2<i32>(floor(g)), vec2<i32>(0), size - 2);
  let f = clamp(g - vec2<f32>(i), vec2<f32>(0.0), vec2<f32>(1.0));
  let a = textureLoad(seabed, i, 0);
  let b = textureLoad(seabed, i + vec2<i32>(1, 0), 0);
  let c = textureLoad(seabed, i + vec2<i32>(0, 1), 0);
  let d = textureLoad(seabed, i + vec2<i32>(1, 1), 0);
  let v = mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
"""
for f in ('water_foam_step.wgsl','water_clip_fill.wgsl'):
    two(S+f,LOAD)
    sub(S+f,[(BODY,"""  let v = seabed_from(g, size, 0);
  var slope = 0.0;
  if (v.x < swash_deepest()) { slope = seabed_from(g, size, size.y).x; }
"""),("smoothstep(0.0, 8.0, edge));","smoothstep(0.0, 8.0, edge), slope);")])
two(S+'water_caustics.wgsl','')
two(S+'water_surface.wgsl','')
sub(S+'water_surface.wgsl',[
("""fn form_map_at(g: vec2<f32>) -> vec4<f32> {
  let size = vec2<i32>(water.form.map_size.xy);
  let i = clamp(vec2<i32>(floor(g)), vec2<i32>(0), size - 2);
  let f = clamp(g - vec2<f32>(i), vec2<f32>(0.0), vec2<f32>(1.0));
  let a""","""fn form_map_at(g: vec2<f32>) -> vec4<f32> { return form_map_from(g, 0); }

// The same of the map `first` rows down its texture.
fn form_map_from(g: vec2<f32>, first: i32) -> vec4<f32> {
  let size = vec2<i32>(water.form.map_size.xy);
  let at = clamp(vec2<i32>(floor(g)), vec2<i32>(0), size - 2);
  let f = clamp(g - vec2<f32>(at), vec2<f32>(0.0), vec2<f32>(1.0));
  let i = at + vec2<i32>(0, first);
  let a"""),
("""  return ShoreSample(s.x, s.y, s.zw, true, smoothstep(0.0, 8.0, edge));""","""  var slope = 0.0;
  if (s.x < swash_deepest()) { slope = form_map_from(g, i32(water.form.map_size.y)).x; }
  return ShoreSample(s.x, s.y, s.zw, true, smoothstep(0.0, 8.0, edge), slope);"""),
])
sub(R+'og-render/src/systems/water/shore.rs',[
("""/// gradient, rgba32float (read""","""/// gradient, and as many rows under them the beach's slope at each (x),
/// rgba32float (read"""),
("        height: field.rows.max(1),","        height: 2 * field.rows.max(1),"),
("""        let texels: Vec<[f32; 4]> = field.texels.iter().map(|v| v.to_array()).collect();
""","""        let slopes = field.slopes.iter().map(|&s| [s, 0.0, 0.0, 0.0]);
        let texels: Vec<[f32; 4]> = (field.texels.iter().map(|v| v.to_array()))
            .chain(slopes)
            .collect();
"""),
])
