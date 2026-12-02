use super::*;

pub(super) fn mesh(cx: &mut Ctx<'_>, chain: &[&Node], p: &Place, sch: &Schedule, copies: u32) {
    let node = chain[chain.len() - 1];
    let life = node.life.c().max(1.0);
    let (peak, mut scale, square) = scale_keys(node, life);
    let mut colors = color_keys(node, life, None);
    let blend = blend(cx, node, false);
    let texture = cx.texture(node);
    let mut base = peak * p.scale * p.own;
    // A ring's own shape in the element.
    let shape = match &node.draw {
        Draw::Ring(r) => {
            if r.billboard == 1 {
                cx.find(node, "a y-axis ring: drawn in its own plane");
            }
            let outer = |t: f32| r.outer.at(t * life, life).abs();
            let o_peak = (0..=16)
                .map(|i| outer(i as f32 / 16.0))
                .fold(0.0, f32::max)
                .max(1e-4);
            let mid = 0.5;
            let inner = (r.inner.at(mid * life, life) / outer(mid).max(1e-4)).clamp(0.0, 16.0);
            // Its edges' heights along its axis, in its outer radius.
            let height = |t: f32| {
                let o = outer(t).max(1e-4);
                [
                    r.outer_height.at(t * life, life) / o,
                    r.inner_height.at(t * life, life) / o,
                ]
            };
            let h = height(mid);
            let inner_moves = (0..=8).any(|i| {
                let t = i as f32 / 8.0;
                ((r.inner.at(t * life, life) / outer(t).max(1e-4)) - inner).abs() > 0.15
            });
            let height_moves = (0..=8).any(|i| {
                let hh = height(i as f32 / 8.0);
                (hh[0] - h[0]).abs() > 0.15 || (hh[1] - h[1]).abs() > 0.15
            });
            if height_moves {
                cx.find(
                    node,
                    "a ring whose height changes over its life: its middle height kept",
                );
            }
            if inner_moves {
                cx.find(
                    node,
                    "a ring whose thickness changes over its life: its middle thickness kept",
                );
            }
            let at = mid * life;
            let lin = |c: &Color| {
                let c = c.at(at, life);
                [linear(c[0]), linear(c[1]), linear(c[2]), c[3]]
            };
            // Effekseer's arc is centred on +y.
            let start = (360.0 - r.viewing_angle) * 0.5 + 90.0;
            let cs = [
                lin(&r.outer_color),
                lin(&r.center_color),
                lin(&r.inner_color),
            ];
            let mut ring =
                json!({"inner": q(inner), "band": q(r.center_ratio), "colors": cs.map(qs)});
            if h[0].abs() > 1e-4 || h[1].abs() > 1e-4 {
                ring["height"] = json!(qs(h));
            }
            if r.viewing_angle < 360.0 {
                ring["start"] = json!(q(start));
                ring["length"] = json!(q(r.viewing_angle));
            }
            // The ring's radius over life times the node's scale.
            let keys = curve::keys(
                |t| {
                    let s = at3(&node.scale, t * life, life);
                    [outer(t) * (s.x.abs() * s.y.abs()).sqrt()]
                },
                &[],
                og_render_data::MAX_CURVE_KEYS,
                0.01 * o_peak,
            );
            let pk = keys.iter().map(|k| k.1[0]).fold(0.0, f32::max).max(1e-4);
            scale = keys.iter().map(|(t, v)| (*t, [v[0] / pk])).collect();
            base = pk * p.scale * p.own;
            json!({"kind": "ring", "ring": ring})
        }
        Draw::Model { model: Some(m), .. } => {
            if !square {
                cx.find(node, "a model scaled unevenly: drawn at its mean scale");
            }
            match model_id(cx, node, m) {
                Some(id) => json!({"kind": "model", "asset": reference(&id)}),
                None => json!({"kind": "sphere"}),
            }
        }
        _ => {
            if !square {
                cx.find(node, "a sprite scaled unevenly: drawn square at its mean");
            }
            json!({"kind": "quad"})
        }
    };
    // A node not removed at the end of its life stays, as its life left
    // it, until the effect ends: its curves end at its life's share.
    let shown = if node.remove_when_life_ends {
        life
    } else {
        life.max(cx.end_frame - p.delay)
    };
    let share = life / shown;
    for k in &mut colors {
        k.0 *= share;
    }
    for k in &mut scale {
        k.0 *= share;
    }
    let life = shown;
    let effect = effect_file(
        cx,
        node,
        &leaf(node, "effect.ts"),
        texture.as_ref(),
        true,
        Some(&colors),
        blend,
        false,
        life * share,
    )
    .expect("a mesh's effect");
    let spin = spin_xyz(&node.rotation, life * share);
    let c0 = colors.iter().fold([0.0f32; 4], |m, k| {
        // The brightest key: the colour the alpha curve scales.
        if k.1[3] > m[3] { k.1 } else { m }
    });
    let rgb_moves = colors
        .iter()
        .any(|k| (0..3).any(|i| (k.1[i] - c0[i]).abs() > 0.15));
    if rgb_moves {
        cx.find(
            node,
            "a mesh's colour over its life: its brightest kept, alpha over life kept",
        );
    }
    let mut col = [c0[0], c0[1], c0[2], c0[3].clamp(1e-3, 1.0)];
    // Copies spawned within a frame of each other differ only by their
    // random start: one each of its rotation's range, else one.
    let rot_range = match &node.rotation {
        Rotation::Euler(a) => Some([a[0].start(), a[1].start(), a[2].start()]),
        _ => None,
    };
    let varied = rot_range.is_some_and(|r| r.iter().any(|r| r.h() > 1.0));
    let together = sch.interval * (copies.saturating_sub(1) as f32) < 1.0;
    let copies = if !together || varied { copies } else { 1 };
    // Instances drawn together over one another: the copies drawn carry
    // the light of those left out (Effekseer stacks faint rings by the
    // hundred).
    let stacked = sch.count.unwrap_or(copies) as f32 / copies as f32;
    if together && stacked > 1.0 {
        if blend == "additive" || blend == "subtractive" {
            for c in &mut col[..3] {
                *c *= stacked;
            }
        } else {
            col[3] = 1.0 - og_core::math::pow(1.0 - col[3].min(0.999), stacked);
        }
    }
    let own_life = life * share;
    // Its own motion: it moves as its location does.
    let (own_v, own_a) = translation(node);
    let (own_v, own_a) = (p.rot * (own_v * p.scale), p.rot * (own_a * p.scale));
    let start = at3(&node.location, 0.0, own_life) + spawn_offset(&node.spawn);
    for k in 0..copies {
        let at = (p.delay + k as f32 * sch.interval) / FPS;
        // Its own start: where it is and how it is turned, in its parents' place.
        let u = (k as f32 + 0.5) / copies as f32;
        let own = match (&node.rotation, rot_range) {
            (Rotation::Euler(_), Some(r)) => efk_quat(Vec3::new(
                r[0].min + (r[0].max - r[0].min) * u,
                r[1].min + (r[1].max - r[1].min) * u,
                r[2].min + (r[2].max - r[2].min) * u,
            )),
            (r, _) => start_rotation(r),
        };
        let me = Place {
            offset: p.offset + p.rot * (start * p.scale),
            rot: p.rot * own,
            vel: p.vel + own_v,
            acc: p.acc + own_a,
            ..*p
        };
        let mut s = json!({"life": q(life / FPS), "node": {
            "kind": "mesh", "shape": shape, "effect": reference(&effect),
            "color": qs(col), "look": look_of(blend)
        }});
        element_head(&mut s, at, &me);
        // Effekseer's billboard (0) and rotated billboard (3) rings face
        // the camera.
        if matches!(&node.draw, Draw::Ring(r) if r.billboard == 0 || r.billboard == 3) {
            s["node"]["faceCamera"] = json!(true);
        }
        if scale.len() > 1 && !curve::flat(&scale, 1e-3) {
            s["node"]["scale"] = json!({"kind": "curve", "keys": scale.iter()
                .map(|(t, v)| qs([*t, v[0] * base])).collect::<Vec<_>>()});
        } else {
            s["node"]["scale"] = json!(q(base * scale[0].1[0]));
        }
        if spin.length() > 1e-3 {
            s["node"]["spin"] = json!(qs(spin.to_array()));
        }
        cx.elements.push(s);
        cx.end = cx.end.max(at + life / FPS);
        let widest = scale.iter().map(|k| k.1[0]).fold(0.0, f32::max);
        cx.onsets
            .push(Onset::new(at, me.offset, base * widest * 2.0, 1.0, col));
    }
}

/// A model the project names, converted once (an `.efkmodel`), or a finding.
fn model_id(cx: &mut Ctx<'_>, node: &Node, path: &str) -> Option<String> {
    if let Some((_, id)) = cx.models.iter().find(|m| m.0 == path) {
        return Some(id.clone());
    }
    if !path.to_ascii_lowercase().ends_with(".efkmodel") {
        cx.find(
            node,
            format!("a model that is not an .efkmodel ({path}): drawn as a sphere"),
        );
        return None;
    }
    let Some(bytes) = (cx.links.read)(path) else {
        cx.find(node, format!("model not found: {path} (drawn as a sphere)"));
        return None;
    };
    match glb::efkmodel(&bytes) {
        Ok(g) => {
            let stem = path.rsplit('/').next().unwrap_or(path);
            let stem = stem.rsplit_once('.').map_or(stem, |s| s.0);
            let id = cx.write(&format!("model-{stem}.glb"), OutKind::Model, g);
            cx.models.push((path.to_string(), id.clone()));
            Some(id)
        }
        Err(e) => {
            cx.find(
                node,
                format!("a model that does not read ({e}): drawn as a sphere"),
            );
            None
        }
    }
}
