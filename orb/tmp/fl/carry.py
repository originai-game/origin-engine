p='crates/og-render-data/src/particles/cpu.rs'
s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a); s=s.replace(a,b)
r('''/// GPU fluids take the velocity of the collider they meet.
''','''/// Particles, debris and GPU fluids meet it as it moves.
''')
r('''    /// Its spin about that point (rad/s).
    pub angular: Vec3,
}
''','''    /// Its spin about that point (rad/s).
    pub angular: Vec3,
}

impl ColliderMotion {
    /// Where the point of the collider that was at `p` `seconds` ago is now.
    /// From there to where a particle at `p` has come since is its way past
    /// the collider as that stands now: it tells one the collider swept over
    /// from one that was under its surface all along (`collider_carried` in
    /// scene_colliders.wgsl).
    pub fn carried(&self, p: Vec3, seconds: f32) -> Vec3 {
        let from = p - (self.about - self.linear * seconds);
        self.about + og_core::math::quat_from_scaled_axis(self.angular * seconds) * from
    }

    /// How fast the point of it at `p` goes (m/s).
    pub fn velocity(&self, p: Vec3) -> Vec3 {
        self.linear + self.angular.cross(p - self.about)
    }
}
''')
# Prepared
i=s.index("/// The colliders of a step batch.\nstruct Prepared"); j=s.index("impl<'a> PreparedCollider<'a> {\n    /// `c` where `at`")
s=s[:i]+'''/// The colliders of a step batch, and how each moves.
struct Prepared<'a> {
    each: Vec<(PreparedCollider<'a>, Option<ColliderMotion>)>,
    /// The stands, their inverse transforms beside them.
    stands: Vec<(&'a Stand, Mat4, Mat4, Option<ColliderMotion>)>,
}

impl<'a> Prepared<'a> {
    fn of(colliders: &'a [SceneCollider], motion: &[ColliderMotion]) -> Self {
        let mut out = Prepared {
            each: Vec::with_capacity(colliders.len()),
            stands: Vec::new(),
        };
        for (k, c) in colliders.iter().enumerate() {
            let moves = motion.iter().find(|m| m.collider as usize == k).copied();
            match c {
                SceneCollider::Stand { transform, stand } => {
                    out.stands
                        .push((stand, *transform, transform.inverse(), moves));
                }
                _ => out.each.push((PreparedCollider::of(c, c), moves)),
            }
        }
        out
    }

    /// Calls `meet` with each collider about the way of a particle from
    /// `from` to `to`, where that way starts past it as it stands now after
    /// it moved for `came` seconds, and its motion.
    fn along(
        &self,
        from: Vec3,
        to: Vec3,
        came: f32,
        mut meet: impl FnMut(&PreparedCollider<'a>, Vec3, Option<&ColliderMotion>),
    ) {
        let start = |m: &Option<ColliderMotion>| m.map_or(from, |m| m.carried(from, came));
        for (collider, moves) in &self.each {
            meet(collider, start(moves), moves.as_ref());
        }
        for (stand, transform, inv, moves) in &self.stands {
            let from = start(moves);
            for k in stand.near(inv, from.min(to), from.max(to)) {
                let at = stand.shape().placed(&(*transform * stand.place(k)));
                let collider = PreparedCollider::of(stand.shape(), &at);
                meet(&collider, from, moves.as_ref());
            }
        }
    }
}

'''+s[j:]
i=s.index("    /// Whether `p` is in the solid, as a particle that starts there is."); j=s.index("/// The colliders of a step batch, and how")
s=s[:i]+'''    /// Whether `p` is in the solid, as a particle that starts there is.
    pub fn inside(&self, p: Vec3) -> bool {
        let mut inside = false;
        Prepared::of(std::slice::from_ref(self), &[])
            .along(p, p, 0.0, |c, _, _| inside |= c.hit(p, p).is_some());
        inside
    }

    /// Where a particle at `p` is held off the solid; `None` clear of it.
    pub fn push_out(&self, p: Vec3) -> Option<Vec3> {
        let mut out = None;
        Prepared::of(std::slice::from_ref(self), &[])
            .along(p, p, 0.0, |c, _, _| out = out.or_else(|| c.push_out(p)));
        out
    }
}

'''+s[j:]
i=s.index("impl PreparedCollider<'_> {\n    /// Where a particle at `p` inside this collider leaves"); j=s.index("/// The turbulence's lattice at the render origin")
s=s[:i]+'''/// How far off a surface a particle at `at` is held (m): one held on it could
/// start its next step past it by rounding, and would be let go. A
/// millimetre, and from 2 km out what the few roundings of a step come to.
fn skin(at: Vec3) -> f32 {
    (at.abs().max_element() * 4.0 * f32::EPSILON).max(1e-3)
}

/// The collision response of a step from `before` to `pos` (the contract
/// `bounce_off_colliders` in particles_sim.wgsl follows) among colliders that
/// have moved for `came` seconds since it began: the earliest collider the way
/// enters from outside, past it as it stands now, bounces it off as it moves
/// (one it started inside lets it leave, the others still meet it), then it is
/// held out of every collider.
fn collide(
    colliders: &Prepared<'_>,
    c: ParticleCollision,
    before: Vec3,
    pos: &mut Vec3,
    vel: &mut Vec3,
    dt: f32,
    came: f32,
) -> (bool, bool) {
    let skin = skin(before);
    // How far along its way, the normal there, where the way starts and how
    // fast the collider goes.
    let mut best: Option<(f32, Vec3, Vec3, Vec3)> = None;
    colliders.along(before, *pos, came, |collider, from, moves| {
        let way = *pos - from;
        let length = way.length();
        if length <= f32::EPSILON || collider.hit(from, from).is_some() {
            return;
        }
        // One that would end within the skin has come to the surface.
        let reach = (length + skin) / length;
        let end = from + way * reach;
        let hit = collider
            .sweep(from, end)
            .or_else(|| collider.hit(from, end).map(|n| (1.0, n)));
        let Some((t, n)) = hit else {
            return;
        };
        let t = (t * reach).min(1.0);
        let carries = moves.filter(|_| came > 0.0);
        let u = carries.map_or(Vec3::ZERO, |m| m.velocity(from + way * t));
        if (*vel - u).dot(n) < 0.0 && best.is_none_or(|(least, ..)| t < least) {
            best = Some((t, n, from, u));
        }
    });
    let Some((t, n, from, u)) = best else {
        return (false, false);
    };
    let past = *vel - u;
    let vn = past.dot(n);
    let normal_part = n * vn;
    let off = (past - normal_part) * (1.0 - c.friction) - normal_part * c.bounce;
    *vel = u + off;
    let mut at = from + (*pos - from) * t + n * skin + off * (dt * (1.0 - t));
    colliders.along(at, at, 0.0, |collider, _, _| {
        if let Some(out) = collider.push_out(at) {
            at = out + (out - at).normalize_or_zero() * skin;
        }
    });
    *pos = at;
    (true, -vn > IMPACT_SPEED)
}

'''+s[j:]
r('''    dt: f32,
    local: Option<Mat4>,
) -> (bool, bool) {
    match''','''    dt: f32,
    came: f32,
    local: Option<Mat4>,
) -> (bool, bool) {
    match''')
