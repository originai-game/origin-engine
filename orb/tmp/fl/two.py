p='crates/og-render-data/src/particles/cpu.rs'
s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a); s=s.replace(a,b)
i=s.index("impl ColliderMotion {"); j=s.index("/// How far off a triangle mesh's faces a point is held, and how far")
s=s[:i]+'''impl ColliderMotion {
    /// Where the point of the collider that was at `p` `seconds` ago is now
    /// (`collider_carried` in scene_colliders.wgsl).
    pub fn carry(&self, p: Vec3, seconds: f32) -> Vec3 {
        let from = p - (self.about - self.linear * seconds);
        let spin = self.angular.length() * seconds;
        let axis = self.angular.normalize_or_zero();
        self.about + og_core::math::quat_from_axis_angle(axis, spin) * from
    }
}

'''+s[j:]
i=s.index("    /// Calls `meet` with each collider about"); j=s.index("impl<'a> PreparedCollider<'a> {\n    /// `c` where `at`")
s=s[:i]+'''    /// The shapes of the stands about the segment `a`..`b`.
    fn near(&self, a: Vec3, b: Vec3) -> Vec<PreparedCollider<'a>> {
        (self.stands.iter())
            .flat_map(|stand| Self::places(stand, a, b))
            .collect()
    }

    fn places(
        (stand, transform, inv, _): &(&'a Stand, Mat4, Mat4, Option<ColliderMotion>),
        a: Vec3,
        b: Vec3,
    ) -> Vec<PreparedCollider<'a>> {
        (stand.near(inv, a.min(b), a.max(b)))
            .map(|k| {
                let at = stand.shape().placed(&(*transform * stand.place(k)));
                PreparedCollider::of(stand.shape(), &at)
            })
            .collect()
    }

    /// Where the surface that swept over a point at `at` in the last `came`
    /// seconds has taken it, and the outward normal there. A point does the
    /// same past a collider that stands where it is now as from where the
    /// collider would have carried it to `at`.
    fn passed(&self, at: Vec3, came: f32) -> Option<(Vec3, Vec3)> {
        let mut most: Option<(Vec3, Vec3)> = None;
        let mut pass = |collider: &PreparedCollider<'_>, from: Vec3| {
            // One inside all along, or behind an open sheet, is let go.
            if collider.hit(from, from).is_some() {
                return;
            }
            if let Some((t, n)) = collider.sweep(from, at) {
                let to = from + (at - from) * t;
                if most.is_none_or(|(most, _)| to.distance_squared(at) > most.distance_squared(at))
                {
                    most = Some((to, n));
                }
            }
        };
        for (collider, moves) in &self.each {
            if let Some(m) = moves {
                pass(collider, m.carry(at, came));
            }
        }
        for stand in &self.stands {
            if let Some(m) = &stand.3 {
                let from = m.carry(at, came);
                for collider in Self::places(stand, from, at) {
                    pass(&collider, from);
                }
            }
        }
        most
    }
}

'''+s[j:]
i=s.index("/// How far off a surface a particle at `at` is held (m)"); j=s.index("/// The turbulence's lattice at the render origin")
s=s[:i]+'''/// How far off a surface a particle at `at` is held (m): one held on it could
/// start its next step past it by rounding, and would be let go. A
/// millimetre, and from 2 km out what the few roundings of a step come to.
fn skin(at: Vec3) -> f32 {
    (at.abs().max_element() * 4.0 * f32::EPSILON).max(1e-3)
}

/// The farthest a surface that sweeps over a particle in a step takes it (m):
/// one that goes farther was put elsewhere.
const CARRY: f32 = 1.0;

/// Where a particle at `p` is after the solids have moved and before it does:
/// on the surface that swept over it, `passed` tells where. Told by how deep
/// it is, a drop just under a ceiling's open sheet would be too
/// (`carry` in particles_sim.wgsl).
fn carry(passed: impl Fn(Vec3) -> Option<(Vec3, Vec3)>, p: Vec3, local: Option<Mat4>) -> Vec3 {
    let at = local.map_or(p, |m| m.transform_point3(p));
    let Some((to, n)) = passed(at).filter(|(to, _)| to.distance(at) <= CARRY) else {
        return p;
    };
    let to = to + n * skin(to);
    local.map_or(to, |m| m.inverse().transform_point3(to))
}

/// The collision response of a step from `before` to `pos` (the contract
/// `bounce_off_colliders` in particles_sim.wgsl follows): the earliest
/// collider the segment from `before` to `pos` enters from outside bounces
/// it (one it started inside lets it leave, the others still meet it), then
/// it is held out of every collider.
fn collide(
    colliders: &Prepared<'_>,
    c: ParticleCollision,
    before: Vec3,
    pos: &mut Vec3,
    vel: &mut Vec3,
    dt: f32,
) -> (bool, bool) {
    let way = *pos - before;
    let length = way.length();
    if length <= f32::EPSILON {
        return (false, false);
    }
    let skin = skin(before);
    // One that would end within the skin has come to the surface.
    let reach = (length + skin) / length;
    let end = before + way * reach;
    let mut best: Option<(f32, Vec3)> = None;
    let near = colliders.near(before, end);
    for collider in colliders.each.iter().map(|(c, _)| c).chain(&near) {
        if collider.hit(before, before).is_some() {
            continue;
        }
        let hit = collider
            .sweep(before, end)
            .or_else(|| collider.hit(before, end).map(|n| (1.0, n)));
        let Some((t, n)) = hit else {
            continue;
        };
        let t = (t * reach).min(1.0);
        if vel.dot(n) < 0.0 && best.is_none_or(|(bt, _)| t < bt) {
            best = Some((t, n));
        }
    }
    let Some((t, n)) = best else {
        return (false, false);
    };
    let vn = vel.dot(n);
    let normal_part = n * vn;
    *vel = (*vel - normal_part) * (1.0 - c.friction) - normal_part * c.bounce;
    let mut at = before + way * t + n * skin + *vel * (dt * (1.0 - t));
    let near = colliders.near(at, at);
    for other in colliders.each.iter().map(|(c, _)| c).chain(&near) {
        if let Some(out) = other.push_out(at) {
            at = out + (out - at).normalize_or_zero() * skin;
        }
    }
    *pos = at;
    (true, -vn > IMPACT_SPEED)
}

'''+s[j:]
r('''        let mut inside = false;
        Prepared::of(std::slice::from_ref(self), &[])
            .along(p, p, 0.0, |c, _, _| inside |= c.hit(p, p).is_some());
        inside
''','''        let c = Prepared::of(std::slice::from_ref(self), &[]);
        let near = c.near(p, p);
        (c.each.iter().map(|(c, _)| c).chain(&near)).any(|c| c.hit(p, p).is_some())
''')
r('''        let mut out = None;
        Prepared::of(std::slice::from_ref(self), &[])
            .along(p, p, 0.0, |c, _, _| out = out.or_else(|| c.push_out(p)));
        out
''','''        let c = Prepared::of(std::slice::from_ref(self), &[]);
        let near = c.near(p, p);
        (c.each.iter().map(|(c, _)| c).chain(&near)).find_map(|c| c.push_out(p))
''')
r('''    dt: f32,
    came: f32,
    local: Option<Mat4>,
) -> (bool, bool) {
    match''','''    dt: f32,
    local: Option<Mat4>,
) -> (bool, bool) {
    match''')
