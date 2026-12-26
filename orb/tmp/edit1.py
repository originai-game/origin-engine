import re
R='crates/og-render/src/'
def sub(path, pairs):
    s=open(path).read()
    for a,b in pairs:
        assert s.count(a)==1,(path,s.count(a),a[:80])
        s=s.replace(a,b)
    open(path,'w').write(s)

sub(R+'systems/water/body.rs',[('''    /// How much mist and spray its falls throw (0: none).
    pub mist: f32,
}''','''    /// How much mist and spray its falls throw (0: none).
    pub mist: f32,
    /// Its falls whose water in the air is a fluid of the scene's
    /// ([`crate::FallFluids`]): each one's [`og_env::river::Fall::point`]
    /// and its fluid's [`crate::VisualFluid::key`]. The rest are the
    /// renderer's meshes.
    pub fluids: Vec<(usize, u64)>,
}''')])
sub(R+'fields/fluid.rs',[('''    /// The water's depth at the brink mid-stream (m).
    pub brink: f32,
    /// Of''','''    /// The water's depth at the brink mid-stream (m).
    pub brink: f32,
    /// The seconds its slowest water is in the air: from then on the fluid
    /// is the whole fall.
    pub flight: f32,
    /// Of'''),
('''    fn contacts(&self, key: u64) -> Option<(&wgpu::Buffer, u32)>;
}''','''    fn contacts(&self, key: u64) -> Option<(&wgpu::Buffer, u32)>;

    /// Whether the fall `key` has run long enough to be all of its water in
    /// the air ([`FluidLip::flight`]).
    fn falls(&self, key: u64) -> bool;
}''')])
sub(R+'systems/fluids/visual_fluid.rs',[('''        sim.shape.lip.as_ref()?;
        Some((&sim.particles, sim.grid.n))
    }
''','''        sim.shape.lip.as_ref()?;
        Some((&sim.particles, sim.grid.n))
    }

    fn falls(&self, key: u64) -> bool {
        self.sims.get(&key).is_some_and(|sim| {
            let lip = sim.shape.lip.as_ref();
            lip.is_some_and(|l| sim.emission.ticks as f32 * self.tick_dt >= l.flight)
        })
    }
'''),
('''    jobs: Vec<Job>,
    origin: Vec3,
}''','''    jobs: Vec<Job>,
    origin: Vec3,
    /// The seconds a tick is.
    tick_dt: f32,
}'''),
('''            jobs: Vec::new(),
            origin: Vec3::ZERO,
''','''            jobs: Vec::new(),
            origin: Vec3::ZERO,
            tick_dt: 0.0,
'''),
('''        let grids: Vec<Grid> = slots.iter().map(|s| Grid::of(&s.fluid, tick_dt)).collect();
''','''        self.tick_dt = tick_dt;
        let grids: Vec<Grid> = slots.iter().map(|s| Grid::of(&s.fluid, tick_dt)).collect();
''')])
# fall/fluid.rs
p=R+'systems/water/fall/fluid.rs'
s=open(p).read()
i=s.index('/// The falls of `body` (a river'); j=s.index('/// Integrate the measured strip')
s=s[:i]+'''/// The most falls that are fluids at once. A stream down a mountain has
/// dozens, each up to [`MAX_PARTICLES`] on a grid of its own, and every one
/// of them costs what the nearest does.
const FALLS: usize = 4;
/// How much larger another fall has to look before it takes the place of
/// one that is a fluid: a fluid starts from an empty lip, so two alike must
/// not trade places as the eye moves.
const KEEP: f32 = 1.25;

/// Which of the scene's falls are fluids: the [`FALLS`] that look largest
/// from the eye, wherever it looks, so that turning round restarts none.
#[derive(Debug, Default)]
pub struct FallFluids {
    /// Their keys as last drawn.
    chosen: Vec<u64>,
}

impl FallFluids {
    /// The falls of `bodies` (their rivers') to draw as fluids with the
    /// scene's for an `eye` in the bodies' frame, under the world's
    /// `gravity`, each told to its river ([`super::super::body::RiverForm::fluids`]).
    pub fn draw(&mut self, bodies: &mut [WaterBody], gravity: Vec3, eye: Vec3) -> Vec<Fluid3d> {
        let g = gravity.length();
        let falling = g.is_finite() && g > 1e-3 && gravity.y < 0.0;
        let mut falls = Vec::new();
        for (i, body) in bodies.iter_mut().enumerate() {
            let WaterForm::River(river) = &mut body.form else {
                continue;
            };
            river.fluids.clear();
            if !falling {
                continue;
            }
            for fall in river.course.falls() {
                let jet = Jet::new(fall);
                let down = fall.foot - fall.lip;
                let near = (eye - fall.lip).dot(down) / down.length_squared().max(1e-6);
                let away = eye.distance(fall.lip + down * near.clamp(0.0, 1.0));
                let looks = jet.drop().max(fall.width) / away.max(1.0);
                let kept = self.chosen.contains(&jet.hash);
                falls.push((looks * if kept { KEEP } else { 1.0 }, i, jet));
            }
        }
        falls.sort_by(|a, b| b.0.total_cmp(&a.0));
        self.chosen.clear();
        let mut out = Vec::new();
        for (_, i, jet) in falls {
            if out.len() == FALLS {
                break;
            }
            let body = &bodies[i];
            let WaterForm::River(river) = &body.form else {
                continue;
            };
            let Some(drawn) = fluid(&jet, body, gravity, river.mist, &river.course) else {
                continue;
            };
            if let WaterForm::River(river) = &mut bodies[i].form {
                river.fluids.push((jet.fall.point, jet.hash));
            }
            self.chosen.push(jet.hash);
            out.push(drawn);
        }
        out
    }
}

'''+s[j:]
s=s.replace('''            brink: jet.brink,
            threads: table,''','''            brink: jet.brink,
            flight: time * RESIDENCE,
            threads: table,''')
