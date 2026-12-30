use super::*;

#[derive(Clone, Copy)]
struct Row {
    e: Entity,
    agent: NavAgent,
    pos: Vec3,
    steer: Option<Steering>,
    vel: Option<Velocity>,
    /// Read of those who seek: nobody else asks it.
    filter: Option<NavFilter>,
    crowd: Option<Crowd>,
}

/// An agent as a tick found it, for the next to tell what has changed since.
///
/// An idle agent is stepped by what is here and by who is within its
/// crowd's reach, and by nothing else: when the last tick left it exactly as
/// it was and all of that is the same, this one would too, and need not
/// work it out again. It stays among the rows, so everyone else sees it.
#[derive(Debug)]
pub(super) struct Found {
    e: Entity,
    pos: Vec3,
    agent: NavAgent,
    crowd: Option<Crowd>,
    /// It seeks nothing, steers by nothing and is og.nav's alone to move.
    idle: bool,
    /// The faster of what it may go and what it goes.
    swift: f32,
    /// The time that passed for it, its nav data's edits and frame.
    under: (u32, u64, [u32; 3]),
    /// The tick left it as it found it.
    rests: bool,
}

/// An agent farther than this off the navmesh stands beside it, not on its
/// border: more than rounding puts it there.
const BESIDE_MESH: f32 = 2e-3;
/// How far an agent looks along its next leg before it leaves a corner, and
/// the ticks held there after which it does without.
const AHEAD: f32 = 0.3;
const TURN_ANYWAY: u32 = 60;

/// To the bit: a place is saved so.
fn bits(v: Vec3) -> [u32; 3] {
    v.to_array().map(f32::to_bits)
}

impl Found {
    fn same(&self, o: &Found) -> bool {
        self.idle
            && o.idle
            && bits(self.pos) == bits(o.pos)
            && self.agent == o.agent
            && self.crowd == o.crowd
    }
}

/// Someone who is not as they were: where, how far round them that could
/// matter besides the other's own reach, and [`Found::swift`].
struct Stir {
    at: Vec2,
    round: f32,
    swift: f32,
}

/// Which agents this tick would leave as they are, `before` being the last
/// tick's.
fn at_rest(before: &[Found], now: &[Found], plane: Plane) -> Vec<bool> {
    let mut stirs: Vec<Stir> = (before.iter().zip(now))
        .filter(|(b, n)| !b.same(n))
        .map(|(b, n)| Stir {
            at: plane.to_plane(n.pos),
            // Where it was, too.
            round: b.agent.radius.max(n.agent.radius).max(0.0)
                + plane.to_plane(n.pos).distance(plane.to_plane(b.pos)),
            swift: b.swift.max(n.swift),
        })
        .collect();
    stirs.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
    let most = |f: fn(&Stir) -> f32| stirs.iter().map(f).fold(0.0f32, f32::max);
    let (round, swift) = (most(|s| s.round), most(|s| s.swift));
    (before.iter().zip(now))
        .map(|(b, n)| {
            if !(b.rests && b.under == n.under && b.same(n)) {
                return false;
            }
            let Some(c) = n.crowd else {
                return true;
            };
            let p = plane.to_plane(n.pos);
            // As far as crowd_velocity looks, and a little for rounding.
            let reach = |round: f32, swift: f32| {
                let own = n.agent.radius.max(0.0) + round;
                (own + c.horizon.max(0.0) * (n.agent.speed.max(0.0) + swift)) * 1.001 + 0.01
            };
            let far = reach(round, swift);
            if !far.is_finite() {
                return false;
            }
            let first = stirs.partition_point(|s| s.at.x < p.x - far);
            (stirs[first..].iter())
                .take_while(|s| s.at.x <= p.x + far)
                .all(|s| s.at.distance(p) > reach(s.round, s.swift))
        })
        .collect()
}

/// The tick's start-of-tick state crowd agents solve from.
struct CrowdView<'a> {
    rows: &'a [Row],
    positions: &'a [Vec2],
    velocities: &'a [Vec2],
    /// The place each seeks next: its path's next corner, or its target
    /// without a path.
    bound: &'a [Vec2],
    /// Whether that is a link's start.
    enters: &'a [bool],
    index: &'a og_ecs::SpatialHash,
    /// The rows by entity, sorted.
    at: &'a [(u64, usize)],
    max_radius: f32,
    max_speed: f32,
}

