p='crates/og-render-data/src/particles/cpu.rs'
s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
r("        Solids::Shapes(shapes)\n","        Solids::Shapes(shapes, &[])\n",2)
# passed: the shared contract
r('''    /// seconds has taken it, and the outward normal there. A point does the
    /// same past a collider that stands where it is now as from where the
    /// collider would have carried it to `at`.
''','''    /// seconds has taken it, and the outward normal there; of several the
    /// farthest ([`SolidPass`]). A point does the same past a collider that
    /// stands where it is now as from where the collider would have carried
    /// it to `at`.
''')
r('''        let mut most: Option<(Vec3, Vec3)> = None;
        let mut pass =''','''        let mut most: Option<(f32, Vec3, Vec3)> = None;
        let mut pass =''')
r('''                let to = from + (at - from) * t;
                if most.is_none_or(|(most, _)| to.distance_squared(at) > most.distance_squared(at))
                {
                    most = Some((to, n));
                }
''','''                let to = from + (at - from) * t;
                let far = to.distance(at);
                if far <= CARRY && most.is_none_or(|(most, ..)| far > most) {
                    most = Some((far, to, n));
                }
''')
r('''                    pass(&collider, from);
                }
            }
        }
        most
''','''                    pass(&collider, from);
                }
            }
        }
        most.map(|(_, to, n)| (to, n))
''')
# my own skin and carry go
a=s.index("/// How far off a surface a particle at `at` is held (m): one held on it could\n")
b=s.index("/// The collision response of a step from `before` to `pos` (the contract\n")
s=s[:a]+s[b:]
r('''/// How far off a surface a ray found a particle at `at` is held (m): a step''','''/// The farthest a surface that sweeps over a particle in a step takes it (m):
/// one that goes farther was put elsewhere.
const CARRY: f32 = 1.0;

/// How far off a surface a particle at `at` is held (m): a step''')
# collide
r("/// it is held out of any collider it did not start inside.\n","/// it is held out of every collider.\n")
r('''    let first = match solids {
        PreparedSolids::Shapes(colliders) => first_entered(colliders, before, *pos, *vel),
''','''    let first = match solids {
        PreparedSolids::Shapes(colliders) => {
            first_entered(colliders, before, *pos, *vel, skin(before))
        }
''')
r('''            *pos = before + way + rest;
            let near = colliders.near(*pos, *pos);
            for other in colliders.each.iter().chain(&near) {
                if let Some(pushed) = other.push_out(*pos) {
                    *pos = pushed;
                }
            }
''','''            let skin = skin(before);
            let mut at = before + way + n * skin + rest;
            let near = colliders.near(at, at);
            for other in colliders.each.iter().map(|(c, _)| c).chain(&near) {
                if let Some(out) = other.push_out(at) {
                    at = out + (out - at).normalize_or_zero() * skin;
                }
            }
            *pos = at;
''')
r('''/// The earliest of `colliders` a step from `before` to `pos` enters from
/// outside against its velocity `vel`: how far along it, and its normal.
''','''/// The earliest of `colliders` a step from `before` to `pos` enters from
/// outside against its velocity `vel`, or would within `skin` of its end: how
/// far along it, and its normal.
''')
r('''    vel: Vec3,
) -> Option<(f32, Vec3)> {
    let mut best: Option<(f32, Vec3)> = None;
    let near = colliders.near(before, pos);
    for collider in colliders.each.iter().chain(&near) {''','''    vel: Vec3,
    skin: f32,
) -> Option<(f32, Vec3)> {
    let length = before.distance(pos);
    if length <= f32::EPSILON {
        return None;
    }
    let reach = (length + skin) / length;
    let end = before + (pos - before) * reach;
    let mut best: Option<(f32, Vec3)> = None;
    let near = colliders.near(before, end);
    for collider in colliders.each.iter().map(|(c, _)| c).chain(&near) {''')
r('''            .sweep(before, pos)
            .or_else(|| collider.hit(before, pos).map(|n| (1.0, n)));''','''            .sweep(before, end)
            .or_else(|| collider.hit(before, end).map(|n| (1.0, n)));''')