s=s.replace('''                mist: 1.0,
            }),
            ..WaterBody::default()
        }
    }
''','''                mist: 1.0,
                fluids: Vec::new(),
            }),
            ..WaterBody::default()
        }
    }

    fn fluids(body: &WaterBody, gravity: Vec3) -> Vec<Fluid3d> {
        FallFluids::default().draw(&mut [body.clone()], gravity, Vec3::ZERO)
    }

    /// A stream with more falls than may be fluids at once gives them to
    /// those by the eye, tells the river which, and does not trade two that
    /// look much alike.
    #[test]
    fn the_falls_that_look_largest_are_the_fluids() {
        // Twelve steps of 3 m, 40 m apart down -> z.
        let points: Vec<Vec3> = (0..12)
            .flat_map(|k| {
                let (y, z) = (-3.0 * k as f32, 40.0 * k as f32);
                [Vec3::new(0.0, y, z), Vec3::new(0.0, y, z + 39.8)]
            })
            .chain([Vec3::new(0.0, -36.0, 480.0), Vec3::new(0.0, -36.0, 500.0)])
            .collect();
        let mut bodies = [river()];
        let WaterForm::River(r) = &mut bodies[0].form else {
            unreachable!()
        };
        r.course = Arc::new(River::new(&points, 4.0, 1.5).expect("a river"));
        let falls = r.course.falls();
        assert_eq!(falls.len(), 12);
        let mut choice = FallFluids::default();
        let mut told = |z: f32| {
            let drawn = choice.draw(&mut bodies, -Vec3::Y * 9.81, Vec3::new(8.0, 0.0, z));
            let WaterForm::River(r) = &bodies[0].form else {
                unreachable!()
            };
            let mut keys: Vec<u64> = r.fluids.iter().map(|f| f.1).collect();
            let mut simulated: Vec<u64> =
                drawn.iter().map(|f| f.visual.as_ref().unwrap().key).collect();
            keys.sort_unstable();
            simulated.sort_unstable();
            assert_eq!(keys, simulated);
            let mut at: Vec<usize> = r
                .fluids
                .iter()
                .map(|f| falls.iter().position(|g| g.point == f.0).unwrap())
                .collect();
            at.sort_unstable();
            at
        };
        assert_eq!(told(30.0), [0, 1, 2, 3]);
        // Past half way between the first and the fifth, then well past it.
        assert_eq!(told(125.0), [0, 1, 2, 3]);
        assert_eq!(told(150.0), [1, 2, 3, 4]);
        assert_eq!(told(500.0), [8, 9, 10, 11]);
    }
''')
s=re.sub(r'(= |!\()fall_fluids\(',r'\1fluids(',s)
s=s.replace('let fluids = fluids(&body, Vec3::new(0.0, -9.81, 0.0));','let fluids = fluids(&body, -Vec3::Y * 9.81);')
open(p,'w').write(s)

