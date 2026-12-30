//! A street of buildings to walk into (`use: "street"`). A district lays it
//! out and draws its roadway, pavements and yards ([`build`]); what stands on
//! a lot is a place's own building, tried in its own frame as one alone is
//! and then stood on its lot; and all of them share one navmesh, one table of
//! spots and one count of door links. A building's walls and doors are always
//! there; what stands in its rooms is an og.StreamCell's, there while someone
//! is near.
use super::*;
use crate::cook::systems::district::{parse, texts};
use og_shape::generators::layout::{Lot, LotsDesc, PropDesc, Region, StreetDesc};

/// The layouts tried, a seed each, for one with a lot for every building.
const LAYOUTS: u64 = 64;
/// How much larger than its use needs a building is where its lot has room.
const GROWN: f64 = 1.15;

/// Metres the ground lies under the roadway.
const UNDER: f64 = 0.02;

/// Where a building stands: its size, its middle on the ground, the way it
/// faces and the ground behind it.
#[derive(Clone, Copy)]
struct Site {
    size: [f64; 2],
    middle: DVec2,
    yaw: f64,
    back: f64,
}

impl Move {
    /// A building's own spots where it stands: with its name before their
    /// ids, on `street`, their links after `links` others. Where one starts
    /// before it is not where one starts on the street.
    fn spots(self, own: Spots, name: &str, street: &str, links: u32, all: &mut Spots) {
        for mut row in own.rows {
            if row["id"] == "start" {
                continue;
            }
            row["id"] = json!(format!("{name}/{}", row["id"].as_str().expect("an id")));
            let v = &mut row["values"];
            let at: [f64; 3] = std::array::from_fn(|k| v["position"][k].as_f64().expect("metres"));
            v["position"] = json!(self.of(at.into()).to_array());
            v["yaw"] = json!(v["yaw"].as_f64().unwrap_or(0.0) + self.yaw);
            v["street"] = json!(street);
            if let Some(link) = v["link"].as_u64() {
                v["link"] = json!(link + u64::from(links));
            }
            all.rows.push(row);
        }
        for goal in own.reach.goals {
            all.reach.goals.push(navmesh::Goal {
                what: format!("{} in {name}", goal.what),
                at: (goal.at.iter())
                    .map(|p| self.of(p.as_dvec3()).as_vec3())
                    .collect(),
                slack: goal.slack,
            });
        }
    }
}

/// Where on `lot` a building of `size`, `grown` times it at most, stands
/// within its `setback`: as large as fits, as near the middle of its front.
fn site(lot: &Lot, size: [f64; 2], grown: f64, [front, side, back]: [f64; 3]) -> Option<Site> {
    const STEP: f64 = 0.25;
    let q = &lot.footprint;
    let along = (q[1] - q[0]).normalize_or_zero();
    let inward = along.perp();
    let steps = |from: f64, to: f64| ((to - from) / STEP + 1e-6).floor() as usize;
    let holds = |t: f64, [wide, deep]: [f64; 2]| {
        let half = wide / 2.0 + side;
        [t - half, t + half].iter().all(|x| {
            [0.0, front + deep + back].iter().all(|z| {
                let p = q[0] + along * *x + inward * *z;
                (0..q.len()).all(|i| {
                    let e = q[(i + 1) % q.len()] - q[i];
                    e.perp_dot(p - q[i]) >= -1e-6 * e.length()
                })
            })
        })
    };
    let most = size.map(|s| steps(s, s * grown));
    let larger = |by: usize| {
        let more = |k: usize| size[k] + by.min(most[k]) as f64 * STEP;
        [more(0), more(1)]
    };
    let slides = steps(0.0, lot.frontage / 2.0);
    let (size, t) = (0..=most[0].max(most[1])).rev().find_map(|by| {
        let size = larger(by);
        (0..=2 * slides)
            .map(|n| lot.frontage / 2.0 + [1.0, -1.0][n % 2] * n.div_ceil(2) as f64 * STEP)
            .find(|t| holds(*t, size))
            .map(|t| (size, t))
    })?;
    Some(Site {
        size,
        middle: q[0] + along * t + inward * (front + size[1] / 2.0),
        yaw: og_core::math::double::atan2(-inward.x, -inward.y),
        back: (lot.depth - front - size[1]).max(back),
    })
}

