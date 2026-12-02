use super::*;

/// What an emitter file is for.
#[derive(Clone, Copy)]
enum Role<'a> {
    /// Drawn with its node's look; `hosts` parents run it at once at most
    /// (1 when it is no sub-emitter).
    Drawn { hosts: f32 },
    /// A parent that draws nothing: each of its particles (an instance of
    /// its node) runs `child`'s emission while it lives; written as `leaf`.
    Parent { child: &'a str, leaf: &'a str },
}

/// An emitter file written, and where its element goes.
struct Emitted {
    id: String,
    /// The emitter's turn (its +y onto the motion) and the centre of its
    /// spawn shape, in the place's space before its scale.
    rot: Quat,
    center: Vec3,
    /// It emits as long as it lives.
    unlimited: bool,
    /// Its particles' longest life, frames.
    life: f32,
    /// What its first tenth of a second draws: particles, their size
    /// (m) and their brightest colour (none for a parent's).
    onset: (f32, f32, [f32; 4]),
}

pub(super) fn emitter(cx: &mut Ctx<'_>, chain: &[&Node], p: &Place, sch: &Schedule) {
    let node = chain[chain.len() - 1];
    let me = chain.len() - 1;
    // One instanced ancestor above the generator: it is a parent emitter
    // whose particles each run this node's emission (`subEmitter life`),
    // where Effekseer spawns this node per instance of it.
    // Only when it spawns where each instance is: an arm out from the
    // instance (a blade's tip) turns with the instance, which a
    // sub-emitter's particles, born at their parent's point, cannot.
    let outer = (0..p.generator)
        .rev()
        .find(|&i| !single(chain[i]))
        .filter(|&a| {
            let arm: Vec3 = chain[a + 1..=p.generator]
                .iter()
                .map(|n| at3(&n.location, 0.0, n.life.c()) + spawn_offset(&n.spawn))
                .sum();
            let p_sch = schedule(chain[a]);
            let simultaneous_point = p_sch
                .count
                .is_some_and(|c| p_sch.interval * (c.saturating_sub(1) as f32) < 1.0)
                && matches!(
                    &chain[a].spawn,
                    Spawn::Point(pt)
                        if pt.iter().all(|r| r.h().abs() < 1e-4 && r.c().abs() < 1e-4)
                )
                && chain[a]
                    .location
                    .iter()
                    .all(|l| l.is_fixed() && l.start().h().abs() < 1e-4)
                && chain[a].gravity.length() < 1e-4
                && chain[a].forces.is_empty();
            arm.length() * p.scale < 1e-3 && !simultaneous_point
        });
    if let Some(a) = outer {
        let rest = p.nested / count(chain[a]).map_or(8.0, |c| c as f32);
        if rest > 1.0 {
            nested_finding(cx, node, rest);
        }
        let child = Place {
            delay: 0.0,
            offset: Vec3::ZERO,
            rot: Quat::IDENTITY,
            nested: rest,
            deadline: None,
            vel: Vec3::ZERO,
            acc: Vec3::ZERO,
            ..*p
        };
        // The parent's particles move as it does: only an ancestor between
        // it and the generator is still placed where it starts.
        let moving = |n: &Node| {
            let life = n.life.c();
            n.location
                .iter()
                .any(|l| !l.is_fixed() && l.rate(life).c().abs() > 1e-4)
        };
        if !chain[a + 1..p.generator].iter().any(|n| moving(n)) {
            let me = label(node);
            cx.findings
                .retain(|f| !(f.node == me && f.what.starts_with("a moving ancestor")));
        }
        let parent_place = place(cx, &chain[..=a]);
        let parent_sch = schedule(chain[a]);
        let hosts = peak_alive(chain[a], &parent_sch, 1.0);
        let c = emitter_file(cx, chain, &child, sch, Role::Drawn { hosts });
        let mo = motion(cx, chain, p.generator, node.life.c().max(1.0));
        if direction(&mo.vel).1[1] > 1e-3 && c.rot.angle_between(Quat::IDENTITY) > 0.5 {
            cx.find(
                node,
                "a child of an instanced parent: its motion drawn up the world's y",
            );
        }
        let pe = emitter_file(
            cx,
            &chain[..=a],
            &parent_place,
            &parent_sch,
            Role::Parent {
                child: &c.id,
                leaf: &leaf(node, "parent.ts"),
            },
        );
        let life = pe.life + c.life;
        let (k, size, color) = c.onset;
        let pe = Emitted {
            onset: (k * hosts.min(64.0), size, color),
            ..pe
        };
        emitter_element(cx, &parent_place, &parent_sch, &pe, life);
        return;
    }
    if p.nested > 1.0 {
        nested_finding(cx, chain[me], p.nested);
    }
    let e = emitter_file(cx, chain, p, sch, Role::Drawn { hosts: 1.0 });
    emitter_element(cx, p, sch, &e, e.life);
}

