p='/tmp/wl/crates/og-render/src/systems/water/shore.rs'
s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r("(GATE_MASK, sea_mask(s).film)","(GATE_MASK, sea_mask(s, b.soaked).film)")
r("masked_sea(bodies).map_or([[0; 4]; 128], |(_, s)| sea_mask(s).packed)",
  "masked_sea(bodies).map_or([[0; 4]; 128], |(i, s)| sea_mask(s, bodies[i].soaked).packed)")
r("""/// [`sea_mask_of`] for `s`, kept while its seabed lives and its trains are
/// the same.
fn sea_mask(s: &WaterShore) -> SeaMask {
    type Entry = (Weak<Shore>, ShoreTrains, SeaMask);
""","""/// The step (m) [`sea_mask`] takes what a sea has left wet in, so that it is
/// not made again each frame the shore dries.
const SOAKED_STEP: f32 = 0.1;

/// [`sea_mask_of`] for `s`, kept while its seabed lives, its trains are the
/// same and it leaves its shore wet as high.
fn sea_mask(s: &WaterShore, soaked: f32) -> SeaMask {
    type Entry = (Weak<Shore>, (ShoreTrains, f32), SeaMask);
    let soaked = (soaked / SOAKED_STEP).ceil() * SOAKED_STEP;
""")
r("held.iter().find(|(w, t, _)| {\n            *t == s.trains &&","held.iter().find(|(w, of, _)| {\n            *of == (s.trains, soaked) &&")
r("sea_mask_of(&s.field, &s.trains);","sea_mask_of(&s.field, &s.trains, soaked);")
r("held.push((Arc::downgrade(&s.field), s.trains, m));","held.push((Arc::downgrade(&s.field), (s.trains, soaked), m));")
r("""/// the distance the damp sand can reach at the gentlest slope. Each cell
/// holds its share of the highest film.
fn sea_mask_of(field: &Shore, trains: &ShoreTrains) -> SeaMask {""","""/// the distance the wet can reach at the gentlest slope: the damp sand's, and
/// that of the `soaked` metres over its level the sea stood at. Each cell
/// holds its share of the highest film (where no wave runs up, all of none).
fn sea_mask_of(field: &Shore, trains: &ShoreTrains, soaked: f32) -> SeaMask {""")
r("field.texels.len() < cols * rows || height <= 0.0 {","field.texels.len() < cols * rows || height + soaked <= 0.0 {")
r("let film_of = |s: (f32, u32)| trains.run_up(height, s.0 / s.1 as f32);","""let film_of = |s: (f32, u32)| {
        if height > 0.0 {
            trains.run_up(height, s.0 / s.1 as f32)
        } else {
            0.0
        }
    };""")
r("""    if highest <= 0.0 {
        return none;
    }
    // The damp sand reaches twice the film up the gentlest slope.
    let reach = (DAMP_OVER_FILM * highest / 0.02)""","""    if highest + soaked <= 0.0 {
        return none;
    }
    // The damp sand reaches twice the film up the gentlest slope, over what
    // the sea has left.
    let reach = ((DAMP_OVER_FILM * highest + soaked) / 0.02)""")
r("""        let share = film[k].1 / highest * (1.0""","""        let of_highest = if highest > 0.0 { film[k].1 / highest } else { 1.0 };
        let share = of_highest * (1.0""")
s=s.rstrip('\n')+'''

/// The shore a sea has fallen from is wet as far as it stood, with waves or
/// without; one it never reached is dry.
#[test]
fn a_shore_the_sea_has_left_is_wet_as_far_as_it_stood() {
    // A beach of 0.07, the waterline at z 64 m, land toward -z.
    let (n, cell) = (257u32, 0.5);
    let depth: Vec<f32> = (0..n * n)
        .map(|i| 0.07 * ((i / n) as f32 * cell - 64.0))
        .collect();
    let field = Shore::new(Vec2::ZERO, cell, n, n, &depth).unwrap();
    let share = |mask: &SeaMask, z: f32| {
        let k = (z / 128.0 * 63.0).round() as usize * MASK_RES + MASK_RES / 2;
        (mask.packed[k >> 5][(k >> 3) & 3] >> ((k & 7) * 4)) & 15
    };
    let trains = |height: f32| ShoreTrains {
        amplitude: 0.5 * height,
        ..ShoreTrains::default()
    };
    for height in [0.0, 0.3] {
        // It stood 0.9 m higher: 12.9 m up the beach.
        let left = sea_mask_of(&field, &trains(height), 0.9);
        // (The shader takes a quarter's share for all of what it left.)
        assert!(share(&left, 64.0 - 12.9) >= 4, "waves of {height} m");
        assert_eq!(share(&left, 4.0), 0, "waves of {height} m");
    }
    assert_eq!(share(&sea_mask_of(&field, &trains(0.0), 0.0), 64.0), 0);
}
'''
open(p,'w').write(s)
