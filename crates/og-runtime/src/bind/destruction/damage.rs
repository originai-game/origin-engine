//! Damage: the tick's hits gathered, a prop broken by them, and the stress
//! solver breaking what can no longer hold itself up.

use super::*;
use og_physics::destruction::stress::AngLin6;

/// A hit that breaks pieces off drives them on: its prop, its point, the
/// striker's direction, impactRadius, the impulse past the threshold and
/// its closing speed.
pub(super) type Strike = (u64, Vec3, Vec3, f32, f32, f32);

/// The tick's hits: what each prop takes, the bursts they make, the
/// strikes and the explosions.
pub(super) struct Gathered {
    pub(super) hits: BTreeMap<u64, Hits>,
    pub(super) bursts: Vec<(u64, Vec3, f32)>,
    pub(super) strikes: Vec<Strike>,
    pub(super) explosions: Vec<Explosion>,
}

/// The hits: impacts, then the calls in the order made.
#[allow(clippy::too_many_arguments)]
pub(super) fn gather_hits(
    ctx: &SystemContext<'_>,
    m: &ModuleState,
    l: &Ls,
    st: &mut State,
    assets: &Assets,
    settings: &BTreeMap<u64, Settings>,
    poses: &Poses,
    t: &Clock,
) -> og_core::Result<Gathered> {
    let mut hits: BTreeMap<u64, Hits> = BTreeMap::new();
    let mut bursts = Vec::new();
    let mut owner = BTreeMap::new();
    let mut compounds = std::collections::BTreeSet::new();
    for (&k, p) in &st.props {
        if !p.placed {
            owner.insert(k, (k, usize::MAX));
        }
        for (i, &e) in p.entities.iter().enumerate().filter(|&(_, &e)| e != 0) {
            owner.insert(e, (k, i));
            if p.body[i] != 0 && p.body[i] != e {
                compounds.insert(p.body[i]);
            }
        }
    }
    let mut started = std::collections::BTreeSet::new();
    let mut strikes: Vec<Strike> = Vec::new();
    for ev in ctx.events_bytes(l.collision.0)? {
        let v: record::CollisionStarted = row(&l.collision.1, &ev)?;
        let point = v.point;
        // Two bodies meeting hand over their closing speed times their
        // reduced mass. The solver's impulse is another thing: for a fast
        // body that of a speculative step (rapier opens the contact before
        // they touch, and that step barely pushes), and for one that bears
        // a load its weight too, which is the stress solver's to judge. It
        // stands in only where a mass is not known.
        let (ea, eb) = (v.a, v.b);
        let closing = v.relative_velocity.dot(v.normal).max(0.0);
        let (reduced_a, reduced_b) = (
            mass_of(ctx, l, &st.props, assets, settings, ea),
            mass_of(ctx, l, &st.props, assets, settings, eb),
        );
        let reduced = match (reduced_a, reduced_b) {
            (Mass::Finite(a), Mass::Finite(b)) => Some(a * b / (a + b)),
            (Mass::Finite(m), Mass::Infinite) | (Mass::Infinite, Mass::Finite(m)) => Some(m),
            _ => None,
        };
        let impulse = reduced.map_or(v.impulse, |m| closing * m);
        let mut seen = None;
        for (side, of) in [("a", ea), ("b", eb)] {
            let Some(&(k, _)) = owner.get(&of) else {
                continue;
            };
            started.insert((ea.min(eb), ea.max(eb)));
            if seen == Some(k) {
                continue;
            }
            seen = Some(k);
            let s = &settings[&k];
            let amount = impulse - s.threshold;
            if amount > 0.0 && point.is_finite() {
                // The striker's motion through the prop: a's velocity
                // relative to b, turned round when the prop is a.
                // Only a prop that stood still gives the pieces it loses
                // the hit's push: a moving one's answer to the hit is
                // already in its velocity, which its pieces inherit.
                let me = if side == "a" {
                    (ea, reduced_a)
                } else {
                    (eb, reduced_b)
                };
                if matches!(me.1, Mass::Infinite) {
                    let rel = v.relative_velocity * if side == "b" { 1.0 } else { -1.0 };
                    let along = v.normal * if side == "b" { 1.0 } else { -1.0 };
                    strikes.push((k, point, rel.normalize_or(along), s.radius, amount, closing));
                }
                let hit = hits.entry(k).or_default();
                hit.impact_energy += 0.5 * closing * amount;
                hit.damage.push((
                    Damage {
                        point,
                        min_radius: s.radius / 3.0,
                        max_radius: s.radius,
                        amount,
                    },
                    CAUSE_IMPACT,
                    Vec::new(),
                ));
                bursts.extend(
                    [s.hit_fx, s.hit_vfx]
                        .into_iter()
                        .filter(|&h| h != 0)
                        .map(|h| (h, point, 1.)),
                );
            }
        }
    }
    // The first impulse belongs to impact damage. Subsequent steps apply
    // the pair's resultant at its centre of pressure, in the chunk frame.
    let mut loads: BTreeMap<u64, Vec<(u32, AngLin6)>> = BTreeMap::new();
    if t.res.contact_load > 0.
        && !owner.is_empty()
        && let Some(ph) = physics(m)
    {
        for touch in ph.contacts_for(&|e| {
            // A loose, single chunk has no joints left to stress.
            owner.get(&e.to_bits()).is_some_and(|&(k, i)| {
                let p = &st.props[&k];
                i < p.inst.shattered.len() && (p.body[i] == 0 || compounds.contains(&p.body[i]))
            })
        }) {
            let (e, other) = (touch.collider.to_bits(), touch.other.to_bits());
            let (k, i) = owner[&e];
            let p = &st.props[&k];
            // Only external loads: a prop's separating pieces still make
            // collision impulses against its own broken faces. Loose islands
            // already have upward reactions from supports_of.
            if started.contains(&(e.min(other), e.max(other)))
                || owner
                    .get(&other)
                    .is_some_and(|&(other_key, _)| other_key == k)
                || !ctx.is_alive(touch.other)
                || !ctx.is_alive(touch.other_body)
                || (p.body[i] != 0 && touch.normal.dot(t.gravity) < 0.)
            {
                continue;
            }
            let Some((centre, rotation, _)) = poses[&k][i] else {
                continue;
            };
            let force = (touch.normal * touch.force + touch.friction) * t.res.contact_load;
            if force == Vec3::ZERO {
                continue;
            }
            let list = loads.entry(k).or_default();
            if list.last().is_none_or(|&(c, _)| c != i as u32) {
                list.push((i as u32, Default::default()));
            }
            let load = &mut list.last_mut().unwrap().1;
            load.lin += rotation.inverse() * force;
            load.ang += rotation.inverse() * (touch.point - centre).cross(force);
        }
    }
    for (&k, p) in &mut st.props {
        p.inst.set_contacts(loads.remove(&k).unwrap_or_default());
    }
    let mut explosions: Vec<Explosion> = Vec::new();
    for op in std::mem::take(&mut st.ops) {
        match op {
            Op::Damage {
                entity,
                point,
                radius,
                inner,
                amount,
                impulse,
            } => {
                if let Some(s) = settings.get(&entity)
                    && st.props.contains_key(&entity)
                {
                    let point = Vec3::from(point);
                    let push = Vec3::from(impulse);
                    if push != Vec3::ZERO {
                        let dir = push.normalize();
                        strikes.push((entity, point, dir, radius, push.length(), f32::INFINITY));
                    }
                    hits.entry(entity).or_default().damage.push((
                        Damage {
                            point,
                            min_radius: inner,
                            max_radius: radius,
                            amount,
                        },
                        CAUSE_DAMAGE,
                        Vec::new(),
                    ));
                    bursts.extend(
                        [s.hit_fx, s.hit_vfx]
                            .into_iter()
                            .filter(|&h| h != 0)
                            .map(|h| (h, point, 1.)),
                    );
                }
            }
            Op::Explode {
                point,
                radius,
                inner,
                damage,
                impulse,
                occlusion,
            } => {
                let point = Vec3::from(point);
                let q = if occlusion {
                    physics(m).and_then(|p| p.tick_query().ok())
                } else {
                    None
                };
                let mut hidden = std::collections::BTreeSet::new();
                let mut hidden_bonds = std::collections::BTreeSet::new();
                for (&k, p) in &st.props {
                    let a = &assets[&p.asset];
                    // World-space bounds include every live chunk, not just
                    // the model's original frame after it has fractured.
                    let mut lo = Vec3::splat(f32::MAX);
                    let mut hi = Vec3::splat(f32::MIN);
                    for (c, ps) in a.chunks.iter().zip(&poses[&k]) {
                        if let Some(ps) = ps {
                            for &v in &c.hull {
                                let v = ps.0 + ps.1 * (ps.2 * v);
                                lo = lo.min(v);
                                hi = hi.max(v);
                            }
                        }
                    }
                    if lo.cmpgt(hi).any()
                        || (point.clamp(lo, hi) - point).length_squared() > radius * radius
                    {
                        continue;
                    }
                    let mut exposed = vec![true; a.chunks.len()];
                    if let Some(q) = &q {
                        for (c, ps) in poses[&k].iter().enumerate() {
                            let Some(ps) = ps else {
                                continue;
                            };
                            let delta = ps.0 - point;
                            let distance = delta.length();
                            if distance <= 1e-5 {
                                continue;
                            }
                            let hit = q.raycast(&og_physics::RaycastDesc {
                                origin: point,
                                direction: delta / distance,
                                max_distance: distance,
                                ..Default::default()
                            })?;
                            if hit.is_some_and(|h| {
                                h.entity.to_bits() != p.entities[c]
                                    && h.entity.to_bits() != k
                                    && (p.body[c] == 0 || h.body.to_bits() != p.body[c])
                            }) {
                                exposed[c] = false;
                                hidden.insert((k, c as u32));
                                // A child born during this blast inherits its
                                // parent's cover, not an untested open ray.
                                let (first, count) = a.chunks[c].children;
                                for child in first..first + count {
                                    hidden.insert((k, child));
                                }
                            }
                        }
                    }
                    for (b, bond) in a.bonds.iter().enumerate() {
                        if hidden.contains(&(k, bond.a)) && hidden.contains(&(k, bond.b)) {
                            hidden_bonds.insert((k, b as u32));
                        }
                    }
                    hits.entry(k).or_default().damage.push((
                        Damage {
                            point,
                            min_radius: inner,
                            max_radius: radius,
                            amount: damage,
                        },
                        CAUSE_EXPLOSION,
                        exposed,
                    ));
                }
                explosions.push(Explosion {
                    point,
                    inner,
                    radius,
                    impulse,
                    hidden,
                    hidden_bonds,
                });
            }
            Op::Fracture { entity } => {
                if st.props.contains_key(&entity) {
                    hits.entry(entity).or_default().fracture = true;
                }
            }
        }
    }
    Ok(Gathered {
        hits,
        bursts,
        strikes,
        explosions,
    })
}