pub(super) fn nested_finding(cx: &mut Ctx<'_>, node: &Node, n: f32) {
    cx.find(
        node,
        format!(
            "nested generation: {} instances above its generator folded into one emitter",
            q(n)
        ),
    );
}

/// How many of a generator's instances live at once at most, times `nested`.
fn peak_alive(node: &Node, sch: &Schedule, nested: f32) -> f32 {
    let lc = node.life.c().max(1.0);
    let alive = match sch.count {
        None => lc / sch.interval.max(0.1) + 1.0,
        Some(c) => (c as f32).min(lc / sch.interval.max(1e-3) + 1.0),
    };
    alive * nested
}

/// The emitter's element: its place, turned so the emitter's +y is the
/// motion; `life` frames its particles (and theirs) last at most.
fn emitter_element(cx: &mut Ctx<'_>, p: &Place, sch: &Schedule, e: &Emitted, life: f32) {
    if e.unlimited {
        cx.looping = true;
    }
    let mut place = Place {
        offset: p.offset + p.rot * (e.center * p.scale),
        rot: p.rot * e.rot,
        ..*p
    };
    let at = place.delay / FPS;
    let mut el = json!({"node": {"kind": "emitter", "asset": reference(&e.id)}});
    element_head(&mut el, at, &place);
    let span = match sch.count {
        Some(c) => c.saturating_sub(1) as f32 * sch.interval,
        None => place
            .deadline
            .map_or(cx.end_frame, |d| (d - place.delay).max(0.0)),
    };
    if let Some(d) = place.deadline.take()
        && sch.count.is_none()
    {
        el["until"] = json!(q((d / FPS).max(at)));
    }
    cx.elements.push(el);
    cx.end = cx.end.max(at + span / FPS + life / FPS);
    let (k, size, color) = e.onset;
    if k > 0.0 {
        cx.onsets
            .push(Onset::new(at, place.offset, size, k.min(256.0), color));
    }
}