sub(R+'lib.rs',[('pub use water::fall::fall_fluids;','pub use water::fall::FallFluids;')])

p=R+'systems/water/fall/mod.rs'
sub(p,[
('pub use fluid::fall_fluids;','pub use fluid::FallFluids;'),
('''//!   air eats into it, torn into strands past its break-up length; where
//!   the device simulates visual fluids, only its brink, and not that
//!   where the river solves it ([`River::resolves`]), the water from the
//!   lip on a fluid ([`fluid`]) the host draws with the scene's;
''','''//!   air eats into it, torn into strands past its break-up length. The
//!   few falls that look largest are fluids ([`fluid`], the host drawing
//!   them with the scene's) where the device simulates them: such a one's
//!   curtain is only its brink, and not that where the river solves it
//!   ([`River::resolves`]). The curtain stays until the fluid has fallen
//!   its height, so the water never stops as one takes over;
'''),
('''    pub spray: Vec<InternalSystem>,
    /// Whether the water from the lips on is fluids.
    pub fluid: bool,
}''','''    pub spray: Vec<InternalSystem>,
    /// Each river body's index, and its falls the meshes leave to its fluids.
    left: Vec<(usize, Vec<usize>)>,
}

impl FallsFrame {
    /// The falls ([`og_env::river::Fall::point`]) of the frame's body `body`
    /// whose water in the air no mesh draws: a fluid's, or none at all.
    pub fn left(&self, body: usize) -> &[usize] {
        let of = self.left.iter().find(|(b, _)| *b == body);
        of.map_or(&[], |(_, falls)| falls)
    }
}

/// Whether the river is solved to `lip` and none of it runs over.
fn dry(course: &River, lip: usize) -> bool {
    let out = course.outflow(lip);
    out.is_some_and(|(flow, strips)| flow <= 0.0 || strips.iter().all(|v| *v <= 0.0))
}'''),
('''    /// The river's mist and the quality's spray share it was made with,
    /// and whether its water in the air is a fluid.
    mist: f32,
    spray: f32,
    fluid: bool,
''','''    /// The river's mist and the quality's spray share it was made with,
    /// and the falls it left out ([`FallsFrame::left`]).
    mist: f32,
    spray: f32,
    left: Vec<usize>,
'''),
('''    fn fits(&self, course: &Arc<River>, mist: f32, spray: f32, fluid: bool) -> bool {''','''    fn fits(&self, course: &Arc<River>, mist: f32, spray: f32, left: &[usize]) -> bool {'''),
('''            && self.fluid == fluid
''','''            && self.left == left
'''),
('''        spray: f32,
        fluid: bool,
    ) -> Course {''','''        spray: f32,
        left: &[usize],
    ) -> Course {'''),
('''        let jets: Vec<Jet> = course.falls().into_iter().map(Jet::new).collect();
        // The river's own surface runs to a lip it is solved to.
        let drawn: Vec<Jet> = jets
            .iter()
            .filter(|j| !(fluid && course.resolves(j.fall.point)))
            .copied()
            .collect();
        let (vertices, indices) = curtain::curtains(&drawn, fluid);
        // Simulated falls generate spray, mist and pressure from contacts.
        // Only the mesh fallback needs predicted emitters and impacts.
        let jets = if fluid { &[][..] } else { jets.as_slice() };
''','''        let mut jets: Vec<Jet> = course.falls().into_iter().map(Jet::new).collect();
        let leaves = |j: &Jet| left.contains(&j.fall.point);
        // The river's own surface runs to a lip it is solved to.
        let drawn: Vec<(Jet, bool)> = jets
            .iter()
            .map(|j| (*j, leaves(j)))
            .filter(|(j, left)| !(*left && course.resolves(j.fall.point)))
            .collect();
        let (vertices, indices) = curtain::curtains(&drawn);
        // Simulated falls generate spray, mist and pressure from contacts.
        // Only the mesh fallback needs predicted emitters and impacts.
        jets.retain(|j| !leaves(j));
'''),
('''            spray,
            fluid,
            curtain,''','''            spray,
            left: left.to_vec(),
            curtain,'''),
('''    /// (the frame's coordinates); with `fluid`, their water from the lip on
    /// is the fluids the host drew of them ([`fall_fluids`]). Courses no
    /// body draws any more are let go.''','''    /// (the frame's coordinates). A fall the host drew as a fluid
    /// ([`FallFluids`]) is left to it once `falls` says of its key that the
    /// fluid has come all the way down. Courses no body draws any more are
    /// let go.'''),
('''        fluid: bool,
    ) -> FallsFrame {''','''        falls: impl Fn(u64) -> bool,
    ) -> FallsFrame {'''),
('''        let mut slots = Vec::new();
''','''        let mut slots = Vec::new();
        let mut every = Vec::new();
'''),
('''            let found = self''','''            let left: Vec<usize> = (river.course.falls().iter().map(|f| f.point))
                .filter(|&point| {
                    let fluid = river.fluids.iter().find(|f| f.0 == point);
                    fluid.is_some_and(|f| falls(f.1)) || dry(&river.course, point)
                })
                .collect();
            let found = self'''),
('''spray, fluid));''','''spray, &left));'''),
('''                    spray,
                    fluid,
                ));''','''                    spray,
                    &left,
                ));'''),
('''            slots.push((i, slot));
''','''            slots.push((i, slot));
            every.push((i, left));
'''),
('''            fluid,
            ..FallsFrame::default()''','''            left: every,
            ..FallsFrame::default()'''),
])
sub(R+'systems/water/fall/curtain.rs',[
('''from outside the curtain. With `brink_only` each ends at its lip, where
/// the water is a fluid's from there on ([`super::fluid`]).
pub(super) fn curtains(jets: &[Jet], brink_only: bool) -> (Vec<CurtainVertex>, Vec<u32>) {''','''from outside the curtain. One paired with `true` ends at its lip, its
/// water a fluid's from there on ([`super::fluid`]).
pub(super) fn curtains(jets: &[(Jet, bool)]) -> (Vec<CurtainVertex>, Vec<u32>) {'''),
('''    for jet in jets {
        let rows = rows(jet, brink_only);''','''    for (jet, brink_only) in jets {
        let rows = rows(jet, *brink_only);'''),
])
sub(R+'systems/water/prepare.rs',[('''        fluid: bool,
''','''        falls: impl Fn(u64) -> bool,
'''),('&quality, view, fluid);','&quality, view, falls);')])
sub(R+'systems/water/fields.rs',[
('''        let courses: Vec<&Arc<og_env::river::River>> = bodies
            .iter()
            .filter_map(|b| match &b.form {
                WaterForm::River(r) => Some(&r.course),
                _ => None,
            })
            .collect();
        let fluid = self.falls_frame.fluid;
        self.rivers
            .retain(|m| m.fluid == fluid && courses.iter().any(|c| m.fits(c)));
        for c in courses {
            if let Some(mesh) = self.rivers.iter_mut().find(|m| m.fits(c)) {
''','''        // Each river's course, and the lips its own surface runs to.
        let courses: Vec<(&Arc<og_env::river::River>, Vec<usize>)> = bodies
            .iter()
            .enumerate()
            .filter_map(|(i, b)| match &b.form {
                WaterForm::River(r) => {
                    let left = self.falls_frame.left(i).iter().copied();
                    Some((&r.course, left.filter(|&p| r.course.resolves(p)).collect()))
                }
                _ => None,
            })
            .collect();
        self.rivers
            .retain(|m| courses.iter().any(|(c, lips)| m.lips == *lips && m.fits(c)));
        for (c, lips) in courses {
            if let Some(mesh) = self.rivers.iter_mut().find(|m| m.fits(c)) {
'''),
('c.clone(), fluid));','c.clone(), lips));'),
])
sub(R+'systems/water/river.rs',[
('''run upstream of the lip (at the lip where the water is solved to it
    /// and falls as a `fluid`), each''','''run upstream of the lip (at the lip where it is one of `lips`), each'''),
('fn of(river: &River, fluid: bool) -> Course {','fn of(river: &River, lips: &[usize]) -> Course {'),
('if !(fluid && river.resolves(seg)) {','if !lips.contains(&seg) {'),
('''    /// Whether its falls are fluids.
    pub fluid: bool,''','''    /// The falls it runs to the lip of, its water solved to there and no
    /// curtain taking it.
    pub lips: Vec<usize>,'''),
('''        fluid: bool,
    ) -> RiverMesh {''','''        lips: Vec<usize>,
    ) -> RiverMesh {'''),
('Course::of(&course, fluid)','Course::of(&course, &lips)'),
('''            course,
            fluid,
''','''            course,
            lips,
'''),
])
sub(R+'systems/water/disturbance.rs',[('''            super::body::WaterForm::River(r) => {
                r.course.falls().into_iter().map(super::fall::key).collect()
            }
''','''            super::body::WaterForm::River(r) => r.fluids.iter().map(|f| f.1).collect(),
''')])
sub(R+'graph/nodes/prepare_effects.rs',[('''        // A fall's water in the air is a fluid where the device simulates them.
        let fall_fluids = self.world.visual_fluids.is_some()
            && scene
                .world
                .fluids_3d
                .iter()
                .any(|f| f.visual.as_ref().is_some_and(|v| v.lip.is_some()));
''','''        let fluids = self.world.visual_fluids.as_ref();
'''),('''                fall_fluids,
''','''                |fall| fluids.is_some_and(|f| f.falls(fall)),
''')])
for p in ['systems/water/reflection.rs','systems/water/shore.rs']:
    s=open(R+p).read()
    s=s.replace('RiverForm { course, mist: 0.0 }','RiverForm { course, mist: 0.0, fluids: Vec::new() }').replace('            mist: 0.0,\n        }),','            mist: 0.0,\n            fluids: Vec::new(),\n        }),')
    open(R+p,'w').write(s)