/// What the props' breaking made this tick.
#[derive(Default)]
pub(super) struct Broken {
    /// og.Fractured, encoded, sent at the end.
    pub(super) events: Vec<Vec<u8>>,
    /// Bodies made this run and their velocity, inserted at the end (after
    /// the explosions' push).
    pub(super) made: BTreeMap<u64, (Vec3, Vec3)>,
    pub(super) made_poses: BTreeMap<u64, Pose>,
    pub(super) body_com: BTreeMap<u64, Vec3>,
    pub(super) fresh_bodies: Vec<u64>,
    /// Fine pieces broken off this tick, and their mass.
    pub(super) debris: Vec<(Debris, f32)>,
    /// Joints broken this tick that shed grit, and the mass of the piece
    /// beside each (which the blast's push is shared by).
    pub(super) crumbs: Vec<(Crumb, f32)>,
    /// breakFx, hitFx and debris bursts: (emitter, where, emission).
    pub(super) bursts: Vec<(u64, Vec3, f32)>,
    pub(super) break_sites: Vec<std::ops::Range<usize>>,
}

impl Broken {
    // Keep one slot per configured effect per island, in event order.
    // Changing the number of ECS spawns would renumber later bodies.
    pub(super) fn break_at(&mut self, effects: [u64; 2], point: Vec3) {
        let start = self.bursts.len();
        for h in effects {
            if h != 0 && self.bursts.len() < MAX_BURSTS {
                self.bursts.push((h, point, 1.));
            }
        }
        if self.bursts.len() > start {
            self.break_sites.push(start..self.bursts.len());
        }
    }