r("collide(colliders, c, before, pos, vel, dt),","collide(colliders, c, before, pos, vel, dt, came),")
r('''            let to = at;
            let met = collide(colliders, c, from, &mut at, &mut v, dt);
            if met.0 || at != to {
''','''            let met = collide(colliders, c, from, &mut at, &mut v, dt, came);
            if met.0 {
''')
r("meet(e, colliders, before, &mut pos, &mut vel, dt, local);","meet(e, colliders, before, &mut pos, &mut vel, dt, came, local);")
r('''    colliders: &Prepared<'_>,
    local: Option<Mat4>,
) -> bool {
    let mut pos''','''    colliders: &Prepared<'_>,
    came: f32,
    local: Option<Mat4>,
) -> bool {
    let mut pos''')
r("meet(e, colliders, born, &mut pos, &mut vel, age, local);","meet(e, colliders, born, &mut pos, &mut vel, age, came, local);")
r('''    colliders: &Prepared<'_>,
    origin: Vec3,''','''    colliders: &Prepared<'_>,
    came: f32,
    origin: Vec3,''')
r('''                            &prepared_colliders,
                            own_origin,''','''                            &prepared_colliders,
                            came,
                            own_origin,''')
r('''                        &prepared_colliders,
                        self.origin,''','''                        &prepared_colliders,
                        came,
                        self.origin,''')
i=s.index("                        let hit = age > 0.0 && arrive("); j=s.index("                        // Its path starts where it is born.")
s=s[:i]+'''                        let hit = age > 0.0 && {
                            let came = came * (age / dt);
                            arrive(e, p, &prepared_colliders, came, placement)
                        };
'''+s[j:]
r("let prepared_colliders = Prepared::of(if needs_colliders { colliders } else { &[] });","let prepared_colliders = Prepared::of(if needs_colliders { colliders } else { &[] }, motion);")
r('''        for step in &steps {
            let dt = step.dt;
''','''        // The colliders stand where they are now in every step: all their way
        // since the last tick simulated is the first step's.
        let since = last.filter(|_| !reset);
        let since = since.map_or(0.0, |last| (sys.tick - last) as f32 / tick_rate);
        for (k, step) in steps.iter().enumerate() {
            let dt = step.dt;
            let came = if k == 0 { since } else { 0.0 };
''')
r('''        let mut steps = std::mem::take(&mut self.steps);
''','''        let mut steps = std::mem::take(&mut self.steps);
        let last = self.last_tick;
''')
r('''            e, sys, tick_rate, points, colliders, subs, events, history, fields, 1.0,
''','''            e,
            sys,
            tick_rate,
            points,
            (colliders, &[]),
            subs,
            events,
            history,
            fields,
            1.0,
''')
r('''    /// Like [`Self::advance`], with an additional renderer quality emission
    /// thinning factor (`quality_thinning`, 0..1) applied without cloning `e`.
''','''    /// Like [`Self::advance`], with how the colliders move and an additional
    /// renderer quality emission thinning factor (`quality_thinning`, 0..1)
    /// applied without cloning `e`.
''')
i=s.index("    pub fn advance_scaled("); j=s.index("        colliders: &[SceneCollider],",i)
s=s[:j]+"        (colliders, motion): (&[SceneCollider], &[ColliderMotion]),"+s[j+len("        colliders: &[SceneCollider],"):]
open(p,'w').write(s)