sub(R+'renderer/render/water_fluids.rs',[('''                mist: 1.0,
''','''                mist: 1.0,
                fluids: Vec::new(),
'''),('let f = crate::fall_fluids(&body, -Vec3::Y * 9.81).remove(0);','let mut choice = crate::FallFluids::default();\n        let f = choice.draw(&mut [body], -Vec3::Y * 9.81, Vec3::ZERO).remove(0);')])
sub('crates/og-tests/src/review/water/forms.rs',[('            mist: 1.0,\n','            mist: 1.0,\n            fluids: Vec::new(),\n')])
p='crates/og-runtime/src/present/atmosphere/water.rs'
s=open(p).read()
assert s.count('mist: river.mist.max(0.0),')==2
s=re.sub(r'( +)mist: river\.mist\.max\(0\.0\),',lambda m:m.group(0)+'\n'+m.group(1)+'fluids: Vec::new(),',s)
open(p,'w').write(s)
sub('crates/og-runtime/src/present/atmosphere/fluid.rs',[
('''        scene, draw, ids, ..
''','''        scene,
        draw,
        ids,
        atmo,
        ..
'''),
('''    // A river's falls: their water in the air, under the world's gravity.
''','''    // The rivers' falls: their water in the air, under the world's gravity.
'''),
('''    for body in &scene.world.water {
        scene
            .world
            .fluids_3d
            .extend(og_render::fall_fluids(body, gravity));
    }
''','''    let eye = scene.frame.camera.position;
    scene.world.fluids_3d = atmo.falls.draw(&mut scene.world.water, gravity, eye);
'''),
('''    scene.world.fluids_3d.clear();
''',''),
])
sub('crates/og-runtime/src/present/atmosphere.rs',[('''    soft_material: Option<MaterialHandle>,
''','''    soft_material: Option<MaterialHandle>,
    /// Which of the rivers' falls are fluids.
    falls: og_render::FallFluids,
''')])