    fn size_breaks(&mut self, area: f32, joules: f32, multiplier: f32, mixed: u64) {
        let share = multiplier * (area + joules / 10000.) / self.break_sites.len() as f32;
        for range in &self.break_sites {
            for (h, _, amount) in &mut self.bursts[range.clone()] {
                // Full emission already uses all the emitter's particles.
                // Increase projected area instead, never a sound or shake.
                *amount = share.min(if *h == mixed { 1. } else { 4. });
            }
        }
    }
}

#[test]
fn larger_cuts_grow_the_same_bursts_without_scaling_mixed_effects() {
    let mut out = Broken::default();
    out.break_at([1, 2], Vec3::ZERO);
    for (area, multiplier, expected) in [
        (0.25, 1., 0.25_f32),
        (2., 1., 2.),
        (4., 10., 4.),
        (4., 0., 0.),
    ] {
        out.size_breaks(area, 0., multiplier, 2);
        assert_eq!(
            out.bursts,
            [(1, Vec3::ZERO, expected), (2, Vec3::ZERO, expected.min(1.))]
        );
    }
    let mut wall = Broken::default();
    for _ in 0..30 {
        wall.break_at([1, 0], Vec3::ZERO);
    }
    wall.size_breaks(13., 10000., 1., 0);
    assert_eq!(wall.bursts, [(1, Vec3::ZERO, 1.75); 8]);
}

