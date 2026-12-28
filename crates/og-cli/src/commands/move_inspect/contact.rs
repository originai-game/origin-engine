//! Weapon measurements on the same poses as the move track. The weapon
//! origin is the main grip, not necessarily the anatomical wrist.

use og_anim::cooked::{CookedAnimation, SkinStream};
use og_anim::{MoveProbe, NONE, Pose, SkeletonAsset, Trs};
use og_cook::runtime::CookedModel;
use og_core::glam::{DVec3, Vec3};
use serde_json::{Value, json};
use std::fmt::Write as _;

// A weapon may be a single mesh. Use the marked extent along the blade,
// keeping actual POSITION entries (including seam duplicates), not samples
// on the centreline or vertices of the handle behind the guard.
pub(super) fn retain_blade(vertices: &mut Vec<Vec3>, [root, tip]: [Vec3; 2]) {
    let dir = tip - root;
    let length = dir.length_squared();
    vertices.retain(|p| {
        let t = (*p - root).dot(dir) / length;
        (-1e-6..=1.000001).contains(&t)
    });
}

fn under(s: &SkeletonAsset, mut node: u32, ancestor: u32) -> bool {
    while node != NONE {
        if node == ancestor {
            return true;
        }
        node = s.nodes[node as usize].parent;
    }
    false
}

fn arm(s: &SkeletonAsset, probe: &MoveProbe, socket: u32) -> Option<[u32; 4]> {
    probe.arms.iter().copied().find(|a| under(s, socket, a[2]))
}

pub(super) struct Part<'a> {
    node: usize,
    skin: u32,
    stream: &'a SkinStream,
    positions: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
}

// A socket can be several nodes below the hand. Include all its fingers
// in the exclusion, but keep the forearm and a free opposite hand. A back
// or belt attachment must not exclude the entire spine or pelvis subtree.
pub(super) fn body<'a>(
    anim: &'a CookedAnimation,
    model: &CookedModel,
    probe: &MoveProbe,
) -> Vec<Part<'a>> {
    let s = &anim.skeleton;
    let hands = [Some(probe.hand), probe.off_hand.map(|(n, _)| n)]
        .map(|n| n.and_then(|n| arm(s, probe, n)).map(|a| a[2]));
    let mut parts = Vec::new();
    for (node, (&skin, n)) in anim.node_skins.iter().zip(&s.nodes).enumerate() {
        let Some(bind) = s.skins.get(skin as usize) else {
            continue;
        };
        let holding: Vec<_> = bind
            .joints
            .iter()
            .map(|&j| hands.iter().flatten().any(|&h| under(s, j, h)))
            .collect();
        for stream in anim
            .skin_streams
            .iter()
            .filter(|st| st.mesh == n.mesh as usize)
        {
            // Different blobs supply the geometry and skin. A mismatched
            // stream cannot establish that the blade is clear.
            let Some(p) = model.primitives.get(stream.primitive) else {
                return Vec::new();
            };
            if p.vertices.len() != stream.joints.len()
                || stream.joints.iter().zip(&stream.weights).any(|(j, w)| {
                    j.iter()
                        .zip(w)
                        .any(|(&joint, &weight)| weight > 0. && joint as usize >= holding.len())
                })
            {
                return Vec::new();
            }
            let lod = p.lods[0];
            let triangles = body_triangles(
                stream,
                &holding,
                &p.indices[lod.first..lod.first + lod.count],
            );
            if !triangles.is_empty() {
                parts.push(Part {
                    node,
                    skin,
                    stream,
                    positions: p.vertices.iter().map(|v| Vec3::from(v.position)).collect(),
                    triangles,
                });
            }
        }
    }
    parts
}

