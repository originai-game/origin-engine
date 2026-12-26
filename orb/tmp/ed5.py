exec(open('/tmp/ed1.py').read().split("R='crates/'")[0])
p='crates/og-render/src/systems/cover/clear.rs'
sub(p,[
("(Self::River(a), Self::River(b)) => Arc::ptr_eq(a, b) || a == b,","(Self::River(a), Self::River(b)) => Arc::ptr_eq(a, b) || a.same_course(b),"),
("RestingWater::River(course) => course.at(at).map(|p| p.level),","RestingWater::River(course) => course.course_level(at),"),
("//! shore. A river is its course's level at each point (its slope\n//! followed),","//! shore. A river is its course's level at each point (its slope\n//! followed, not the water running in it),"),
])
s=open(p).read()
s+='''
/// A river runs on every tick, and the cover beside it stays as it is.
#[test]
fn a_running_river_clears_what_its_course_does() {
    use og_env::river::River;
    let points = [Vec3::ZERO, Vec3::X * 8., Vec3::new(12., -0.4, 6.)];
    let river = River::new(&points, 3., 2.).unwrap();
    let mut later = river.clone();
    for _ in 0..60 {
        later.advance(1. / 60.);
    }
    assert_ne!(later, river);
    let inputs = |river| Inputs {
        model: Mat4::IDENTITY,
        layout: TerrainLayout {
            size: Vec2::splat(32.),
            columns: 65,
            rows: 65,
            ..TerrainLayout::default()
        },
        waters: vec![(Mat4::IDENTITY, RestingWater::River(Arc::new(river)))],
        clearings: Vec::new(),
    };
    let (first, second) = (inputs(river), inputs(later));
    assert_eq!(first, second);
    let clear = build(&first);
    assert!(clear.water.levels.iter().any(|l| *l != DRY));
    assert_eq!(clear, build(&second));
}
'''
open(p,'w').write(s)
sub('crates/og-env/src/river.rs',[("""    /// Deposit horizontal impulse divided""","""    /// How high the course itself runs over frame point `p` (xz), whatever
    /// water is in it: None outside it.
    pub fn course_level(&self, p: Vec2) -> Option<f32> {
        let (_, point) = self.project(p, 0..self.points.len() - 1)?;
        Some(point.level)
    }

    /// Deposit horizontal impulse divided""")])
