//! Where enemies come from in a place: a row for each room and for the yard
//! behind it and at its sides, not before the front door. How far from the
//! players one is, and whether they see it, is for whoever spawns there.
use super::*;

/// The radius of the body its capacity counts.
const BODY: f64 = 0.4;
/// Metres the yard's areas keep off the walls and the ground's edge.
const MARGIN: f64 = 0.5;

/// A box on a floor, its middle at `at`.
struct Area {
    id: String,
    what: String,
    role: String,
    at: DVec3,
    size: DVec3,
    sheltered: bool,
}

/// Adds them to `spots`. `floor` is the navmesh the plan is tried on, which
/// already leaves out walls, stairs and what stands there: where nobody can
/// stand, nobody is said to come from.
pub(super) fn add(
    spots: &mut Spots,
    w: &Wanted,
    desc: &b::Building,
    made: &b::Built,
    floor: &NavMesh,
) {
    let mut add = |area: Area, within: &dyn Fn(DVec2) -> bool| {
        let stands = standing(floor, spots.reach.start, &area, within);
        if stands.is_empty() {
            return;
        }
        spots.rows.push(json!({"id": area.id, "values": {
            "kind": "spawn", "role": area.role, "position": area.at.to_array(),
            "size": area.size.to_array(), "capacity": stands.len(), "sheltered": area.sheltered,
        }}));
        spots.reach.goals.push(navmesh::Goal {
            what: area.what,
            at: stands,
            slack: 0.25,
        });
    };
    for r in &made.rooms {
        let (lo, hi) = (r.polygon.iter()).fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |a, p| {
            (a.0.min(*p), a.1.max(*p))
        });
        let (mid, size) = ((lo + hi) / 2.0, hi - lo);
        let role = named(w.purpose(r));
        let area = Area {
            id: format!("spawn-{}-{}", r.storey, r.room),
            what: format!(
                "the {role}'s spawn area (room {} of storey {})",
                r.room, r.storey
            ),
            role,
            at: DVec3::new(mid.x, r.floor, mid.y),
            size: DVec3::new(size.x, desc.storeys[r.storey as usize].height, size.y),
            sheltered: true,
        };
        add(area, &|p| inside(&r.polygon, p, BODY));
    }
    let [x, z] = w.size.map(|s| s / 2.0);
    let [side, back] = w.yard;
    let across = side - 2.0 * MARGIN;
    let yards = [
        (
            0.0,
            -z - back / 2.0,
            2.0 * (x + side - MARGIN),
            back - 2.0 * MARGIN,
        ),
        (-x - side / 2.0, 0.0, across, 2.0 * z),
        (x + side / 2.0, 0.0, across, 2.0 * z),
    ];
    for (n, (x, z, wide, long)) in (1..).zip(yards) {
        if wide.min(long) < 2.0 * BODY {
            continue;
        }
        let area = Area {
            id: format!("spawn-yard-{n}"),
            what: format!("the yard's spawn area {n}"),
            role: String::new(),
            at: DVec3::new(x, 0.0, z),
            size: DVec3::new(wide, desc.storeys[0].height, long),
            sheltered: false,
        };
        add(area, &|_| true);
    }
}

/// Where bodies stand in `area` at once, a body apart, each with a way from
/// `start`.
fn standing(
    floor: &NavMesh,
    start: Vec3,
    area: &Area,
    within: &dyn Fn(DVec2) -> bool,
) -> Vec<Vec3> {
    const STEP: f64 = 0.2;
    /// A step, a seat or a table's top is no part of the floor.
    const FLUSH: f32 = 0.12;
    let near = Vec3::new(0.05, FLUSH, 0.05);
    let on = |p: Vec3| {
        (floor.nearest(p, near))
            .is_some_and(|(_, q)| (q.x - p.x).hypot(q.z - p.z) < 0.01 && (q.y - p.y).abs() < FLUSH)
    };
    // The navmesh keeps its own radius off things; the rest of the body's.
    let more = BODY as f32 - RADIUS;
    let clear = |p: Vec3| {
        on(p)
            && [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z]
                .iter()
                .all(|d| on(p + *d * more))
    };
    let (half, count) = (area.size / 2.0, (area.size / STEP).floor());
    let mut found: Vec<Vec3> = Vec::new();
    for i in 0..=count.x as usize {
        for j in 0..=count.z as usize {
            let p = DVec2::new(area.at.x - half.x, area.at.z - half.z)
                + DVec2::new(i as f64, j as f64) * STEP;
            let q = DVec3::new(p.x, area.at.y, p.y).as_vec3();
            if within(p)
                && found.iter().all(|o| o.distance(q) >= 2.0 * BODY as f32)
                && clear(q)
                && (floor.find_path(start, q, Vec3::new(0.25, 0.5, 0.25)))
                    .is_some_and(|way| way.complete)
            {
                found.push(q);
            }
        }
    }
    found
}