r("vel, dt, came),","vel, dt),")
r("&mut v, dt, came);","&mut v, dt);")
r("&mut vel, dt, came, local);","&mut vel, dt, local);")
r('''    let born = pos - vel * age;
''','''    let born = pos - vel * age;
    let from = carried(e, colliders, born, came, local);
    pos += from - born;
''')
r("meet(e, colliders, born, &mut pos, &mut vel, age, came, local);","meet(e, colliders, from, &mut pos, &mut vel, age, local);")
r('''/// What a particle met on the way it has come since''','''/// [`carry`] for a particle of `e` that meets colliders.
fn carried(
    e: &ParticleEmitter,
    colliders: &Prepared<'_>,
    p: Vec3,
    came: f32,
    local: Option<Mat4>,
) -> Vec3 {
    let flat = local.is_some_and(|m| m.determinant() == 0.0);
    if e.collision.is_none() || came == 0.0 || flat {
        return p;
    }
    carry(|at| colliders.passed(at, came), p, local)
}

/// What a particle met on the way it has come since''')
# integrate start
i=s.index("    let mut pos = Vec3::from_slice(&p.pos_age[..3]);\n    let mut vel = Vec3::from_slice(&p.vel_life[..3]);\n    vel += e.gravity")
s=s[:i]+"    let pos = Vec3::from_slice(&p.pos_age[..3]);\n    let mut pos = carried(e, colliders, pos, came, local);\n"+s[i+len("    let mut pos = Vec3::from_slice(&p.pos_age[..3]);\n"):]
open(p,'w').write(s)

p='crates/og-render/src/particles/particles_gpu/prepare.rs'
s=open(p).read()
r('''            let colliders: &[crate::particles::SceneCollider] = if e.collision.is_some()
                || subs.iter().flatten().any(|ce| ce.collision.is_some())
            {
                &scene.world.colliders
            } else {
                &[]
            };''','''            let colliders: Colliders<'_> = if e.collision.is_some()
                || subs.iter().flatten().any(|ce| ce.collision.is_some())
            {
                (&scene.world.colliders, &scene.world.collider_motion)
            } else {
                (&[], &[])
            };''')
open(p,'w').write(s)
p='crates/og-render/src/particles/particles_gpu/cpu_plan.rs'
s=open(p).read()
r("    colliders: &[crate::particles::SceneCollider],","    colliders: Colliders<'_>,")
r("    pub colliders: &'a [crate::particles::SceneCollider],","    pub colliders: Colliders<'a>,")
r("            colliders: &[],","            colliders: (&[], &[]),")
open(p,'w').write(s)
