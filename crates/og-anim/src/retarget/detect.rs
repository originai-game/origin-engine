//! Resolve imported roles before inferring anything from the rest skeleton.
use super::*;

type Nodes = [u32; HUMAN_BONE_COUNT];

pub(super) fn ancestor(s: &SkeletonAsset, mut n: u32, parent: u32) -> bool {
    while n != NONE && n > parent {
        n = s.nodes[n as usize].parent;
    }
    n == parent && n != NONE
}

pub(super) fn mapped_parent(nodes: &Nodes, b: usize) -> u32 {
    let mut p = parent_bone(b);
    while p != usize::MAX && nodes[p] == NONE {
        p = parent_bone(p);
    }
    nodes.get(p).copied().unwrap_or(NONE)
}

// Prefer a connected body over e.g. a namespace with thirty finger names.
fn score(s: &SkeletonAsset, m: &HumanoidMap) -> (usize, usize) {
    let connected = (1..FINGERS[0])
        .filter(|&b| ancestor(s, m.nodes[b], mapped_parent(&m.nodes, b)))
        .count();
    (connected, m.count())
}

fn ambiguity(s: &SkeletonAsset, b: usize, choices: &[u32]) -> String {
    let names: Vec<_> = choices
        .iter()
        .map(|&n| format!("#{n} {:?}", s.nodes[n as usize].name))
        .collect();
    let role = HUMAN_BONES[b];
    format!(
        "ambiguous {role}: {}; give the nodes unique names and set file.rig({{bones: {{{role}: '<node>'}}}}); run og cook --report rig.md on the skinned model without libraries for a draft",
        names.join(", ")
    )
}

pub(super) fn infer(
    s: &SkeletonAsset,
    scheme: Option<&str>,
    overrides: &[Option<u32>; HUMAN_BONE_COUNT],
) -> (HumanoidMap, Option<String>) {
    let mut map = HumanoidMap {
        scheme: "none".into(),
        nodes: overrides.map(|n| n.unwrap_or(NONE)),
        sources: overrides.map(|n| if n.is_some() { "custom" } else { "none" }),
        foot_height: None,
    };
    let mut fixed = overrides.map(|n| n.is_some());
    if scheme.is_none() {
        for row in &s.human_bones {
            let b = row.bone as usize;
            if !fixed[b] && !map.nodes.contains(&row.node) {
                fixed[b] = true;
                map.nodes[b] = row.node;
                map.sources[b] = "embedded";
                map.scheme = "vrm".into();
            }
        }
    }
    if fixed.iter().all(|&x| x) {
        return (map, None);
    }

    let mut schemes: Vec<_> = SCHEMES
        .into_iter()
        .filter(|&name| scheme.is_none_or(|forced| forced == name))
        .map(|name| HumanoidMap::with_scheme(s, name).expect("validated scheme"))
        .collect();
    schemes.sort_by_cached_key(|m| std::cmp::Reverse(score(s, m)));
    let primary = &schemes[0];
    if map.scheme == "none" && (primary.count() > 0 || scheme.is_some()) {
        map.scheme.clone_from(&primary.scheme);
    }
    // A node with two readings (e.g. LeftLeg) belongs to the connected
    // scheme. Other conventions can still supply missing roles.
    let mut choices: [Vec<u32>; HUMAN_BONE_COUNT] = std::array::from_fn(|_| Vec::new());
    let mut named_by = vec!["none"; s.nodes.len()];
    for (i, node) in s.nodes.iter().enumerate() {
        // Tripo hangs the legs from a Pelvis under its Hip, the hips of others.
        if primary.scheme == "tripo" && local_name(&node.name) == "Pelvis" {
            continue;
        }
        for m in &schemes {
            let Some(b) = m
                .nodes
                .iter()
                .position(|&n| n == i as u32)
                .or_else(|| classify(&m.scheme, &node.name))
            else {
                continue;
            };
            // Numbering can include a metacarpal or a terminal marker.
            // Never mix two conventions within a finger.
            if b >= FINGERS[0] && m.scheme != primary.scheme {
                let start = b - (b - FINGERS[0]) % 3;
                if primary.nodes[start..start + 3].iter().any(|&n| n != NONE)
                    || m.nodes[start..start + 3].contains(&NONE)
                {
                    continue;
                }
            }
            if !fixed[b] && !map.nodes.contains(&(i as u32)) {
                choices[b].push(i as u32);
                named_by[i] = m.sources[b];
            }
            break;
        }
    }
    for (b, candidates) in choices.iter().enumerate() {
        if let [n] = candidates[..] {
            map.nodes[b] = n;
            map.sources[b] = named_by[n as usize];
        }
    }
    let mut conflict = None;
    if scheme.is_none() && map.nodes[..22].contains(&NONE) {
        let (body, issue) = rest_body(s, &map.nodes);
        conflict = issue;
        for (b, n) in body.into_iter().enumerate() {
            if !fixed[b]
                && n != NONE
                && map.nodes[b] == NONE
                && !map.nodes.contains(&n)
                && (choices[b].is_empty() || choices[b].contains(&n))
            {
                map.nodes[b] = n;
                map.sources[b] = "topology";
                if map.scheme == "none" {
                    map.scheme = "topology".into();
                }
            }
        }
    }
    for (b, candidates) in choices.iter_mut().enumerate() {
        if candidates.len() < 2 || map.nodes[b] != NONE {
            continue;
        }
        let p = mapped_parent(&map.nodes, b);
        if p != NONE {
            candidates.retain(|&n| ancestor(s, n, p));
        }
        if let [n] = candidates[..] {
            map.nodes[b] = n;
            map.sources[b] = named_by[n as usize];
        } else if !candidates.is_empty() {
            conflict.get_or_insert_with(|| ambiguity(s, b, candidates));
        }
    }
    (map, conflict)
}