/// Agent `i`'s ORCA velocity for `preferred`: its `c.neighbours` nearest
/// agents within reach of its horizon, and on a navmesh the walls within
/// reach of its obstacle horizon.
#[allow(clippy::too_many_arguments)]
fn crowd_velocity(
    view: &CrowdView<'_>,
    i: usize,
    c: &Crowd,
    preferred: Vec2,
    speed: f32,
    mesh: Option<(&NavMesh, PolyRef, Vec3)>,
    plane: Plane,
    dt: f32,
    stuck_ticks: u32,
    idle_or_arrived: bool,
    held: bool,
    spatial_scratch: &mut Vec<og_ecs::Neighbour>,
    neighbours: &mut Vec<crate::steer::orca::Neighbour>,
) -> Vec2 {
    let row = &view.rows[i];
    let p = view.positions[i];
    let radius = row.agent.radius.max(0.0);
    // Recast navmesh borders are already eroded by `mesh.meta.params.agent_radius`:
    // subtracting it avoids double-counting wall clearance in narrow doorways.
    let wall_radius = match mesh {
        Some((m, _, _)) => (radius - m.meta.params.agent_radius).max(0.0),
        None => radius,
    };
    let vertical_limit = mesh.map_or(2.0, |(m, _, _)| m.meta.params.agent_height.max(1.5));
    let k = c.neighbours.min(32) as usize;
    neighbours.clear();
    let mut yield_pref = Vec2::ZERO;
    let wants_idle_yield = idle_or_arrived && preferred.length_squared() < 1e-4 && speed > 0.0;
    if k > 0 {
        let query_reach = radius + view.max_radius + c.horizon.max(0.0) * (speed + view.max_speed);
        // The query usually contains the agent itself as well as its k neighbours.
        for n in view
            .index
            .within_iter([p.x, p.y, 0.0], query_reach, k + 1, spatial_scratch)
        {
            let of = |(e, _): &(u64, usize)| *e;
            let Ok(found) = view.at.binary_search_by_key(&n.entity.to_bits(), of) else {
                continue;
            };
            let j = view.at[found].1;
            if j == i {
                continue;
            }
            let other = &view.rows[j];
            // 3D vertical floor isolation: agents on stacked floors do not avoid each other.
            if (plane.height(row.pos) - plane.height(other.pos)).abs() > vertical_limit {
                continue;
            }
            let r = other.agent.radius.max(0.0);
            let ov = view.velocities[j];
            let reach = radius + r + c.horizon * (speed + other.agent.speed.max(ov.length()));
            if n.distance > f64::from(reach) {
                continue;
            }
            // Out of a door first, then in. One held means to go nowhere.
            let lets = !held
                && view.enters[i]
                && other.agent.seeking
                && view.bound[j].distance(view.bound[i]) > 0.1
                && view.positions[j].distance(view.bound[i]) < radius + r;
            if wants_idle_yield || lets {
                let to_me = p - view.positions[j];
                let dist = to_me.length();
                let yield_reach = (radius + r) * 2.5;
                if dist > 1e-4 && dist < yield_reach {
                    let odir = if ov.length_squared() > 1e-2 {
                        ov.normalize()
                    } else if other.agent.drive
                        && other.agent.seeking
                        && matches!(other.agent.status, STATUS_MOVING | STATUS_PARTIAL)
                    {
                        (view.bound[j] - view.positions[j]).normalize_or_zero()
                    } else {
                        Vec2::ZERO
                    };
                    if odir.length_squared() > 1e-4 && to_me.dot(odir) > 0.0 {
                        let perp = Vec2::new(-odir.y, odir.x);
                        let lat = to_me.dot(perp);
                        if lat.abs() < (radius + r) * 1.3 {
                            let side = if lat > 1e-3 { 1.0 } else { -1.0 };
                            let strength = (1.0 - dist / yield_reach) * 0.6 * speed;
                            yield_pref += perp * (side * strength);
                        }
                    }
                }
            }
            // A game-controlled or immobile neighbour cannot reciprocate, even with Crowd.
            let share = match other.crowd {
                Some(oc)
                    if other.agent.drive
                        && other.agent.speed > 0.0
                        && other.agent.acceleration > 0.0
                        && oc.neighbours > 0
                        && oc.horizon > 0.0 =>
                {
                    let ws = c.weight.clamp(0.0, 1.0);
                    let wo = oc.weight.clamp(0.0, 1.0);
                    let mut s = if ws + wo > 1e-6 { ws / (ws + wo) } else { 0.5 };
                    // Idle/arrived doorway blockers yield smoothly to oncoming movers.
                    if (idle_or_arrived || lets) && other.agent.seeking {
                        s = (s + 0.35).min(0.95);
                    }
                    // Stalled agents break symmetry deterministically by entity id.
                    if stuck_ticks >= 30 && row.e.to_bits() > other.e.to_bits() {
                        s = (s + 0.25).min(0.95);
                    }
                    s
                }
                _ => 1.0,
            };
            neighbours.push(crate::steer::orca::Neighbour {
                position: view.positions[j],
                velocity: ov,
                radius: r,
                share,
                seed: other.e.to_bits(),
            });
            if neighbours.len() == k {
                break;
            }
        }
    }
    let effective_preferred = if yield_pref.length_squared() > 1e-6 {
        yield_pref.clamp_length_max(speed)
    } else {
        preferred
    };
    let walls: Vec<crate::steer::orca::Wall> = match mesh {
        Some((m, poly, k)) if c.obstacle_horizon > 0.0 => m
            .walls_near(poly, row.pos - k, wall_radius + c.obstacle_horizon * speed)
            .into_iter()
            .map(|(a, b)| {
                crate::steer::orca::Wall::Edge(
                    plane.to_plane(og_core::math::offset(a, k)),
                    plane.to_plane(og_core::math::offset(b, k)),
                )
            })
            .collect(),
        _ => Vec::new(),
    };
    crate::steer::orca::velocity(
        &crate::steer::orca::Agent {
            position: p,
            velocity: view.velocities[i],
            radius,
            wall_radius,
            preferred: effective_preferred,
            max_speed: speed,
            horizon: c.horizon,
            obstacle_horizon: c.obstacle_horizon,
            seed: row.e.to_bits(),
        },
        &walls,
        neighbours,
        dt,
    )
}

fn turn_toward(
    have_q: og_core::glam::Quat,
    v2: Vec2,
    plane: Plane,
    turn_speed: f32,
    dt: f32,
) -> og_core::glam::Quat {
    let yaw = match plane {
        Plane::Xz => og_core::facing::heading_of(v2.x, v2.y),
        Plane::Xy => og_core::facing::heading_2d(v2),
    };
    let axis = match plane {
        Plane::Xz => og_core::facing::UP,
        Plane::Xy => og_core::facing::SPIN_2D,
    };
    let want = og_core::math::quat_from_axis_angle(axis, yaw);
    let have = have_q.normalize();
    let angle = 2.0 * og_core::math::acos(have.dot(want).abs().clamp(0.0, 1.0));
    let max = turn_speed * dt;
    if angle <= max || angle < 1e-5 {
        want
    } else {
        // A yaw step about the plane's axis through og-core's
        // deterministic math (glam's slerp uses the host's sinf and
        // drifted an ulp between Windows and Linux): the current
        // heading, turned towards `yaw` by at most `max`.
        let heading = 2.0 * og_core::math::atan2(have.xyz().dot(axis), have.w);
        let delta = og_core::math::wrap_angle(yaw - heading);
        og_core::math::quat_from_axis_angle(axis, heading + delta.clamp(-max, max))
    }
}