/// One prop's tick: its hits wear its bonds, stress breaks what can no
/// longer hold, broken joints shed grit, and what broke loose becomes
/// bodies (islands) or flies apart (shattered chunks).
#[allow(clippy::too_many_arguments)]
pub(super) fn break_prop(
    ctx: &mut SystemContext<'_>,
    m: &ModuleState,
    l: &Ls,
    t: &Clock,
    at: Breaking<'_>,
    p: &mut Prop,
    h: Hits,
    stress_budget: &mut u64,
    out: &mut Broken,
) -> og_core::Result<()> {
    let (a, s, k) = (at.a, at.s, at.key);
    let frame = pose_of_frame(&p.frame);
    let scale = uniform(frame.2);
    let before = p.inst.bonds.clone();
    let anchors_before = p.inst.anchors.clone();
    let shattered_before = p.inst.shattered.clone();
    let (mut cause, mut shatter) = wear(at, &frame, p, &h, scale);
    solve_stress(
        ctx,
        m,
        l,
        t,
        at,
        &frame,
        p,
        scale,
        stress_budget,
        &mut cause,
        &mut shatter,
    );
    break_masonry(t.tick, t.gravity, at, &frame, p, &before, &mut cause);
    let broken_now: Vec<bool> = (0..before.len())
        .map(|i| before[i] > 0.0 && p.inst.bonds[i] <= 0.0)
        .collect();
    if s.debris != 0 {
        shed_crumbs(t.tick, at, &frame, &broken_now, scale, &mut out.crumbs);
    }
    let changed = broken_now.iter().any(|&b| b)
        || (0..anchors_before.len()).any(|i| anchors_before[i] > 0.0 && p.inst.anchors[i] <= 0.0)
        || p.inst.shattered != shattered_before;
    if !changed {
        return Ok(());
    }
    let cause = cause.unwrap_or(if shatter.is_empty() {
        CAUSE_STRESS
    } else {
        CAUSE_SHATTER
    });
    // A moving prop breaks free: its chunks become entities moving with
    // it, and it loses its own body.
    let mut inherit = (Vec3::ZERO, Vec3::ZERO, frame.0);
    if !p.placed {
        let e = Entity::from_bits(k);
        if let Ok(vb) = ctx.get_bytes(e, l.velocity.0) {
            let v: record::Velocity = row(&l.velocity.1, &vb)?;
            inherit = (
                v.linear,
                v.angular,
                out.body_com.get(&k).copied().unwrap_or(frame.0),
            );
        }
        place(ctx, l, k, p, a, s.mat.density)?;
    }
    p.fractured = true;
    out.break_sites.clear();
    free_islands(
        ctx,
        l,
        t,
        at,
        &frame,
        p,
        scale,
        inherit,
        &broken_now,
        cause,
        out,
    )?;
    shatter_chunks(ctx, l, t, at, p, scale, inherit, &shatter, out)?;
    // Count a new face once, even when both sides become separate islands.
    // Sample equal shares of area so a shower of tiny chips cannot crowd
    // a large fracture out of the tick's burst budget.
    let count = out.break_sites.len();
    if count > 0 {
        let faces =
            a.bonds
                .iter()
                .zip(&broken_now)
                .filter(|(_, fresh)| **fresh)
                .map(|(b, _)| {
                    (
                        b.area,
                        b.a,
                        b.centroid,
                        b.normal.cross(b.section_axis) * b.section_reach[1],
                    )
                })
                .chain(a.chunks.iter().zip(&anchors_before).enumerate().filter_map(
                    |(i, (c, old))| {
                        (*old > 0. && p.inst.anchors[i] <= 0.).then_some((
                            c.anchor_area,
                            i as u32,
                            c.anchor_centroid,
                            Vec3::ZERO,
                        ))
                    },
                ))
                .chain(shatter.iter().map(|&i| {
                    // Child interfaces have no support bonds. Approximate a
                    // cross section by volume divided by the longest span.
                    let c = &a.chunks[i as usize];
                    let span = c
                        .hull
                        .iter()
                        .map(|v| v.abs().max_element())
                        .fold(0., f32::max)
                        * 2.;
                    (c.volume / span.max(1e-6), i, c.centroid, Vec3::ZERO)
                }));
        let area = faces.clone().map(|f| f.0).sum::<f32>();
        let spread = crate::bind::vfx::index(s.break_vfx).is_some_and(|id| {
            lock(&l.effects).get(id).is_some_and(|effect| {
                effect
                    .vfx
                    .elements
                    .iter()
                    .all(|e| matches!(e.kind, og_bundle::vfx::VfxKind::Emitter { .. }))
            })
        });
        out.size_breaks(
            area * scale * scale,
            h.impact_energy,
            t.res.break_emission,
            if spread { 0 } else { s.break_vfx },
        );
        if area > 0. {
            let mut sites = faces.peekable();
            let mut offset = 0.;
            for (i, range) in out.break_sites.iter().enumerate() {
                let target = area * (i as f32 + 0.5) / count as f32;
                while let Some(&(size, chunk, point, reach)) = sites.peek() {
                    if offset + size >= target {
                        let point = point + reach * ((target - offset) / size - 0.5);
                        let at = place_chunk(at, &frame, chunk, point);
                        for (h, pos, _) in &mut out.bursts[range.clone()] {
                            if *h == s.break_fx || spread {
                                *pos = at;
                            }
                        }
                        break;
                    }
                    offset += size;
                    sites.next();
                }
            }
        }
    }
    Ok(())
}