/// Y-up bind pose. Look for two long downward segments on each side of
/// one pelvis. Toes give forward (hence left) independently of model yaw.
fn rest_body(s: &SkeletonAsset, known: &Nodes) -> ([u32; 22], Option<String>) {
    let mut body = [NONE; 22];
    let pose = s.model_space(&s.rest_pose());
    let pos = |n: u32| pose[n as usize].translation;
    let mut kids = vec![Vec::new(); s.nodes.len()];
    for (i, node) in s.nodes.iter().enumerate() {
        if node.parent != NONE {
            kids[node.parent as usize].push(i as u32);
        }
    }
    let children = |i: u32| kids[i as usize].iter().copied();
    let down = |a, b| {
        let v: Vec3 = pos(a) - pos(b);
        v.y > 0.8 * v.length()
    };
    let mut pairs = Vec::new();
    for h in 0..kids.len() as u32 {
        if kids[h as usize].len() < 3 || (known[HIPS] != NONE && known[HIPS] != h) {
            continue;
        }
        let mut legs = Vec::new();
        for thigh in children(h) {
            for knee in children(thigh).filter(|&k| down(thigh, k)) {
                for foot in children(knee).filter(|&f| down(knee, f)) {
                    let length = pos(thigh).y - pos(foot).y;
                    let fraction = (pos(thigh).y - pos(knee).y) / length;
                    if (0.3..0.7).contains(&fraction) && pos(thigh).distance(pos(h)) < length * 0.5
                    {
                        legs.push(([thigh, knee, foot], length));
                    }
                }
            }
        }
        if let [(a, l), (b, r)] = legs[..]
            && l.min(r) > 0.7 * l.max(r)
            && (pos(a[0]) - pos(h))
                .with_y(0.)
                .dot((pos(b[0]) - pos(h)).with_y(0.))
                < 0.0
            && pos(a[0]).distance(pos(b[0])) > l * 0.05
        {
            pairs.push((h, [a, b], (l + r) * 0.5));
        }
    }
    let [(hips, mut legs, length)] = pairs[..] else {
        let issue = (pairs.len() > 1)
            .then(|| ambiguity(s, HIPS, &pairs.iter().map(|p| p.0).collect::<Vec<_>>()));
        return (body, issue);
    };
    body[HIPS] = hips;
    let toe = |foot| children(foot).filter(move |&n| pos(n).distance(pos(foot)) > length * 0.04);
    let mut forward = Vec3::ZERO;
    for leg in legs {
        if let [t] = toe(leg[2]).collect::<Vec<_>>()[..] {
            forward += pos(t) - pos(leg[2]);
        }
    }
    let across = pos(legs[0][0]) - pos(legs[1][0]);
    let facing = Vec3::Y.cross(forward).dot(across);
    let anchored = |side: usize, leg: usize| {
        let base = LEG[side];
        known[base..base + 4]
            .iter()
            .any(|&n| ancestor(s, n, legs[leg][0]))
    };
    let direct = anchored(0, 0) || anchored(1, 1);
    let reversed = anchored(0, 1) || anchored(1, 0);
    let swap = if direct && reversed {
        return (
            body,
            Some("conflicting left and right leg assignments; check file.rig".into()),
        );
    } else if direct {
        false
    } else if reversed {
        true
    } else if facing.abs() > 0.04 * length * across.length() {
        facing < 0.0
    } else {
        return (body, Some(ambiguity(s, LEG[0], &[legs[0][0], legs[1][0]])));
    };
    if swap {
        legs.swap(0, 1);
    }
    let left = if swap { -across } else { across }.normalize();
    for (base, leg) in LEG.into_iter().zip(legs) {
        body[base..base + 3].copy_from_slice(&leg);
        if let [t] = toe(leg[2]).collect::<Vec<_>>()[..] {
            body[base + 3] = t;
        }
    }
    // Follow the central rising chain to the shoulder fork. Require two
    // outward arm chains so a head accessory cannot extend the spine.
    let mut trunk = hips;
    let mut spine = Vec::new();
    for _ in SPINE..=UPPER_CHEST {
        let up: Vec<_> = children(trunk)
            .filter(|&n| {
                let d = pos(n) - pos(trunk);
                d.y > length * 0.02 && d.dot(left).abs() < length * 0.08
            })
            .collect();
        let [next] = up[..] else { break };
        spine.push(next);
        trunk = next;
        let mut arms = [Vec::new(), Vec::new()];
        let parent = |i: u32| s.nodes.get(i as usize).map_or(NONE, |n| n.parent);
        for hand in trunk + 1..kids.len() as u32 {
            let elbow = parent(hand);
            let arm = parent(elbow);
            let shoulder = parent(arm);
            if parent(shoulder) != trunk {
                continue;
            }
            let side = usize::from((pos(hand) - pos(trunk)).dot(left) < 0.0);
            let outward = if side == 0 { left } else { -left };
            let chain = [shoulder, arm, elbow, hand];
            if (pos(arm) - pos(trunk)).dot(outward) > length * 0.08
                && (pos(elbow) - pos(arm)).dot(outward) > length * 0.1
                && (pos(hand) - pos(elbow)).dot(outward) > length * 0.1
                && chain.iter().enumerate().all(|(k, &n)| {
                    matches!(known[ARM[side] + k], NONE) || known[ARM[side] + k] == n
                })
            {
                arms[side].push(chain);
            }
        }
        if arms.iter().all(|a| !a.is_empty()) {
            body[SPINE..SPINE + spine.len()].copy_from_slice(&spine);
            for (base, mut candidates) in ARM.into_iter().zip(arms) {
                // A fan of fingers distinguishes the wrist from roll helpers
                // at the exact same bind point and from clothing chains.
                let fingers = |c: &[u32; 4]| kids[c[3] as usize].len() >= 3;
                if candidates.iter().any(fingers) {
                    candidates.retain(fingers);
                }
                for k in 0..4 {
                    let mut nodes: Vec<_> = candidates.iter().map(|c| c[k]).collect();
                    nodes.sort_unstable();
                    nodes.dedup();
                    if nodes.len() > 1 {
                        return (body, Some(ambiguity(s, base + k, &nodes)));
                    }
                    body[base + k] = nodes[0];
                }
            }
            let necks: Vec<_> = children(trunk)
                .filter(|&n| ![body[6], body[10]].contains(&n) && pos(n).y > pos(trunk).y)
                .collect();
            if let [neck] = necks[..]
                && let [head] = kids[neck as usize][..]
            {
                body[NECK] = neck;
                body[HEAD] = head;
            }
            break;
        }
    }
    (body, None)
}