fn emitter_file(
    cx: &mut Ctx<'_>,
    chain: &[&Node],
    p: &Place,
    sch: &Schedule,
    role: Role<'_>,
) -> Emitted {
    let node = chain[chain.len() - 1];
    let g = chain[p.generator];
    let life = node.life;
    let lc = life.c().max(1.0);
    // The spawn shape is in the generator's parent's space (`scale`); the
    // particles' size and motion are also in the generator's (`own`).
    let s = p.scale;
    let so = s * p.own;
    let drawn = matches!(role, Role::Drawn { .. });
    // How a drawn sprite faces: Effekseer's 1 stands on its y, 2 lies in
    // its own plane, 4 turns along its motion (0 and 3 face the camera).
    let billboard = match (drawn, &node.draw) {
        (true, Draw::Sprite { billboard }) => *billboard,
        _ => 0,
    };
    if billboard == 2
        && let Rotation::Euler(a) = &node.rotation
        && (a[0].start().h() > 5.0 || a[1].start().h() > 5.0)
    {
        cx.find(
            node,
            "a fixed sprite turned at random: its mean plane drawn",
        );
    }
    let mo = motion(cx, chain, p.generator, lc);
    let (dir, speed, mut spread) = direction(&mo.vel);
    let (mut peak, mut size_keys, square) = scale_keys(node, lc);
    // Unevenly scaled: its width and height each over its life.
    let mut height_keys = None;
    if drawn && !square {
        let (w, wk, hk) = width_height_keys(node, lc);
        (peak, size_keys, height_keys) = (w, wk, Some(hk));
    }
    // The start scale's random range on its mean, as magnitudes: a negative
    // scale mirrors the sprite and draws its magnitude (as `scale_keys`
    // reads it), so a range across zero draws sizes from 0 up.
    let start_scale = node.scale[0].start();
    let rel = if start_scale.c().abs() > 1e-4 {
        let (a, b) = (start_scale.min.abs(), start_scale.max.abs());
        let lo = if start_scale.min * start_scale.max <= 0.0 {
            0.0
        } else {
            a.min(b)
        };
        let c = start_scale.c().abs();
        Rng {
            min: lo / c,
            max: a.max(b) / c,
        }
    } else {
        Rng::fixed(1.0)
    };
    let mut e = json!({});
    // How many and when.
    let hosts = match role {
        Role::Drawn { hosts } => hosts,
        Role::Parent { .. } => 1.0,
    };
    let max = (peak_alive(node, sch, p.nested) * hosts * 1.25)
        .ceil()
        .clamp(4.0, 4096.0) as u32;
    e["maxParticles"] = json!(max);
    // Where: the generator's spawn shape, rotated so +y is the direction.
    let mut rot = Quat::from_rotation_arc(Vec3::Y, dir);
    let mut half = mo.start_half;
    let mut center = mo.start;
    let mut emitted_shape = matches!(g.spawn, Spawn::Sphere { .. } | Spawn::Circle { .. });
    match &g.spawn {
        Spawn::Point(pt) => {
            half += Vec3::new(pt[0].h(), pt[1].h(), pt[2].h()).abs();
        }
        Spawn::Sphere { radius, .. } => {
            if g.spawn_rotates {
                // Moving out from the centre: the sphere's own direction.
                rot = Quat::IDENTITY;
                spread = 0.0;
            }
            e["shape"] = json!({"kind": "sphere", "radius": q(radius.max * s)});
        }
        Spawn::Circle {
            radius,
            axis,
            start,
            end,
            ..
        } => {
            let r = radius.c() * s;
            let (a0, a1) = (start.c(), end.c());
            let closed = (a1 - a0).abs() >= 359.0;
            let denom = if closed { 8.0 } else { 7.0 };
            let pts: Vec<[f64; 3]> = (0..8)
                .map(|i| {
                    let a = (a0 + (a1 - a0) * i as f32 / denom).to_radians();
                    let (sn, cs) = og_core::math::sin_cos(a);
                    let v = match axis {
                        0 => Vec3::new(0.0, sn * r, cs * r),
                        1 => Vec3::new(cs * r, 0.0, -sn * r),
                        _ => Vec3::new(-sn * r, cs * r, 0.0),
                    };
                    // The spline is in the emitter's space, which `rot` turns.
                    let v = rot.inverse() * v;
                    qs(v.to_array())
                })
                .collect();
            e["shape"] = json!({"kind": "spline", "points": pts, "closed": closed});
            if g.spawn_rotates {
                cx.find(
                    node,
                    "motion out from a circle: approximated along one direction",
                );
            }
        }
        Spawn::Line { from, to } => {
            let a = Vec3::new(from[0].c(), from[1].c(), from[2].c());
            let b = Vec3::new(to[0].c(), to[1].c(), to[2].c());
            let line_safe = mo.start_half.length() <= 1e-4
                && (b - a).length() > 1e-4
                && (speed[1] * so < 1e-3
                    || spread >= 179.0
                    || g.spawn_rotates
                    || (b - a).normalize_or_zero().dot(dir).abs() > 0.95);
            if line_safe {
                let pa = rot.inverse() * (a * s);
                let pb = rot.inverse() * (b * s);
                e["shape"] =
                    json!({"kind": "spline", "points": [qs(pa.to_array()), qs(pb.to_array())]});
                emitted_shape = true;
            } else {
                center += (a + b) * 0.5;
                half += ((b - a) * 0.5).abs();
            }
        }
        Spawn::Model => {}
    }
    if !emitted_shape {
        if half.length() > 1e-4 {
            let h = (rot.inverse() * half).abs() * s;
            e["shape"] = json!({"kind": "box", "halfExtents": qs([h.x.max(1e-3), h.y.max(1e-3), h.z.max(1e-3)])});
        } else {
            e["shape"] = json!({"kind": "point"});
        }
    }
    e["spread"] = json!(q(spread));
    match sch.count {
        None => {
            e["rate"] = json!(q(FPS / sch.interval.max(0.1) * p.nested));
            e["duration"] = json!(1);
            e["looping"] = json!(true);
        }
        Some(c) => {
            let per = p.nested.round().max(1.0) as u32;
            let span = c.saturating_sub(1) as f32 * sch.interval;
            if span < 1.0 {
                // Within a frame: at once.
                e["rate"] = json!(0);
                e["bursts"] = json!([{"time": 0, "count": c * per}]);
                e["duration"] = json!(q(1.0 / FPS));
            } else if sch.interval < 1.0 {
                // Several a frame: a stream over the span.
                e["rate"] = json!(q(FPS / sch.interval * per as f32));
                e["duration"] = json!(q(c as f32 * sch.interval / FPS));
            } else {
                e["rate"] = json!(0);
                e["bursts"] = json!([{"time": 0, "count": per, "cycles": c, "interval": q(sch.interval / FPS)}]);
                e["duration"] = json!(q((span + 1.0) / FPS));
            }
            e["looping"] = json!(false);
        }
    }
    e["lifetime"] = json!(qs([life.min / FPS, life.max / FPS]));
    let speed = [speed[0] * so, speed[1] * so];
    e["speed"] = json!(qs(speed));
    if mo.speed_keys.len() > 1 && !curve::flat(&mo.speed_keys, 0.05) {
        e["speedOverLife"] = curve_value(&mo.speed_keys);
    }
    // What it draws in its first tenth of a second (the impact).
    let mut onset = (0.0, 0.0, [0.0; 4]);
    if let Role::Parent { child, .. } = role {
        // Its particles draw nothing; each runs the child's emission.
        e["size"] = json!([0, 0]);
        e["subEmitters"] = json!([{"trigger": "life", "emitter": reference(child)}]);
    } else {
        let (roll, spin) = spin_z(&node.rotation, lc);
        let size = peak * so;
        e["size"] = json!(qs([size * rel.min, size * rel.max]));
        if !curve::flat(&size_keys, 1e-3) {
            e["sizeOverLife"] = curve_value(&size_keys);
        }
        if let Some(h) = &height_keys {
            e["heightOverLife"] = curve_value(h);
        }
        // Its own axes, in the emitter's space (turned by `rot`).
        let own = |v: Vec3| rot.inverse() * (start_rotation(&node.rotation) * v);
        match billboard {
            1 => {
                e["align"] = json!({"kind": "upright", "axis": qs(own(Vec3::Y).to_array())});
            }
            2 => {
                e["align"] = json!({"kind": "facing", "normal": qs(own(Vec3::Z).to_array())});
            }
            4 => e["align"] = json!({"kind": "velocity", "stretch": 0}),
            _ => {}
        }
        // A random colour: each particle between its least and its most.
        let random = node.color.random_spread() > 0.1;
        let lines = if random {
            vec![
                ("colorOverLife", Some(0.0)),
                ("randomColorOverLife", Some(1.0)),
            ]
        } else {
            vec![("colorOverLife", None)]
        };
        for (key, share) in lines {
            e[key] = json!(
                color_keys(node, lc, share)
                    .iter()
                    .map(|(t, c)| (q(*t), qs(*c)))
                    .collect::<Vec<_>>()
            );
        }
        let brightest = color_keys(node, lc, None)
            .into_iter()
            .fold([0.0f32; 4], |m, k| if k.1[3] > m[3] { k.1 } else { m });
        let tenth = 0.1 * FPS;
        let first = match sch.count {
            None => tenth / sch.interval.max(0.1) * p.nested,
            Some(c) => {
                let per = p.nested.round().max(1.0);
                per * (c as f32).min((tenth / sch.interval.max(1e-3)).floor() + 1.0)
            }
        };
        onset = (first, size * rel.max, brightest);
        if roll.max.abs() > 1e-3 || roll.min.abs() > 1e-3 {
            e["rotation"] = json!(qs([roll.min, roll.max]));
        }
        if spin.max.abs() > 1e-3 || spin.min.abs() > 1e-3 {
            e["angularVelocity"] = json!(qs([spin.min, spin.max]));
        }
    }
    let gravity = mo.accel * (FPS * FPS * so);
    if gravity.length() > 1e-3 {
        // In the simulation's (world) space: turned as the node's parents are.
        let gl = p.rot * gravity;
        e["gravity"] = json!(qs(gl.to_array()));
    } else {
        e["gravity"] = json!([0, 0, 0]);
    }
    let mut drag_sum = 0.0f32;
    let mut curl_emitted = false;
    let mut attractors = 0usize;
    for m in &chain[p.generator..] {
        for f in &m.forces {
            match f {
                LocalForce::Drag(d) => drag_sum += *d,
                LocalForce::Turbulence { power, scale } => {
                    if !curl_emitted && power.abs() > 1e-4 {
                        e["field"] = json!({"kind": "curl", "strength": q(*power * FPS * so),
                            "frequency": q(1.0 / scale.max(0.1)), "scroll": 0.2});
                        curl_emitted = true;
                    }
                }
                LocalForce::Attractor { pos, power, radius } => {
                    if attractors < og_render_data::MAX_ATTRACTORS && power.abs() > 1e-4 {
                        let ap = rot.inverse() * ((*pos - center) * s);
                        let strength = *power * FPS * FPS * so;
                        let rad = *radius * s;
                        if e.get("attractors").is_none() {
                            e["attractors"] = json!([]);
                        }
                        e["attractors"]
                            .as_array_mut()
                            .expect("attractor array")
                            .push(json!({
                                "position": qs(ap.to_array()), "strength": q(strength),
                                "radius": if rad > 1e-3 { q(rad) } else { 0.0 }
                            }));
                        attractors += 1;
                    }
                }
            }
        }
    }
    if drag_sum > 1e-4 {
        e["drag"] = json!(q(drag_sum * FPS));
    }
    if drawn {
        let blend = blend(cx, node, false);
        let texture = cx.texture(node);
        if let Some((id, size)) = &texture {
            e["texture"] = reference(id);
            if let Some(sheet) = sheet_line(cx, node, *size, lc) {
                e["sheet"] = sheet;
            }
        }
        e["look"] = match node.render.distortion {
            Some(d) => json!({"kind": "distortion", "strength": q((d * 0.02).clamp(0.002, 0.1))}),
            None => look_of(blend),
        };
        if let Some(d) = node.render.soft_distance {
            e["softDistance"] = json!(q(d.max(0.0)));
        }
        if let Some(fx) = effect_file(
            cx,
            node,
            &leaf(node, "effect.ts"),
            texture.as_ref(),
            false,
            None,
            blend,
            false,
            lc,
        ) {
            e["effect"] = reference(&fx);
        }
    }
    let name = match role {
        Role::Drawn { .. } => leaf(node, "emitter.ts"),
        Role::Parent { leaf, .. } => leaf.to_string(),
    };
    let id = cx.declare(&name, OutKind::Emitter, e);
    Emitted {
        id,
        rot,
        center,
        unlimited: sch.count.is_none(),
        life: life.max,
        onset,
    }
}