# integrate
r('''    let pos = Vec3::from_slice(&p.pos_age[..3]);
    let mut pos = carried(e, colliders, pos, came, local);
''','''    let mut pos = Vec3::from_slice(&p.pos_age[..3]);
''')
a=s.index("    let (touched, impact) = match (e.collision, local) {\n        (None, _) => (false, false),\n        (Some(c), None) => collide(solids")
b=s.index("    // One that dies on a hit dies on ANY inward contact")
s=s[:a]+"    let (touched, impact) = meet(e, solids, before, &mut pos, &mut vel, dt, local);\n"+s[b:]
a=s.index("/// [`collide`] for a particle of `e`, `local` its space's placement in the")
b=s.index("/// For a slot, the particle index spawned into it by `step`")
m=s[a:b]
m=m.replace("    colliders: &Prepared<'_>,\n    before","    solids: &PreparedSolids<'_>,\n    before").replace("collide(colliders,","collide(solids,")
i=m.index("/// [`carry`] for a particle of `e` that meets colliders.")
m=m[:i]+'''/// What a particle met on the way it has come since it was born within the
/// step, `came` seconds of the solids' own moves. Returns as [`integrate`].
fn arrive(
    e: &ParticleEmitter,
    p: &mut ParticleState,
    solids: &PreparedSolids<'_>,
    came: f32,
    local: Option<Mat4>,
) -> bool {
    let mut vel = Vec3::from_slice(&p.vel_life[..3]);
    let age = p.pos_age[3];
    let way = vel * age;
    let born = Vec3::from_slice(&p.pos_age[..3]) - way;
    p.pos_age = born.extend(age).to_array();
    if let PreparedSolids::Shapes(shapes) = solids
        && e.collision.is_some()
        && came > 0.0
    {
        carry(&|at| shapes.passed(at, came), p, local);
    }
    let from = Vec3::from_slice(&p.pos_age[..3]);
    let mut pos = from + way;
    let (touched, impact) = meet(e, solids, from, &mut pos, &mut vel, age, local);
    let dies = touched && e.collision.is_some_and(|c| c.die);
    p.pos_age = pos
        .extend(if dies { p.vel_life[3] } else { age })
        .to_array();
    p.vel_life = vel.extend(p.vel_life[3]).to_array();
    impact
}

'''
s=s[:a]+m+s[b:]
# advance
r("        let last = self.last_tick;\n","")
r('''            Solids::Shapes(shapes) if needs_colliders => {
                PreparedSolids::Shapes(Prepared::of(shapes))
            }
            Solids::Shapes(_) => PreparedSolids::Shapes(Prepared::of(&[])),''','''            Solids::Shapes(shapes, motion) if needs_colliders => {
                PreparedSolids::Shapes(Prepared::of(shapes, motion))
            }
            Solids::Shapes(..) => PreparedSolids::Shapes(Prepared::of(&[], &[])),''')
r('''        // step and whatever time that takes: a held system stays on its lift.
        if let PreparedSolids::Rays { passed, .. } = &solids
            && !reset
            && self.last_tick.is_some_and(|last| last + 1 == sys.tick)
        {
''','''        // step and whatever time that takes: a held system stays on its lift.
        // Shapes stand where they are now in every tick caught up on, so all
        // their way since the last is behind them by the first.
        let ticks = self.last_tick.filter(|_| !reset);
        let ticks = ticks.map_or(0, |last| sys.tick.saturating_sub(last));
        let came = ticks as f32 / tick_rate;
        let by_shapes = |at: Vec3| match &solids {
            PreparedSolids::Shapes(shapes) => shapes.passed(at, came),
            PreparedSolids::Rays { .. } => None,
        };
        let passed: Option<&SolidPass<'_>> = match &solids {
            PreparedSolids::Shapes(shapes) if ticks > 0 && shapes.move_at_all() => Some(&by_shapes),
            PreparedSolids::Rays { passed, .. } if ticks == 1 => Some(passed),
            _ => None,
        };
        if let Some(passed) = passed {
''')
r('''        // The colliders stand where they are now in every step: all their way
        // since the last tick simulated is the first step's.
        let since = last.filter(|_| !reset);
        let since = since.map_or(0.0, |last| sys.tick.saturating_sub(last) as f32 / tick_rate);
        for (k, step) in steps.iter().enumerate() {
            let dt = step.dt;
            let came = if k == 0 { since } else { 0.0 };
''','''        for (k, step) in steps.iter().enumerate() {
            let dt = step.dt;
''')
r('''                        let hit = age > 0.0 && {
                            let came = came * (age / dt);
                            arrive(e, p, &prepared_colliders, came, placement)
                        };
''','''                        let hit = age > 0.0 && {
                            let came = if k == 0 { came * (age / dt) } else { 0.0 };
                            arrive(e, p, &solids, came, placement)
                        };
''')
r('''    /// The shapes of the stands about the segment `a`..`b`.
''','''    fn move_at_all(&self) -> bool {
        self.each.iter().any(|(_, m)| m.is_some()) || self.stands.iter().any(|s| s.3.is_some())
    }

    /// The shapes of the stands about the segment `a`..`b`.
''')
r('''    /// Like [`Self::advance`], with how the colliders move and an additional
    /// renderer quality emission thinning factor (`quality_thinning`, 0..1)
    /// applied without cloning `e`.
''','''    /// Like [`Self::advance`], with an additional renderer quality emission
    /// thinning factor (`quality_thinning`, 0..1) applied without cloning `e`.
''')
open(p,'w').write(s)
p='crates/og-render-data/tests/particles.rs'
s=open(p).read()
import re
s=re.sub(r'<<<<<<< HEAD\n(.*?)=======\n.*?>>>>>>> [^\n]*\n',r'\1',s,flags=re.S)
s=s.replace("    Attractor, Burst, CpuParticles,","    Attractor, Burst, ColliderMotion, CpuParticles,",1)
open(p,'w').write(s)