pub(super) fn run(
    ctx: &mut SystemContext<'_>,
    sys: &NavSystem,
    desc: &NavDesc,
    position: FieldRef,
) -> Result<()> {
    let plane = desc.plane;
    let tick = ctx.time().tick;
    let scaled = ctx.scaled_dt();
    // An agent in a time group (og.TimeGroup) moves at its group's pace.
    let groups = ctx.time_groups();
    let mut rows: Vec<Row> = Vec::new();
    let steering = ctx.id::<Steering>()?;
    let velocity = ctx.id::<Velocity>()?;
    let filter = ctx.id_by_name(NavFilter::NAME).ok();
    let crowd = ctx.id_by_name(Crowd::NAME).ok();
    for a in ctx.query(0)? {
        let steers = a.has(steering);
        let moves = a.has(velocity);
        let filters = filter.is_some_and(|id| a.has(id));
        let crowds = crowd.is_some_and(|id| a.has(id));
        let agents = a.rows_of::<NavAgent>()?;
        let at = a.read::<Vec3>(position)?;
        for ((&e, agent), pos) in a.entities().iter().zip(agents).zip(at.iter()) {
            rows.push(Row {
                e,
                agent,
                pos: *pos,
                steer: steers.then(|| ctx.get::<Steering>(e).ok()).flatten(),
                vel: moves.then(|| ctx.get::<Velocity>(e).ok()).flatten(),
                filter: (filters && agent.seeking)
                    .then(|| ctx.get::<NavFilter>(e).ok())
                    .flatten(),
                crowd: crowds.then(|| ctx.get::<Crowd>(e).ok()).flatten(),
            });
        }
    }
    if rows.is_empty() {
        return Ok(());
    }
    let mut navs = lock(&sys.navs);
    if let Some(cells) = &desc.cells {
        navs.settle(cells);
    }
    navs.refresh_flows();
    let mut state = lock(&sys.state);
    let State {
        ref mut paths,
        ref mut sliced,
        node_budget: tick_node_budget,
        origin,
        ref mut plan_cursor,
        ref mut scratch,
        ref mut mesh_scratch,
        ref mut found,
    } = *state;
    let before = std::mem::take(found);
    let nobody_new = before.iter().map(|b| b.e).eq(rows.iter().map(|r| r.e));
    if !nobody_new {
        // Drop the paths and sliced queries of agents that are gone.
        let alive: std::collections::BTreeSet<u64> =
            og_core::sort::set(rows.iter().map(|r| r.e.to_bits()));
        paths.retain(|k, _| alive.contains(k));
        sliced.retain(|k, _| alive.contains(k));
    }
    let positions: Vec<Vec2> = rows.iter().map(|r| plane.to_plane(r.pos)).collect();
    // Positions for separation, bucketed by 2 m cells only when at least one
    // agent uses separation steering.
    let cell = 2.0f32;
    let needs_separation = rows
        .iter()
        .any(|r| r.steer.is_some_and(|s| s.separation > 0.0));
    let mut buckets: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
    if needs_separation {
        for (i, &p) in positions.iter().enumerate() {
            buckets
                .entry(((p.x / cell).floor() as i32, (p.y / cell).floor() as i32))
                .or_default()
                .push(i);
        }
    }
    *found = (rows.iter())
        .map(|r| {
            let version = match navs.get(r.agent.nav) {
                Some(Nav::Grid(g)) => g.version(),
                Some(Nav::Mesh(m)) => m.version(),
                _ => 0,
            };
            let dt = ctx.group_dt(groups.as_ref(), r.e, scaled);
            Found {
                e: r.e,
                pos: r.pos,
                agent: r.agent,
                crowd: r.crowd,
                idle: !r.agent.seeking && r.agent.drive && r.steer.is_none() && r.vel.is_none(),
                swift: r.agent.speed,
                under: (
                    dt.to_bits(),
                    version,
                    bits(navs.offset(r.agent.nav, origin)),
                ),
                rests: false,
            }
        })
        .collect();
    // For crowd agents: every agent's start-of-tick velocity and an index
    // of their positions (spatial hash: neighbours by distance, then
    // entity). Every crowd agent solves from this same state.
    let mut rests = vec![false; rows.len()];
    let crowd = if rows.iter().any(|r| r.crowd.is_some()) {
        let velocities: Vec<Vec2> = rows
            .iter()
            .map(|r| {
                if let Some(v) = r.vel {
                    return plane.to_plane(v.linear);
                }
                if r.agent.drive {
                    return plane.to_plane(r.agent.velocity);
                }
                // Games can move a player by Transform alone. Sample before planning
                // creates this tick's paths, so a new entity has no displacement.
                let dt = ctx.group_dt(groups.as_ref(), r.e, scaled);
                match paths.get(&r.e.to_bits()) {
                    Some(ps) if dt > 0.0 && ps.stuck_ticks == 0 => {
                        plane.to_plane(r.pos - ps.last_progress_pos) / dt
                    }
                    None => plane.to_plane(r.agent.velocity),
                    _ => Vec2::ZERO,
                }
            })
            .collect();
        for (f, v) in found.iter_mut().zip(&velocities) {
            f.swift = f.swift.max(v.length());
        }
        if nobody_new {
            rests = at_rest(&before, found, plane);
        }
        Some(velocities)
    } else {
        if nobody_new {
            rests = at_rest(&before, found, plane);
        }
        None
    };
    let solves = |(r, rests): (&Row, &bool)| r.crowd.is_some() && !rests;
    let crowd = if let Some(velocities) = crowd
        && rows.iter().zip(&rests).any(solves)
    {
        // Exclude agents currently mid-traversal on an off-mesh link so jumpers/climbers
        // do not ghost-block walking agents on the surface.
        let points = rows
            .iter()
            .zip(&positions)
            .filter(|(r, _)| {
                !paths
                    .get(&r.e.to_bits())
                    .is_some_and(|ps| ps.traverse.is_some())
            })
            .map(|(r, p)| (r.e, [p.x, p.y, 0.0]))
            .collect();
        let mut index: Vec<(u64, usize)> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| (r.e.to_bits(), i))
            .collect();
        index.sort_unstable();
        // From the paths, not og.NavAgent.waypoint: that one is behind the
        // agent once a link is crossed or given up.
        let (bound, enters): (Vec<Vec2>, Vec<bool>) = (rows.iter())
            .map(|r| {
                let path = (paths.get(&r.e.to_bits())).filter(|ps| ps.nav == r.agent.nav);
                let next = path.and_then(|ps| ps.corners.get(ps.next as usize));
                let enters = path.is_some_and(|ps| ps.links.iter().any(|l| l.corner == ps.next));
                (plane.to_plane(*next.unwrap_or(&r.agent.target)), enters)
            })
            .unzip();
        let (mut max_radius, mut max_speed) = (0.0f32, 0.0f32);
        for (r, v) in rows.iter().zip(&velocities) {
            max_radius = max_radius.max(r.agent.radius.max(0.0));
            max_speed = max_speed.max(r.agent.speed.max(v.length()));
        }
        Some((
            velocities,
            bound,
            enters,
            og_ecs::SpatialHash::new(points, 0.0)?,
            index,
            max_radius,
            max_speed,
        ))
    } else {
        None
    };
    let mut budget = if desc.plans_per_tick == 0 {
        u32::MAX
    } else {
        desc.plans_per_tick
    };
    let mut node_budget = if tick_node_budget == 0 {
        u32::MAX
    } else {
        tick_node_budget
    };
    // Round-robin planning pass starting from `plan_cursor` so no agent is
    // starved when more than `plans_per_tick` agents request a repath at once.
    let n_rows = rows.len();
    let start_cursor = (*plan_cursor as usize) % n_rows;
    let mut next_cursor = start_cursor;
    let mut planned_this_tick = vec![false; n_rows];
    for step in 0..n_rows {
        let i = (start_cursor + step) % n_rows;
        let row = &rows[i];
        let agent = row.agent;
        let key = row.e.to_bits();
        if !agent.seeking {
            sliced.remove(&key);
            continue;
        }
        let nav = navs.get(agent.nav);
        if matches!(nav, Some(Nav::Flow { .. })) {
            sliced.remove(&key);
            continue;
        }
        let k = navs.offset(agent.nav, origin);
        let p2 = plane.to_plane(row.pos);
        let ps = paths.entry(key).or_default();
        if ps.traverse.is_some() {
            sliced.remove(&key);
            continue;
        }
        let version = match nav {
            Some(Nav::Grid(g)) => g.version(),
            Some(Nav::Mesh(m)) => m.version(),
            _ => 0,
        };
        let doors = row.filter.is_some_and(|f| f.opens_doors);
        let current = |v: u64| match nav {
            Some(Nav::Mesh(m)) => m.current(v, doors),
            _ => v == version,
        };

        // 1. Continue an in-flight sliced navmesh query if still valid for this target & version.
        if let Some(Nav::Mesh(m)) = nav
            && let Some((q_nav, mut q)) = sliced.remove(&key)
        {
            let target_local = agent.target - k;
            let valid = q_nav == agent.nav
                && q.filter.doors == doors
                && current(q.mesh_version)
                && q.end.distance(target_local) <= agent.repath_distance.max(1e-4);
            if valid {
                if node_budget > 0 {
                    let before = q.expanded;
                    let st = m.update_sliced_find_path(&mut q, node_budget);
                    node_budget = node_budget.saturating_sub(q.expanded.saturating_sub(before));
                    match st {
                        SlicedStatus::InProgress => {
                            sliced.insert(key, (q_nav, q));
                            ps.age = ps.age.saturating_add(1);
                            next_cursor = (i + 1) % n_rows;
                            continue;
                        }
                        SlicedStatus::Complete => {
                            let Plan {
                                corners,
                                status: st_code,
                                poly,
                                links,
                            } = match m.finalize_sliced_find_path(&q) {
                                Some(mut p) => {
                                    p.points
                                        .iter_mut()
                                        .for_each(|c| *c = og_core::math::offset(*c, k));
                                    let status = if p.complete {
                                        STATUS_MOVING
                                    } else {
                                        STATUS_PARTIAL
                                    };
                                    Plan {
                                        corners: p.points,
                                        status,
                                        poly: p.polys.first().copied().unwrap_or(NO_POLY),
                                        links: p.links,
                                    }
                                }
                                None => (Vec::new(), STATUS_UNREACHABLE, NO_POLY).into(),
                            };
                            ps.corners = corners;
                            ps.links = links;
                            ps.next = 1.min(ps.corners.len().saturating_sub(1) as u32);
                            ps.target = agent.target;
                            ps.nav = agent.nav;
                            ps.version = version;
                            ps.doors = doors;
                            ps.age = 0;
                            ps.status = st_code;
                            if poly != NO_POLY || ps.poly == NO_POLY {
                                ps.poly = poly;
                            }
                            planned_this_tick[i] = true;
                            next_cursor = (i + 1) % n_rows;
                            continue;
                        }
                        SlicedStatus::Failed => {}
                    }
                } else {
                    sliced.insert(key, (q_nav, q));
                    ps.age = ps.age.saturating_add(1);
                    continue;
                }
            }
        }

        let moved = ps.target.distance(agent.target) > agent.repath_distance.max(1e-4);
        let due = agent.repath_ticks > 0 && ps.age >= agent.repath_ticks;
        let off = ps.corners.len() >= 2 && {
            let n = (ps.next as usize).clamp(1, ps.corners.len() - 1);
            let (a, b) = (
                plane.to_plane(ps.corners[n - 1]),
                plane.to_plane(ps.corners[n]),
            );
            p2.distance(og_core::math::closest_on_segment(p2, a, b))
                > OFF_PATH.max(agent.radius * 4.0)
        };
        let stale = ps.nav != agent.nav
            || ps.doors != doors
            || !current(ps.version)
            || ps.corners.is_empty()
            || off;
        if moved || due || stale {
            if budget > 0 {
                let filter = row.filter.map(|f| f.filter()).unwrap_or_default();
                if let Some(Nav::Mesh(m)) = nav {
                    if node_budget == 0 {
                        ps.age = ps.age.saturating_add(1);
                        continue;
                    }
                    budget -= 1;
                    let extent = Vec3::new(2.0, m.meta.params.agent_height.max(2.0), 2.0);
                    // Fast path: run bounded A* on flat generation-stamped `mesh_scratch`
                    // (0 BTreeMap/BinaryHeap allocs). Only spill to `SlicedPathQuery` when
                    // expansion count exceeds `node_budget`.
                    let plan_res = match m.find_path_bounded_with_scratch(
                        row.pos - k,
                        agent.target - k,
                        extent,
                        &filter,
                        node_budget,
                        mesh_scratch,
                    ) {
                        Some(Ok(mut p)) => {
                            node_budget = node_budget.saturating_sub(p.expanded);
                            p.points
                                .iter_mut()
                                .for_each(|c| *c = og_core::math::offset(*c, k));
                            let status = if p.complete {
                                STATUS_MOVING
                            } else {
                                STATUS_PARTIAL
                            };
                            Plan {
                                corners: p.points,
                                status,
                                poly: p.polys.first().copied().unwrap_or(NO_POLY),
                                links: p.links,
                            }
                        }
                        Some(Err(())) => match m.init_sliced_find_path(
                            row.pos - k,
                            agent.target - k,
                            extent,
                            filter,
                        ) {
                            Some(mut q) => {
                                let before = q.expanded;
                                let st = m.update_sliced_find_path(&mut q, node_budget);
                                node_budget =
                                    node_budget.saturating_sub(q.expanded.saturating_sub(before));
                                match st {
                                    SlicedStatus::InProgress => {
                                        sliced.insert(key, (agent.nav, q));
                                        ps.age = ps.age.saturating_add(1);
                                        next_cursor = (i + 1) % n_rows;
                                        continue;
                                    }
                                    SlicedStatus::Complete => match m.finalize_sliced_find_path(&q)
                                    {
                                        Some(mut p) => {
                                            p.points
                                                .iter_mut()
                                                .for_each(|c| *c = og_core::math::offset(*c, k));
                                            let status = if p.complete {
                                                STATUS_MOVING
                                            } else {
                                                STATUS_PARTIAL
                                            };
                                            Plan {
                                                corners: p.points,
                                                status,
                                                poly: p.polys.first().copied().unwrap_or(NO_POLY),
                                                links: p.links,
                                            }
                                        }
                                        None => (Vec::new(), STATUS_UNREACHABLE, NO_POLY).into(),
                                    },
                                    SlicedStatus::Failed => {
                                        (Vec::new(), STATUS_UNREACHABLE, NO_POLY).into()
                                    }
                                }
                            }
                            None => (Vec::new(), STATUS_UNREACHABLE, NO_POLY).into(),
                        },
                        None => (Vec::new(), STATUS_UNREACHABLE, NO_POLY).into(),
                    };
                    let Plan {
                        corners,
                        status: st,
                        poly,
                        links,
                    } = plan_res;
                    ps.corners = corners;
                    ps.links = links;
                    ps.next = 1.min(ps.corners.len().saturating_sub(1) as u32);
                    ps.target = agent.target;
                    ps.nav = agent.nav;
                    ps.version = version;
                    ps.doors = doors;
                    ps.age = 0;
                    ps.status = st;
                    if poly != NO_POLY || ps.poly == NO_POLY {
                        ps.poly = poly;
                    }
                    planned_this_tick[i] = true;
                    next_cursor = (i + 1) % n_rows;
                    continue;
                }
                budget -= 1;
                let Plan {
                    corners,
                    status: st,
                    poly,
                    links,
                } = match nav {
                    Some(n) => {
                        let mut p = plan_with_scratch(
                            n,
                            plane,
                            row.pos - k,
                            agent.target - k,
                            &agent,
                            &filter,
                            scratch,
                            mesh_scratch,
                        );
                        p.corners
                            .iter_mut()
                            .for_each(|c| *c = og_core::math::offset(*c, k));
                        p
                    }
                    None => (vec![row.pos, agent.target], STATUS_MOVING, NO_POLY).into(),
                };
                ps.corners = corners;
                ps.links = links;
                ps.next = 1.min(ps.corners.len().saturating_sub(1) as u32);
                ps.target = agent.target;
                ps.nav = agent.nav;
                ps.version = version;
                ps.doors = doors;
                ps.age = 0;
                ps.status = st;
                if poly != NO_POLY || ps.poly == NO_POLY {
                    ps.poly = poly;
                }
                planned_this_tick[i] = true;
                next_cursor = (i + 1) % n_rows;
            } else {
                ps.age = ps.age.saturating_add(1);
            }
        } else {
            ps.age = ps.age.saturating_add(1);
        }
    }
    *plan_cursor = next_cursor as u32;
    // Links reached, completed, and aborted this tick, in agent order.
    let mut reached: Vec<NavLinkReached> = Vec::new();
    let mut completed: Vec<NavLinkCompleted> = Vec::new();
    let mut aborted: Vec<NavLinkAborted> = Vec::new();
    let mut others: Vec<Vec2> = Vec::new();
    let mut orca_spatial: Vec<og_ecs::Neighbour> = Vec::new();
    let mut orca_neighbours: Vec<crate::steer::orca::Neighbour> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        if rests[i] {
            found[i].rests = true;
            continue;
        }
        let Row {
            e,
            mut agent,
            pos,
            steer: steering,
            vel,
            filter,
            crowd: crowding,
        } = *row;
        let dt = ctx.group_dt(groups.as_ref(), e, scaled);
        let key = e.to_bits();
        let p2 = plane.to_plane(pos);
        // What carries it besides its own velocity (og.NavAgent.pushVelocity).
        let mut push = plane.to_plane(agent.push_velocity);
        // A body's actual velocity (physics, or the game, may have changed it);
        // a pushed body's carries the push, so its own is what was written.
        let mut v2 = plane.to_plane(match vel {
            Some(v) if push == Vec2::ZERO => v.linear,
            _ => agent.velocity,
        });
        let mut desired = Vec2::ZERO;
        let mut new_pos = pos;
        // The nav data's frame: a point of it plus `k` is in the world's.
        let k = navs.offset(agent.nav, origin);
        let k2 = plane.to_plane(k);
        let ps = paths.entry(key).or_default();
        let nav = navs.get(agent.nav);
        // Part way across a link: the crossing goes on unless cancelled/interrupted
        // (and nothing else moves it; the game moves it for a `game` crossing).
        if let Some(mut tr) = ps.traverse {
            // A crossing is not pushed off its link.
            agent.push_velocity = Vec3::ZERO;
            let link_closed = !tr.game
                && matches!(
                    nav,
                    Some(Nav::Mesh(m)) if m.off_mesh_link(tr.link).is_none_or(|l| !l.open)
                );
            let should_abort = tr.cancelled || !agent.seeking || !agent.drive || link_closed;
            if should_abort {
                ps.traverse = None;
                ps.corners.clear();
                ps.links.clear();
                ps.stuck_ticks = 0;
                ps.last_progress_pos = pos;
                if let Some(Nav::Mesh(m)) = nav {
                    ps.poly = locate(m, ps.poly, pos - k, agent.radius);
                }
                aborted.push(NavLinkAborted {
                    agent: key,
                    mesh: agent.nav,
                    link: tr.link,
                    kind: tr.kind as u32,
                    start: tr.from,
                    end: tr.to,
                    reverse: tr.reverse,
                });
                agent.velocity = Vec3::ZERO;
                agent.status = if agent.seeking {
                    STATUS_MOVING
                } else {
                    STATUS_IDLE
                };
                agent.active_link = 0;
                agent.active_link_kind = 0;
                agent.link_progress = 0.0;
                if let Some(mut v) = vel
                    && v.linear != Vec3::ZERO
                {
                    v.linear = Vec3::ZERO;
                    ctx.set(e, v)?;
                }
                ctx.set(e, agent)?;
                continue;
            }
            let over = if tr.game {
                tr.finished
            } else {
                tr.elapsed += dt;
                tr.elapsed >= tr.duration
            };
            let mut t = ctx.get::<Transform>(e)?;
            let at = if over {
                tr.to
            } else if tr.game {
                t.position
            } else {
                tr.at()
            };
            agent.velocity = if dt > 0.0 {
                (at - pos) / dt
            } else {
                Vec3::ZERO
            };
            if over {
                ps.traverse = None;
                ps.next = (tr.corner + 2).min(ps.corners.len().saturating_sub(1) as u32);
                ps.poly = tr.land;
                ps.stuck_ticks = 0;
                ps.last_progress_pos = at;
                agent.status = STATUS_MOVING;
                agent.active_link = 0;
                agent.active_link_kind = 0;
                agent.link_progress = 0.0;
                completed.push(NavLinkCompleted {
                    agent: key,
                    mesh: agent.nav,
                    link: tr.link,
                    kind: tr.kind as u32,
                    start: tr.from,
                    end: tr.to,
                    reverse: tr.reverse,
                });
            } else {
                ps.traverse = Some(tr);
                ps.stuck_ticks = 0;
                ps.last_progress_pos = at;
                agent.status = STATUS_ON_LINK;
                agent.active_link = tr.link;
                agent.active_link_kind = tr.kind as u32;
                agent.link_progress = if tr.duration > 0.0 {
                    (tr.elapsed / tr.duration).clamp(0.0, 1.0)
                } else {
                    1.0
                };
            }
            let mut changed_t = false;
            if t.position != at {
                t.position = at;
                changed_t = true;
            }
            if agent.face_movement {
                let travel = plane.to_plane(tr.to - tr.from);
                if travel.length_squared() > 1e-4 {
                    let q = turn_toward(t.quaternion, travel, plane, agent.turn_speed, dt);
                    if q != t.quaternion {
                        t.quaternion = q;
                        changed_t = true;
                    }
                }
            }
            if changed_t {
                ctx.set(e, t)?;
            }
            if let Some(mut v) = vel
                && v.linear != Vec3::ZERO
            {
                v.linear = Vec3::ZERO;
                ctx.set(e, v)?;
            }
            ctx.set(e, agent)?;
            continue;
        }
        agent.active_link = 0;
        agent.active_link_kind = 0;
        agent.link_progress = 0.0;
        let mut status = if agent.seeking {
            STATUS_MOVING
        } else {
            STATUS_IDLE
        };
        let seek_w = steering.map_or(1.0, |s| s.seek);
        let mut waits = false;
        if agent.seeking {
            match nav {
                Some(Nav::Flow { field, .. }) => {
                    let d = field.sample(p2 - k2);
                    let cost = field.cost_at(p2 - k2);
                    if cost == Some(0) || d == Vec2::ZERO {
                        status = if cost.is_some() {
                            STATUS_ARRIVED
                        } else {
                            STATUS_UNREACHABLE
                        };
                    } else {
                        desired = d * agent.speed;
                    }
                    agent.waypoint = plane.to_world(p2 + d, plane.height(pos));
                    agent.remaining = cost.map_or(0.0, |c| c as f32 / 1000.0 * field.cell_size);
                }
                _ => {
                    if planned_this_tick[i] {
                        agent.plans += 1;
                    }
                    status = ps.status;
                    if ps.corners.len() >= 2 {
                        let last = ps.corners.len() - 1;
                        // A corner is passed within reach of it, or once the agent is
                        // past it towards the next one (fast agents overshoot).
                        let reach = agent
                            .stop_distance
                            .max(agent.radius * 0.5)
                            .max(agent.speed * dt * 1.5)
                            .max(0.05);
                        // At a corner whose wall is still in the way of the
                        // next leg: a little past it first.
                        let mut round = None;
                        while (ps.next as usize) < last {
                            let c = plane.to_plane(ps.corners[ps.next as usize]);
                            let n = plane.to_plane(ps.corners[ps.next as usize + 1]);
                            let d = c.distance(p2);
                            let past = (p2 - c).dot(n - c) > 0.0 && d < reach * 4.0 + agent.radius;
                            if d <= reach || past {
                                // A link's start is left across the link.
                                if ps.stuck_ticks < TURN_ANYWAY
                                    && ps.links.iter().all(|l| l.corner != ps.next)
                                    && let Some(Nav::Mesh(m)) = nav
                                {
                                    let on = locate(m, ps.poly, pos - k, agent.radius);
                                    let to = p2 + (n - p2).clamp_length_max(AHEAD);
                                    let to = plane.to_world(to, plane.height(pos)) - k;
                                    let (_, at) = m.move_along(on, pos - k, to);
                                    if plane.to_plane(at).distance(plane.to_plane(to)) > 0.01 {
                                        let from = plane.to_plane(ps.corners[ps.next as usize - 1]);
                                        round = Some(c + (c - from).normalize_or_zero() * 0.1);
                                        break;
                                    }
                                }
                                ps.next += 1;
                                // Never past a link's start: it is crossed, not walked.
                                if ps.links.iter().any(|l| l.corner + 1 == ps.next) {
                                    break;
                                }
                            } else {
                                break;
                            }
                        }
                        // At a link's start: across it from the next tick.
                        if let Some(pl) = ps.links.iter().find(|l| l.corner + 1 == ps.next).copied()
                            && let Some(Nav::Mesh(m)) = nav
                        {
                            match m.off_mesh_link(pl.link) {
                                Some(l) if l.open => {
                                    let (a, b) = if pl.reverse {
                                        (
                                            og_core::math::offset(l.end, k),
                                            og_core::math::offset(l.start, k),
                                        )
                                    } else {
                                        (
                                            og_core::math::offset(l.start, k),
                                            og_core::math::offset(l.end, k),
                                        )
                                    };
                                    let land = m
                                        .link_ends(pl.link)
                                        .map_or(NO_POLY, |(s, en)| if pl.reverse { s } else { en });
                                    let speed = agent.speed.max(0.1);
                                    let dist = a.distance(b);
                                    let duration = if l.duration > 0.0 {
                                        l.duration
                                    } else {
                                        match l.kind {
                                            LinkKind::Jump => (dist / speed).max(0.3),
                                            LinkKind::Ladder => dist / (speed * 0.5),
                                            LinkKind::Door => dist / speed,
                                            LinkKind::Teleport => 0.0,
                                        }
                                    };
                                    ps.traverse = Some(Traverse {
                                        link: pl.link,
                                        kind: l.kind,
                                        from: pos,
                                        to: b,
                                        elapsed: 0.0,
                                        duration,
                                        game: l.game,
                                        finished: false,
                                        reverse: pl.reverse,
                                        cancelled: false,
                                        corner: pl.corner,
                                        land,
                                    });
                                    reached.push(NavLinkReached {
                                        agent: key,
                                        mesh: agent.nav,
                                        link: pl.link,
                                        kind: l.kind as u32,
                                        start: a,
                                        end: b,
                                        game: l.game,
                                        reverse: pl.reverse,
                                        duration,
                                    });
                                    agent.status = STATUS_ON_LINK;
                                    agent.active_link = pl.link;
                                    agent.active_link_kind = l.kind as u32;
                                    agent.link_progress = 0.0;
                                    agent.velocity = Vec3::ZERO;
                                    agent.waypoint = b;
                                    if let Some(mut v) = vel
                                        && v.linear != Vec3::ZERO
                                    {
                                        v.linear = Vec3::ZERO;
                                        ctx.set(e, v)?;
                                    }
                                    ctx.set(e, agent)?;
                                    continue;
                                }
                                // Shut, for one who opens it: before it until it is.
                                Some(l)
                                    if l.kind == LinkKind::Door
                                        && filter.is_some_and(|f| f.opens_doors) =>
                                {
                                    ps.next = pl.corner;
                                    waits = true;
                                    status = STATUS_AT_DOOR;
                                    agent.active_link = pl.link;
                                    agent.active_link_kind = l.kind as u32;
                                }
                                // Shut (or gone) since the plan: back to its start to
                                // wait; the re-plan the change asked for finds
                                // another way, or none.
                                _ => ps.next = pl.corner,
                            }
                        }
                        let wp = ps.corners[ps.next as usize];
                        agent.waypoint = wp;
                        let w2 = plane.to_plane(wp);
                        let goal = plane.to_plane(ps.corners[last]);
                        let mut remaining = w2.distance(p2);
                        for k in ps.next as usize..last {
                            remaining += plane
                                .to_plane(ps.corners[k])
                                .distance(plane.to_plane(ps.corners[k + 1]));
                        }
                        agent.remaining = remaining;
                        // How far it still goes on the last leg: to the path's end,
                        // or to `standoff` short of the target, whichever is nearer
                        // (a partial path ends before the target does).
                        let left = if agent.standoff > 0.0 {
                            let short = plane.to_plane(agent.target).distance(p2) - agent.standoff;
                            goal.distance(p2).min(short.max(0.0))
                        } else {
                            goal.distance(p2)
                        };
                        if waits {
                            desired = steer::arrive(
                                p2,
                                w2,
                                agent.speed,
                                agent.slow_radius,
                                agent.stop_distance.max(agent.radius * 0.5),
                            );
                        } else if (ps.next as usize) == last
                            && left <= agent.stop_distance.max(1e-3)
                        {
                            if status == STATUS_MOVING {
                                status = STATUS_ARRIVED;
                            }
                        } else if (ps.next as usize) == last {
                            desired = steer::arrive(
                                p2,
                                p2 + (w2 - p2).normalize_or_zero() * left,
                                agent.speed,
                                agent.slow_radius,
                                agent.stop_distance,
                            );
                        } else {
                            desired = steer::seek(p2, round.unwrap_or(w2), agent.speed);
                        }
                    } else if status != STATUS_UNREACHABLE {
                        status = STATUS_ARRIVED;
                    }
                }
            }
            desired *= seek_w;
        } else {
            ps.corners.clear();
            ps.age = 0;
            agent.remaining = 0.0;
        }
        // Steering behaviours.
        if let Some(mut s) = steering {
            if s.flee > 0.0 {
                desired += steer::flee(p2, plane.to_plane(s.flee_from), agent.speed, s.flee_radius)
                    * s.flee;
            }
            if s.wander > 0.0 {
                let heading = if v2.length_squared() > 1e-6 {
                    v2
                } else {
                    Vec2::X
                };
                let circle = steer::WanderCircle {
                    radius: s.wander_radius,
                    distance: s.wander_distance,
                    jitter: s.wander_jitter,
                };
                let (w, a) = steer::wander(
                    heading,
                    s.wander_angle,
                    noise(key, tick),
                    circle,
                    dt,
                    agent.speed,
                );
                s.wander_angle = a;
                desired += w * s.wander;
            }
            let mover = |target: u64| -> Option<(Vec2, Vec2)> {
                if target == 0 {
                    return None;
                }
                let t = Entity::from_bits(target);
                if !ctx.is_alive(t) {
                    return None;
                }
                let tp = ctx.get::<Transform>(t).ok()?.position;
                let tv = ctx
                    .get::<NavAgent>(t)
                    .ok()
                    .map(|a| a.velocity)
                    .or_else(|| ctx.get::<Velocity>(t).ok().map(|v| v.linear))
                    .unwrap_or(Vec3::ZERO);
                Some((plane.to_plane(tp), plane.to_plane(tv)))
            };
            if let Some((tp, tv)) = mover(s.pursue) {
                desired += steer::pursue(p2, tp, tv, agent.speed) * s.pursue_weight;
                status = STATUS_MOVING;
            }
            if let Some((tp, tv)) = mover(s.evade) {
                desired += steer::evade(p2, tp, tv, agent.speed, s.flee_radius) * s.evade_weight;
            }
            if s.separation > 0.0 {
                let raw_r = if s.separation_radius.is_finite() {
                    s.separation_radius
                } else {
                    0.0
                };
                let r = raw_r.max(agent.radius * 2.0).min(32.0);
                let (cx, cy) = ((p2.x / cell).floor() as i32, (p2.y / cell).floor() as i32);
                let reachc = ((r / cell).ceil() as i32).clamp(0, 16);
                others.clear();
                for by in cy.saturating_sub(reachc)..=cy.saturating_add(reachc) {
                    for bx in cx.saturating_sub(reachc)..=cx.saturating_add(reachc) {
                        if let Some(list) = buckets.get(&(bx, by)) {
                            for &j in list {
                                if j != i {
                                    others.push(positions[j]);
                                }
                            }
                        }
                    }
                }
                desired +=
                    steer::separation(p2, others.iter().copied(), r, agent.speed) * s.separation;
            }
            if s.avoidance > 0.0
                && let Some(ray) = &desc.raycast
            {
                let heading = if v2.length_squared() > 1e-4 {
                    v2
                } else {
                    desired
                };
                let origin = pos;
                let a = steer::avoid(heading, s.avoid_distance, agent.speed, |d| {
                    let dir = plane.to_world(d, 0.0);
                    ray(origin, dir, s.avoid_distance, s.avoid_mask, e).map(|(dist, n)| {
                        steer::Feeler {
                            distance: dist,
                            normal: plane.to_plane(n),
                        }
                    })
                });
                desired += a * s.avoidance;
            }
            if s != steering.unwrap() {
                ctx.set(e, s)?;
            }
        }
        if !agent.drive {
            // No stuck detection while the game drives; remember every sample,
            // including a stop, for the next crowd snapshot.
            ps.stuck_ticks = 0;
            ps.last_progress_pos = pos;
            agent.velocity = vel.map_or(Vec3::ZERO, |v| v.linear);
            agent.push_velocity = Vec3::ZERO;
            agent.status = status;
            ctx.set(e, agent)?;
            continue;
        }
        // Held (a stagger, a stun): it plans on, seeks nothing and brakes.
        let held = tick < agent.held_until as u64;
        if held {
            desired = Vec2::ZERO;
        }
        // Keep polygon reference fresh for physics-driven (`og.Velocity`) agents
        // so `walls_near` always sees walls around the body's live position.
        if vel.is_some()
            && let Some(Nav::Mesh(m)) = nav
        {
            ps.poly = locate(m, ps.poly, pos - k, agent.radius);
        }
        // Velocity and position.
        let speed_cap = agent.speed.max(0.0);
        let mut t = ctx.get::<Transform>(e)?;
        let rotation = t.quaternion;
        // Turn toward the intent even when braking to a stop. Apply this to
        // preferred velocity, never to the crowd solver's escape velocity.
        let steering_turn =
            agent.face_movement && agent.turn_before_moving && desired.length_squared() > 0.0025;
        if steering_turn {
            t.quaternion = turn_toward(rotation, desired, plane, agent.turn_speed, dt);
            let forward = t.quaternion
                * match plane {
                    Plane::Xz => Vec3::Z,
                    Plane::Xy => Vec3::X,
                };
            let alignment = plane
                .to_plane(forward)
                .dot(desired.normalize())
                .clamp(0.0, 1.0);
            desired *= alignment * alignment;
        }
        let idle_or_arrived = !agent.seeking || status == STATUS_ARRIVED;
        if let (Some(c), Some((velocities, bound, enters, index, at, max_radius, max_speed))) =
            (crowding, &crowd)
        {
            desired = crowd_velocity(
                &CrowdView {
                    rows: &rows,
                    positions: &positions,
                    velocities,
                    bound,
                    enters,
                    index,
                    at,
                    max_radius: *max_radius,
                    max_speed: *max_speed,
                },
                i,
                &c,
                desired.clamp_length_max(speed_cap),
                speed_cap,
                match nav {
                    Some(Nav::Mesh(m)) => Some((m.as_ref(), ps.poly, k)),
                    _ => None,
                },
                plane,
                dt,
                ps.stuck_ticks,
                idle_or_arrived,
                held,
                &mut orca_spatial,
                &mut orca_neighbours,
            );
        }
        v2 = steer::accelerate(
            v2,
            desired.clamp_length_max(speed_cap),
            agent.acceleration,
            dt,
            speed_cap,
        );
        if desired == Vec2::ZERO && v2.length_squared() < 1e-6 {
            v2 = Vec2::ZERO;
        }
        let height = plane.height(pos);
        match vel {
            Some(mut v) => {
                let keep = plane.height(v.linear);
                v.linear = plane.to_world(v2 + push, keep);
                ctx.set(e, v)?;
            }
            None => {
                let mut step = p2 + (v2 + push) * dt;
                new_pos = plane.to_world(step, height);
                // Who seeks from beside the mesh, set down there by the game,
                // first walks onto it: the surface has no way for them yet.
                let goes = agent.seeking && matches!(status, STATUS_MOVING | STATUS_PARTIAL);
                let beside = match nav {
                    Some(Nav::Mesh(m)) if goes && !held && dt > 0.0 => {
                        let poly = locate(m, ps.poly, pos - k, agent.radius);
                        m.poly(poly).and_then(|(tile, p)| {
                            let (_, _, pi) = crate::nav::mesh::split_ref(poly);
                            let on = NavMesh::closest_on_idx(tile, pi, p, pos - k);
                            let on = og_core::math::offset(on, k);
                            (plane.to_plane(on).distance(p2) > BESIDE_MESH).then_some((m, poly, on))
                        })
                    }
                    _ => None,
                };
                if let Some((m, poly, on)) = beside {
                    let onto = (plane.to_plane(on) - p2).clamp_length_max(speed_cap * dt);
                    v2 = onto / dt;
                    new_pos = plane.to_world(p2 + onto, plane.height(on));
                    // A push carries them on as from the edge, which takes
                    // the part of it that leads off the mesh.
                    if push != Vec2::ZERO {
                        let to = on + plane.to_world(push * dt, 0.0);
                        let (_, at) = m.move_along(poly, on - k, to - k);
                        let at = og_core::math::offset(at, k);
                        let slid = plane.to_plane(at) - plane.to_plane(on);
                        push = (slid / dt).clamp_length_max(push.length());
                        new_pos = plane.to_world(p2 + onto + slid, plane.height(at));
                    }
                    step = p2;
                }
                // An agent at rest is left where it stands; one that moves is
                // walked along the surface from the polygon it stands on.
                if let Some(Nav::Mesh(m)) = nav
                    && dt > 0.0
                    && step != p2
                {
                    let poly = locate(m, ps.poly, pos - k, agent.radius);
                    ps.poly = poly;
                    if m.poly(poly).is_some() {
                        let (np, at) = m.move_along(poly as PolyRef, pos - k, new_pos - k);
                        let at = og_core::math::offset(at, k);
                        ps.poly = np;
                        // The motion the surface allowed is the velocity; of a
                        // pushed agent's, what is beyond its own is the push
                        // that remains (a wall takes the part into it).
                        let moved = plane.to_plane(at) - p2;
                        if dt > 0.0 {
                            if push == Vec2::ZERO {
                                v2 = moved / dt;
                            } else {
                                push = (moved / dt - v2).clamp_length_max(push.length());
                            }
                        }
                        new_pos = at;
                    }
                }
            }
        }
        // Persist progress/stuck tracking for deadlock recovery & Seam 5 diagnostics.
        let check_pos = if vel.is_some() { pos } else { new_pos };
        if agent.seeking && !held && matches!(status, STATUS_MOVING | STATUS_PARTIAL) {
            if ps.stuck_ticks == 0 && ps.last_progress_pos == Vec3::ZERO {
                ps.last_progress_pos = check_pos;
            }
            if check_pos.distance(ps.last_progress_pos) > 0.15 {
                ps.last_progress_pos = check_pos;
                ps.stuck_ticks = 0;
            } else {
                ps.stuck_ticks = ps.stuck_ticks.saturating_add(1);
                if ps.stuck_ticks > 0 && ps.stuck_ticks.is_multiple_of(60) {
                    ps.age = u32::MAX;
                }
            }
        } else {
            ps.stuck_ticks = 0;
            ps.last_progress_pos = check_pos;
        }
        agent.velocity = plane.to_world(v2, 0.0);
        // The push brakes to rest as the agent's own velocity changes.
        push = steer::accelerate(push, Vec2::ZERO, agent.acceleration, dt, f32::MAX);
        agent.push_velocity = if push.length_squared() < 1e-6 {
            Vec3::ZERO
        } else {
            plane.to_world(push, 0.0)
        };
        agent.status = status;
        let changed_pos = new_pos != t.position;
        t.position = new_pos;
        if !steering_turn && agent.face_movement && v2.length_squared() > 0.0025 {
            t.quaternion = turn_toward(rotation, v2, plane, agent.turn_speed, dt);
        }
        if changed_pos || t.quaternion != rotation {
            ctx.set(e, t)?;
        }
        if agent != row.agent {
            ctx.set(e, agent)?;
        } else {
            found[i].rests = found[i].idle && !changed_pos && t.quaternion == rotation;
        }
    }
    if !reached.is_empty() && ctx.id_by_name(NavLinkReached::NAME).is_ok() {
        for r in reached {
            ctx.send(r)?;
        }
    }
    if !completed.is_empty() && ctx.id_by_name(NavLinkCompleted::NAME).is_ok() {
        for c in completed {
            ctx.send(c)?;
        }
    }
    if !aborted.is_empty() && ctx.id_by_name(NavLinkAborted::NAME).is_ok() {
        for a in aborted {
            ctx.send(a)?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod nav_perf_tests {
    use super::*;
    use crate::nav::grid::Grid;
    use og_ecs::WorldDesc;

    #[test]
    fn nav_tick_100_agents_timing() {
        let mut world = World::new(&WorldDesc::default()).expect("world");
        world.register::<Transform>().expect("transform");
        world.register::<NavAgent>().expect("nav agent");
        let navs: SharedNavs = Arc::new(Mutex::new(Navs::default()));
        let grid = Grid::new(256, 256, 1.0, Vec2::ZERO);
        let nav_id = navs.lock().unwrap().insert(Nav::Grid(grid));
        let _sys = crate::nav::install(
            &mut world,
            navs,
            NavDesc {
                plane: Plane::Xz,
                raycast: None,
                cells: None,
                plans_per_tick: PLANS_PER_TICK,
            },
        )
        .expect("install nav");
        for i in 0..100u32 {
            let x = (i % 10) as f32 * 2.0 + 1.0;
            let z = (i / 10) as f32 * 2.0 + 1.0;
            world
                .spawn((
                    Transform {
                        position: Vec3::new(x, 0.0, z),
                        ..Transform::default()
                    },
                    NavAgent {
                        nav: nav_id,
                        target: Vec3::new(200.0 - x, 0.0, 200.0 - z),
                        seeking: true,
                        speed: 4.0,
                        ..NavAgent::default()
                    },
                ))
                .expect("spawn");
        }
        let t0 = std::time::Instant::now();
        for _ in 0..60 {
            world.step().expect("step");
        }
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        eprintln!("BENCH nav_100_agents_60ticks: {elapsed_ms:.2} ms");
    }

    #[test]
    fn extreme_separation_radius_does_not_hang() {
        let mut world = World::new(&WorldDesc::default()).expect("world");
        world.register::<Transform>().expect("transform");
        world.register::<NavAgent>().expect("nav agent");
        world.register::<Steering>().expect("steering");
        let navs: SharedNavs = Arc::new(Mutex::new(Navs::default()));
        let _sys = crate::nav::install(
            &mut world,
            navs,
            NavDesc {
                plane: Plane::Xz,
                raycast: None,
                cells: None,
                plans_per_tick: PLANS_PER_TICK,
            },
        )
        .expect("install nav");
        for (x, r) in [(0.0f32, f32::INFINITY), (1.0, 1e9), (2.0, f32::NAN)] {
            world
                .spawn((
                    Transform {
                        position: Vec3::new(x, 0.0, 0.0),
                        ..Transform::default()
                    },
                    NavAgent {
                        speed: 4.0,
                        ..NavAgent::default()
                    },
                    Steering {
                        separation: 1.0,
                        separation_radius: r,
                        ..Steering::default()
                    },
                ))
                .expect("spawn");
        }
        world.step().expect("step with extreme separation radii");
    }
}