fn body_triangles(stream: &SkinStream, holding: &[bool], indices: &[u32]) -> Vec<[u32; 3]> {
    let weights: Vec<f32> = stream
        .joints
        .iter()
        .zip(&stream.weights)
        .map(|(j, w)| {
            j.iter()
                .zip(w)
                .filter_map(|(&joint, &weight)| {
                    (weight > 0. && holding[joint as usize]).then_some(weight)
                })
                .sum()
        })
        .collect();
    // Interpolated hand weight at the centroid, not just the first joint.
    indices
        .as_chunks::<3>()
        .0
        .iter()
        .copied()
        .filter(|tri| tri.iter().map(|&i| weights[i as usize]).sum::<f32>() < 1.5)
        .collect()
}

fn intersections(
    s: &SkeletonAsset,
    pose: &Pose,
    parts: &[Part<'_>],
    grip: Trs,
    blade: &[Vec3],
    segment: [Vec3; 2],
) -> (Option<usize>, Option<usize>) {
    if parts.is_empty() {
        return (None, None);
    }
    let drawn = s.drawn(&pose.visible);
    let matrices = s.model_matrices(&pose.nodes);
    let mut palette = Vec::new();
    let mut points = Vec::new();
    let mut triangles = Vec::new();
    let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for part in parts.iter().filter(|p| drawn[p.node]) {
        s.palette_from_model(part.skin, &matrices, &mut palette);
        let base = points.len() as u32;
        for (i, &p) in part.positions.iter().enumerate() {
            let mut q = Vec3::ZERO;
            for (&j, &w) in part.stream.joints[i].iter().zip(&part.stream.weights[i]) {
                if w > 0. {
                    q += palette[j as usize].transform_point3(p) * w;
                }
            }
            lo = lo.min(q);
            hi = hi.max(q);
            points.push(q.as_dvec3());
        }
        triangles.extend(part.triangles.iter().map(|tri| tri.map(|i| base + i)));
    }
    if triangles.is_empty() {
        return (None, None);
    }
    // Both ends of a low-poly blade can be outside while its middle passes
    // through the torso. Report surface hits separately from interior points.
    let [a, b] = segment.map(|p| p.as_dvec3());
    let hits = triangles
        .iter()
        .filter(|tri| {
            let t = tri.map(|i| points[i as usize]);
            let [x, y, z] = t;
            x.min(y).min(z).cmple(a.max(b)).all()
                && x.max(y).max(z).cmpge(a.min(b)).all()
                && !og_shape::boolean::selfcheck::degenerate(t)
                && og_shape::boolean::selfcheck::segment_meets_tri(a, b, t)
        })
        .count();
    let samples: Vec<DVec3> = blade
        .iter()
        .map(|&p| grip.transform_point(p))
        .filter(|p| p.cmpge(lo).all() && p.cmple(hi).all())
        .map(|p| p.as_dvec3())
        .collect();
    let count =
        (!blade.is_empty()).then(|| og_shape::boolean::count_inside(&points, &triangles, &samples));
    (count, Some(hits))
}

pub(super) fn measure(
    s: &SkeletonAsset,
    probe: &MoveProbe,
    axis_point: Vec3,
    vertices: &[Vec3],
    body: &[Part<'_>],
    pose: &Pose,
    m: &[Trs],
) -> Value {
    let grip = m[probe.hand as usize];
    let at = |node: u32| m.get(node as usize).map(|p| p.translation);
    let blade = probe.blade.map(|p| grip.transform_point(p));
    let holding = arm(s, probe, probe.hand);
    let palm = holding.and_then(|[_, _, wrist, middle]| {
        let a = at(wrist)?;
        let b = at(middle)?;
        (a != b).then_some((a + b) * 0.5)
    });
    let axis = (grip.transform_point(axis_point) - grip.translation).try_normalize();
    let angle = holding.and_then(|[_, elbow, wrist, _]| {
        let forearm = (at(wrist)? - at(elbow)?).try_normalize()?;
        let direction = (blade[1] - blade[0]).try_normalize()?;
        Some(forearm.dot(direction).clamp(-1., 1.).acos().to_degrees())
    });
    let (inside, hits) = intersections(s, pose, body, grip, vertices, blade);
    json!({
        "gripPalmMetres": palm.map(|p| p.distance(grip.translation)),
        "gripAxisPalmMetres": palm.zip(axis).map(|(p,a)| (p-grip.translation).cross(a).length()),
        "bladeForearmDegrees": angle,
        "bladeVerticesInside": inside,
        "bladeAxisTriangleHits": hits,
    })
}

const METRICS: [(&str, &str, &str); 5] = [
    ("gripPalmMetres", "grip centre to palm centre", " mm"),
    ("gripAxisPalmMetres", "grip axis to palm centre", " mm"),
    ("bladeForearmDegrees", "blade to forearm", "°"),
    (
        "bladeAxisTriangleHits",
        "skin triangles touched by blade axis",
        "",
    ),
    (
        "bladeVerticesInside",
        "blade vertices inside skinned body",
        "",
    ),
];

pub(super) fn report(result: &mut Value, rows: Vec<Value>) {
    for (key, _, _) in METRICS {
        let mut summary = Value::Null;
        for (i, row) in rows.iter().enumerate() {
            let Some(x) = row[key].as_f64() else { continue };
            if summary["peak"].as_f64().is_none_or(|v| x > v) {
                summary["peak"] = row[key].clone();
                summary["tick"] = json!(i);
            }
            if key == "bladeForearmDegrees" && summary["min"].as_f64().is_none_or(|v| x < v) {
                summary["min"] = row[key].clone();
                summary["minTick"] = json!(i);
            }
        }
        result[key] = summary;
    }
    for (i, row) in rows.into_iter().enumerate() {
        for (key, _, _) in METRICS {
            result["perTick"][i][key] = row[key].clone();
        }
    }
}

pub(super) fn human(v: &Value, out: &mut String) {
    let _ = writeln!(
        out,
        "  palm: wrist–middle knuckle midpoint; blade: {} vertices in marked span, skin winding estimate excluding holding hands",
        v["weapon"]["bladeVertices"]
    );
    for (key, label, unit) in METRICS {
        let summary = &v[key];
        let show = |x: &Value| match (x.as_f64(), unit) {
            (None, _) => "n/a".to_string(),
            (Some(n), " mm") => format!("{:.2}", n * 1000.),
            (Some(n), "°") => format!("{n:.2}"),
            _ => x.to_string(),
        };
        if summary.is_null() {
            let _ = writeln!(out, "  {label}: not measurable");
            continue;
        }
        let _ = write!(
            out,
            "  {label}: peak {}{unit} at tick {}",
            show(&summary["peak"]),
            summary["tick"]
        );
        if let Some(min) = summary.get("min") {
            let _ = write!(
                out,
                ", min {}{unit} at tick {}",
                show(min),
                summary["minTick"]
            );
        }
        let _ = write!(out, "; by tick from 0:");
        for row in v["perTick"].as_array().into_iter().flatten() {
            let _ = write!(out, " {}", show(&row[key]));
        }
        out.push('\n');
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_anim::cooked::Wear;
    use og_anim::{SkeletonNode, Skin};
    use og_core::glam::Mat4;

    fn node(parent: u32, translation: Vec3) -> SkeletonNode {
        SkeletonNode {
            parent,
            mesh: NONE,
            name: String::new(),
            rest: Trs {
                translation,
                ..Trs::IDENTITY
            },
        }
    }

    #[test]
    fn socket_is_not_the_wrist_and_axis_distance_is_not_centre_distance() {
        let s = SkeletonAsset {
            nodes: vec![
                node(NONE, -Vec3::X),
                node(0, Vec3::X),
                node(1, 0.1 * Vec3::X),
                node(1, Vec3::new(0.04, 0.02, 0.)),
            ],
            ..Default::default()
        };
        let pose = Pose::rest(&s);
        let m = s.model_space(&pose.nodes);
        let mut probe = MoveProbe {
            hand: 3,
            blade: [Vec3::Y, 2. * Vec3::Y],
            edge: Vec3::Z,
            off_hand: None,
            feet: [NONE; 2],
            arms: [[NONE; 4], [NONE, 0, 1, 2]],
            root: NONE,
        };
        let row = measure(&s, &probe, Vec3::Y, &[], &[], &pose, &m);
        assert!((row["gripAxisPalmMetres"].as_f64().unwrap() - 0.01).abs() < 1e-6);
        assert!((row["gripPalmMetres"].as_f64().unwrap() - 0.0005_f64.sqrt()).abs() < 1e-6);
        assert_eq!(row["bladeForearmDegrees"], 90.0);
        assert!(row["bladeVerticesInside"].is_null());
        probe.arms[1][3] = NONE;
        let row = measure(&s, &probe, Vec3::Y, &[], &[], &pose, &m);
        assert!(row["gripPalmMetres"].is_null());
        assert_eq!(row["bladeForearmDegrees"], 90.0);
    }

    #[test]
    fn posed_skin_counts_only_blade_vertices_and_excludes_gripping_fingers() {
        let s = SkeletonAsset {
            nodes: vec![node(NONE, Vec3::ZERO), node(0, Vec3::ZERO)],
            skins: vec![Skin {
                name: String::new(),
                joints: vec![0, 1],
                inverse_bind: vec![Mat4::IDENTITY; 2],
            }],
            ..Default::default()
        };
        let mut pose = Pose::rest(&s);
        let stream = SkinStream {
            primitive: 0,
            mesh: 0,
            wear: Wear::Painted,
            joints: vec![[0, 1, 0, 0]; 7],
            weights: [vec![[1., 0., 0., 0.]; 4], vec![[0.1, 0.9, 0., 0.]; 3]].concat(),
        };
        let triangles = body_triangles(
            &stream,
            &[false, true],
            &[0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3, 4, 5, 6],
        );
        assert_eq!(triangles.len(), 4);
        let parts = [Part {
            node: 0,
            skin: 0,
            stream: &stream,
            positions: vec![
                Vec3::ZERO,
                Vec3::X,
                Vec3::Y,
                Vec3::Z,
                Vec3::ZERO,
                Vec3::X,
                Vec3::Y,
            ],
            triangles,
        }];
        let mut blade = vec![Vec3::splat(0.01), Vec3::splat(0.2), Vec3::splat(0.8)];
        retain_blade(&mut blade, [0.1 * Vec3::Y, Vec3::Y]);
        assert_eq!(blade.len(), 2);
        let line = [Vec3::new(-1., 0.2, 0.2), Vec3::new(2., 0.2, 0.2)];
        let check = |pose: &Pose, grip| intersections(&s, pose, &parts, grip, &blade, line);
        assert_eq!(check(&pose, Trs::IDENTITY), (Some(1), Some(2)));
        assert_eq!(
            intersections(&s, &pose, &parts, Trs::IDENTITY, &[], line),
            (None, Some(2))
        );
        pose.nodes[0].translation = Vec3::X;
        assert_eq!(check(&pose, Trs::IDENTITY).0, Some(0));
        assert_eq!(check(&pose, pose.nodes[0]).0, Some(1));
        pose.visible[0] = false;
        assert_eq!(check(&pose, Trs::IDENTITY), (None, None));
    }

    #[test]
    fn unknown_ticks_are_not_zeroes_or_extrema() {
        let mut v = json!({"weapon":{"bladeVertices":10},"perTick":[{},{},{}]});
        report(
            &mut v,
            vec![
                json!({}),
                json!({"bladeVerticesInside":0,"bladeForearmDegrees":102}),
                json!({"bladeVerticesInside":3,"bladeForearmDegrees":65}),
            ],
        );
        assert_eq!(v["bladeVerticesInside"], json!({"peak":3,"tick":2}));
        assert_eq!(
            v["bladeForearmDegrees"],
            json!({"peak":102,"tick":1,"min":65,"minTick":2})
        );
        assert!(v["gripPalmMetres"].is_null());
        let mut out = String::new();
        human(&v, &mut out);
        assert!(out.contains("peak 3 at tick 2; by tick from 0: n/a 0 3"));
        assert!(out.contains("grip centre to palm centre: not measurable"));
    }
}