/// The stress solver on what stands (when something changed) and, every
/// REST_EVERY ticks, on each loose island at rest on what it rests on.
#[allow(clippy::too_many_arguments)]
pub(super) fn solve_stress(
    ctx: &SystemContext<'_>,
    m: &ModuleState,
    l: &Ls,
    t: &Clock,
    at: Breaking<'_>,
    frame: &Pose,
    p: &mut Prop,
    scale: f32,
    stress_budget: &mut u64,
    cause: &mut Option<u32>,
    shatter: &mut Vec<u32>,
) {
    let (a, s, pose) = (at.a, at.s, at.pose);
    let (tick, gravity) = (t.tick, t.gravity);
    let iterations = t.res.stress_iterations;
    let anchors = p.anchors;
    let dirty = p.inst.dirty;
    if anchors && p.inst.dirty {
        let islands = islands_of(&p.inst, a, anchors);
        let down = frame.1.inverse() * gravity;
        let n = p.inst.stress(
            a,
            &islands,
            &[],
            down,
            scale,
            &s.mat,
            iterations,
            stress_budget,
        );
        if n > 0 && cause.is_none() {
            *cause = Some(CAUSE_STRESS);
        }
    } else {
        p.inst.dirty = false;
    }
    // A loose island at rest is solved on what it rests on: what spans
    // a hole between two piers bends, and breaks over it, where a
    // rigid compound would lie across them as a lintel. One at rest
    // with nothing under it is wedged by its sides (blocks jammed
    // between piers into a flat arch, which loose masonry never holds:
    // its corners crush): it crumbles, into its pieces.
    if (dirty || tick.is_multiple_of(REST_EVERY))
        && let Some(q) = physics(m).and_then(|ph| ph.tick_query().ok())
    {
        let held = p.inst.dirty;
        for isl in islands_of(&p.inst, a, anchors)
            .into_iter()
            .filter(|i| !i.anchored)
        {
            let body = p.body[isl.chunks[0] as usize];
            if body == 0 || isl.chunks.iter().any(|&c| p.body[c as usize] != body) {
                continue;
            }
            let speed = ctx
                .get_bytes(Entity::from_bits(body), l.velocity.0)
                .ok()
                .and_then(|vb| row::<record::Velocity>(&l.velocity.1, &vb).ok())
                .map_or(0.0, |v| v.linear.length());
            // Moving or not, what rests on something is solved on it: a
            // long run of loose courses pivoting off a pier is a
            // cantilever, and cracks at the pivot as it swings rather
            // than turning away whole like a plank.
            if speed > REST_SPEED && isl.chunks.len() < 2 {
                continue;
            }
            let supports = supports_of(&q, a, pose, &isl.chunks, body, gravity);
            if supports.is_empty() {
                if speed > REST_SPEED {
                    continue;
                }
                let freed = isl.chunks.iter().map(|&c| p.loose[c as usize]).min();
                if freed.is_some_and(|t| tick.saturating_sub(t) >= WEDGED_AFTER) {
                    crumble(a, &mut p.inst, &isl.chunks, shatter);
                    cause.get_or_insert(CAUSE_STRESS);
                }
                continue;
            }
            if isl.chunks.len() < 2 {
                continue;
            }
            let Some(root) = pose[isl.chunks[0] as usize] else {
                continue;
            };
            let n = p.inst.stress(
                a,
                std::slice::from_ref(&isl),
                &supports,
                root.1.inverse() * gravity,
                scale,
                &s.mat,
                iterations,
                stress_budget,
            );
            if n > 0 && cause.is_none() {
                *cause = Some(CAUSE_STRESS);
            }
        }
        p.inst.dirty |= held;
    }
}