/// A unit draw from a seed.
fn unit(seed: u64) -> f64 {
    f64::from(og_core::hash::unit24_of64(og_core::hash::splitmix64(seed)))
}

/// Which building stands on each of `lots`, and where: the largest first,
/// each once on the free lot that holds it nearest the street's `middle`,
/// then the lots left by `share`. Err: the building no free lot holds.
fn share_out(
    lots: &[Lot],
    kinds: &[Building],
    setback: [f64; 3],
    middle: DVec2,
) -> Result<Vec<Option<(usize, Site)>>, usize> {
    let size = |k: usize| kinds[k].size.or(uses::usual(kinds[k].r#use).map(|u| u.0));
    let stands = |lot: &Lot, k: usize| {
        let grown = if kinds[k].size.is_some() { 1.0 } else { GROWN };
        site(lot, size(k).expect("a building's use"), grown, setback)
    };
    let mut out: Vec<Option<(usize, Site)>> = vec![None; lots.len()];
    let mut order: Vec<usize> = (0..kinds.len()).collect();
    let wide = |k: &usize| size(*k).map_or(0.0, |s| s[0]);
    order.sort_by(|a, b| wide(b).total_cmp(&wide(a)));
    for k in order {
        let (i, s) = (lots.iter().enumerate())
            .filter(|(i, _)| out[*i].is_none())
            .filter_map(|(i, lot)| Some((i, stands(lot, k)?)))
            .min_by(|a, b| {
                let off = |s: &Site| s.middle.distance(middle);
                off(&a.1).total_cmp(&off(&b.1))
            })
            .ok_or(k)?;
        out[i] = Some((k, s));
    }
    for (lot, out) in lots.iter().zip(&mut out).filter(|(_, o)| o.is_none()) {
        let fits: Vec<(usize, Site)> = (0..kinds.len())
            .filter(|k| kinds[*k].share != Some(0.0))
            .filter_map(|k| Some((k, stands(lot, k)?)))
            .collect();
        let share = |k: usize| kinds[k].share.unwrap_or(1.0);
        let mut at = unit(lot.seed) * fits.iter().map(|f| share(f.0)).sum::<f64>();
        *out = (fits.iter())
            .find(|f| {
                at -= share(f.0);
                at < 0.0
            })
            .or(fits.last())
            .copied();
    }
    Ok(out)
}

/// What stands along a street that names no buildings.
fn usual() -> Vec<Building> {
    let kind = |of: Use, share: f64| Building {
        r#use: of,
        share: Some(share),
        size: None,
        storeys: None,
        rooms: None,
        make: None,
        density: None,
    };
    vec![
        kind(Use::Tavern, 0.0),
        kind(Use::Shop, 1.0),
        kind(Use::House, 3.0),
    ]
}

/// The pavements as they are walked: each block's top, `kerb` metres up, and
/// its sides.
fn pavements(blocks: &[og_shape::generators::layout::Block], kerb: f64) -> Mesh {
    let mut m = Mesh::default();
    for block in blocks {
        let ring = &block.pavement;
        let first = m.positions.len() as u32;
        let n = ring.len() as u32;
        for y in [kerb, -0.1] {
            for p in ring {
                m.positions.push([p.x as f32, y as f32, p.y as f32]);
            }
        }
        // Counter-clockwise in x and z is clockwise from above.
        for i in 1..n - 1 {
            m.indices.extend([first, first + i + 1, first + i]);
        }
        for i in 0..n {
            let (a, b) = (first + i, first + (i + 1) % n);
            m.indices.extend([a, b, b + n, a, b + n, a + n]);
        }
    }
    m
}

pub(super) fn build(rel: &str, d: &PlaceInput, materials: &[Material]) -> Result<Output, String> {
    if d.size.is_some() || d.storeys.is_some() || d.rooms.is_some() {
        return Err("a street has no size, storeys or rooms: its plan's buildings have".into());
    }
    let none = Default::default();
    let plan = d.plan.as_ref().unwrap_or(&none);
    let mut kinds = plan.buildings.clone().unwrap_or_else(usual);
    if kinds.iter().any(|k| k.r#use == Use::Street) {
        return Err("plan.buildings: a street is no building".into());
    }
    for k in &mut kinds {
        k.make = k.make.or(d.make);
        k.density = k.density.or(d.density);
    }
    let seed = d.seed.unwrap_or(0);
    let setback = plan.setback.unwrap_or([2.0, 1.2, 4.0]);
    let kerb = plan.kerb.unwrap_or(0.12);
    let (name, points, width, sidewalk) = match &plan.street {
        Some(s) => (s.name.clone(), s.points.clone(), s.width, s.sidewalk),
        None => (None, vec![[-30.0, 0.0], [30.0, 0.0]], None, None),
    };
    let street = StreetDesc {
        name: name.unwrap_or_else(|| "street".into()),
        points: points.into_iter().map(DVec2::from_array).collect(),
        width: width.unwrap_or(6.5),
        sidewalk: sidewalk.unwrap_or(2.4),
    };
    let lots = match &plan.lots {
        Some(l) => LotsDesc {
            width: l.width,
            depth: l.depth,
        },
        None => LotsDesc {
            width: [12.6, 18.0],
            depth: [17.0, 19.0],
        },
    };
    // Along the kerb the lamps, at the pavement's back what one sits on.
    let along = |name: &str, every: f64, kerb: f64| parse::Prop {
        desc: PropDesc {
            name: name.into(),
            every,
            jitter: 1.0,
            kerb,
            corners: false,
            street: None,
        },
        model: String::new(),
        collider: None,
    };
    let back = street.sidewalk - 0.35;
    let mut district = parse::District {
        seed: seed.into(),
        region: Region::Along {
            depth: lots.depth[1],
            street: street.clone(),
        },
        grid: None,
        streets: Vec::new(),
        kerb,
        lots,
        buildings: parse::Buildings {
            // A place dresses its fronts itself.
            fittings: None,
            density: 0.0,
            rules: Vec::new(),
            pieces: None,
        },
        props: match street.sidewalk > 1.6 {
            true => vec![along("streetlamp", 17.0, 0.4), along("seat", 26.0, back)],
            false => Vec::new(),
        },
        materials: String::new(),
        cells: None,
        hlod: None,
        terrain: None,
    };
    let ends = [street.points[0], *street.points.last().expect("two points")];
    let mut tried = Err(0);
    for n in 0..LAYOUTS {
        district.seed = u64::from(seed) | n << 32;
        let laid = build::plan(&district)?;
        match share_out(&laid.lots, &kinds, setback, (ends[0] + ends[1]) / 2.0) {
            Ok(stands) => {
                tried = Ok((laid, stands));
                break;
            }
            Err(k) => tried = Err(k),
        }
    }
    let (mut laid, stands) = tried.map_err(|k| {
        let [front, side, behind] = setback;
        let [wide, deep] = (kinds[k].size)
            .or(uses::usual(kinds[k].r#use).map(|u| u.0))
            .expect("a building's use");
        format!(
            "plan.buildings: no lot along the street is left for the {} of {wide} by {deep} m, which needs one {:.1} m wide and {:.1} m deep (plan.lots, plan.setback) or a longer street",
            format!("{:?}", kinds[k].r#use).to_lowercase(),
            wide + 2.0 * side,
            deep + front + behind,
        )
    })?;

    // The ground, the roadway and the pavements.
    let mut stand = Stand::new(rel, d, materials);
    let sites = std::mem::take(&mut laid.sites);
    let surface = build::build(rel, &district, &laid, materials, None)?;
    stand.raiser.models.extend(surface.models);
    let edge = (laid.blocks.iter()).flat_map(|b| b.pavement.iter().copied());
    let (lo, hi) = edge.fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |a, p| {
        (a.0.min(p), a.1.max(p))
    });
    let (mid, size) = ((lo + hi) / 2.0, hi - lo + DVec2::splat(2.0 * YARD));
    let ground = (
        DVec3::new(mid.x, 0.0, mid.y),
        DVec3::new(size.x, 0.4, size.y),
    );
    // Where the street's navmesh counts its cells from: the least corner of
    // all it is baked of.
    let corner = ground.0 - DVec3::new(size.x / 2.0, ground.1.y + UNDER, size.y / 2.0);
    // The roadway lies on it.
    let mut entities = vec![stand.ground(ground, UNDER, seed.into())?];
    for e in surface.scene.entities {
        entities.push(serde_json::to_value(e).map_err(|e| e.to_string())?);
    }
    if kerb > 0.0 {
        let id = format!("{rel}#pavements");
        let glb = collision_glb(&pavements(&laid.blocks, kerb))?;
        stand.raiser.models.push((format!("{id}#collision"), glb));
        entities.push(json!({
            "name": format!("{rel}/pavements"),
            "components": {
                "og.Transform": {},
                "og.Collider": {"shape": "trimesh", "mesh": {"$ogRef": format!("{id}#collision")}},
            },
        }));
    }

    // Where one starts, and where enemies come from: its two ends.
    let dir = (street.points[1] - ends[0]).normalize();
    let beside = dir.perp() * ((street.width + street.sidewalk) / 2.0);
    let from = ends[0]
        + dir * 2.0
        + if street.sidewalk > 0.0 {
            beside
        } else {
            DVec2::ZERO
        };
    let up = if street.sidewalk > 0.0 { kerb } else { 0.0 };
    let start = DVec3::new(from.x, up, from.y);
    let facing = |v: DVec2| og_core::math::double::atan2(v.x, v.y);
    let last = street.points[street.points.len() - 2] - ends[1];
    let last = last.normalize();
    let far = ends[1] + last * 3.0;
    let far = DVec3::new(far.x, 0.0, far.y);
    let abreast = (street.width / 0.8).floor().max(1.0) as u32;
    let mut spots = Spots {
        rows: vec![
            json!({"id": "start", "values": {
                "kind": "start", "position": start.to_array(), "yaw": facing(dir), "street": street.name,
            }}),
            json!({"id": "spawn-street", "values": {
                "kind": "spawn", "position": far.to_array(), "yaw": facing(last), "street": street.name,
                "size": [street.width, 3.0, 4.0], "capacity": abreast * 5,
            }}),
        ],
        reach: navmesh::Reach {
            start: start.as_vec3(),
            goals: vec![navmesh::Goal {
                what: "the street's far end".into(),
                at: vec![far.as_vec3()],
                slack: 0.25,
            }],
        },
    };

    // Each lot's building.
    let near = plan.interiors.unwrap_or(14.0);
    let group = og_core::hash::hash_bytes(rel.as_bytes()) as u32;
    let mut kits: Vec<((String, u64), Kit)> = Vec::new();
    let (mut links, mut warnings, mut scenes) = (0, Vec::new(), Vec::new());
    let mut doors: Vec<DVec2> = Vec::new();
    // What stands outdoors: its kit, its kind there and its place.
    let mut outside: Vec<(usize, usize, Move)> = Vec::new();
    let stood = laid.lots.iter().zip(&stands).enumerate();
    for (n, (lot, stands)) in stood {
        let Some((k, s)) = stands else {
            warnings.push(format!(
                "lot {n}, {:.1} m wide and {:.1} m deep, stands empty: it holds none of the plan's buildings",
                lot.frontage, lot.depth
            ));
            continue;
        };
        let kind = &kinds[*k];
        let mut w = uses::wanted(kind, s.size, [setback[1], s.back]);
        let how = (format!("{:?}", w.make), w.density.to_bits());
        let at = match kits.iter().position(|(h, _)| *h == how) {
            Some(at) => at,
            None => {
                let tag = match kits.len() {
                    0 => String::new(),
                    n => format!("kit-{}-", n + 1),
                };
                kits.push((how, Kit::new(w.make, seed, w.density, &tag)?));
                kits.len() - 1
            }
        };
        let kit = &kits[at].1;
        let name = format!("building-{n}");
        let house = format!("{rel}/{name}");
        let asked = kind.storeys.is_some();
        let to = Move {
            to: DVec3::new(s.middle.x, kerb, s.middle.y),
            yaw: s.yaw,
        };
        let ((desc, made, own), warning) = settle_down(
            &mut w,
            kit,
            lot.seed as u32,
            &house,
            asked,
            Some((to, corner)),
        )
        .map_err(|e| format!("{name}: {e}"))?;
        warnings.extend(warning.map(|e| format!("{name}: {e}")));
        let front = to.of(own.reach.start.as_dvec3());
        doors.push(DVec2::new(front.x, front.z));
        to.spots(own, &name, &street.name, links, &mut spots);
        links += leaves(&made).len() as u32;
        for l in dress::front(&w, kit, &made, lot.seed) {
            let place = Move {
                to: to.of(l.position),
                yaw: to.yaw + l.yaw,
            };
            outside.push((at, l.kind, place));
        }
        let id = format!("{rel}#{name}");
        let (mut entity, inside) =
            stand.building([&id, &house, &house], (&w, kit), (&desc, &made))?;
        let turn = to.turn().as_quat().to_array();
        entity["components"]["og.Transform"] = json!({
            "position": to.of(DVec3::Y * made.floor).as_vec3().to_array(), "quaternion": turn,
        });
        entities.push(entity);
        // Its rooms, there while someone is near.
        let rooms = format!("{id}#rooms");
        let mut scene = scene_of(inside)?;
        let beams = (stand.raiser.models.iter())
            .map(|(m, _)| m)
            .filter(|m| m.starts_with(&format!("{id}#beams-")));
        scene.streams = serde_json::from_value(json!({
            format!("place-{group:08x}-{n}"): {
                "assets": beams.map(|m| json!({"$ogRef": m})).collect::<Vec<_>>(),
                "trigger": {"kind": "cell"},
            },
        }))
        .map_err(|e| format!("its scene: {e}"))?;
        scenes.push((rooms.clone(), scene));
        let bounds = DVec3::new(s.size[0], 2.0 * made.top, s.size[1]);
        let cell = texts::cell(
            &format!("{house}/rooms"),
            &rooms,
            (to.to, to.turn()),
            bounds,
            near,
        );
        entities.push(serde_json::to_value(cell).map_err(|e| e.to_string())?);
    }

    // Along the pavements, clear of the ways to the doors and of the start.
    let kit = &kits.first().ok_or("no building stands along it")?.1;
    let mut placed: Vec<DVec2> = Vec::new();
    for s in &sites {
        let name = district.props[s.prop].desc.name.as_str();
        let (kind, _) = kit.called(name).next().expect("a thing of the kit");
        let clear = |p: &DVec2, by: f64| p.distance(s.position) > by;
        if doors.iter().all(|p| clear(p, 2.0))
            && clear(&from, 1.5)
            && placed.iter().all(|p| clear(p, 1.6))
        {
            placed.push(s.position);
            let place = Move {
                to: DVec3::new(s.position.x, kerb, s.position.y),
                yaw: facing(s.facing),
            };
            outside.push((0, kind, place));
        }
    }
    let outside = (outside.iter()).map(|(kit, kind, place)| (&kits[*kit].1.0[*kind], *place));
    for (name, thing, place) in numbered(outside) {
        let id = format!("{rel}/{name}");
        entities.push(stand.thing(&id, thing, place.to, place.yaw));
        for (n, u) in thing.uses.iter().enumerate() {
            let stands = place.of(DVec3::new(u.at[0], 0.0, u.at[1]));
            spots
                .rows
                .push(json!({"id": format!("{name}-{}", n + 1), "values": {
                    "kind": u.does.kind, "role": u.does.role, "use": u.does.r#use,
                    "position": stands.to_array(), "yaw": place.yaw + u.turn, "street": street.name,
                }}));
            spots.reach.goals.push(navmesh::Goal {
                what: format!("where one can {} at {name}", u.does.r#use),
                at: vec![stands.as_vec3()],
                slack: 0.7,
            });
        }
    }
    let mut out = stand.finish(entities, spots, warnings)?;
    out.scenes = scenes;
    out.streets = terrain::lines(&laid, None);
    Ok(out)
}
