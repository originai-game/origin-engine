use super::*;

/// A ribbon or track: a trail where its node's instances go.
pub(super) fn trail(cx: &mut Ctx<'_>, chain: &[&Node]) {
    let node = chain[chain.len() - 1];
    let p = place(cx, chain);
    // A track's instances are the points of its one path, laid where its
    // generator goes; one whose points then move on their own bends it.
    if matches!(node.draw, Draw::Track { .. }) && !single(node) {
        let life = node.life.c().max(1.0);
        if node
            .location
            .iter()
            .any(|l| !l.is_fixed() && l.rate(life).c().abs() > 1e-4)
        {
            cx.find(
                node,
                "a track whose points move on their own: drawn along its generator's path",
            );
        }
    }
    if p.nested > 1.0 {
        nested_finding(cx, node, p.nested);
    }
    let g = chain[p.generator];
    let sch = schedule(g);
    let life = node.life.c().max(1.0);
    let colors = color_keys(node, life, None);
    let blend = blend(cx, node, true);
    let texture = cx.texture(node);
    let (peak, _, _) = scale_keys(node, life);
    let width = match &node.draw {
        Draw::Ribbon { width } => [width * peak, width * peak * 0.25],
        Draw::Track { width } => [width[0] * peak, width[2] * peak],
        _ => [peak, 0.0],
    };
    let effect = effect_file(
        cx,
        node,
        &leaf(node, "effect.ts"),
        texture.as_ref(),
        true,
        None,
        blend,
        false,
        life,
    );
    // How long it lays points: its generator's span, else its life.
    let span = match sch.count {
        Some(c) if c > 1 && !single(node) => c.saturating_sub(1) as f32 * sch.interval,
        _ => g.life.c(),
    }
    .max(1.0);
    // Its motion: the fastest turn of an ancestor (or its own) at the
    // radius its place puts it, and its rise up that turn's axis (a
    // sword's swing turns about z).
    let mut orbit = [0.0f32, 0.0];
    let mut axis = 1;
    let mut arm = Vec3::ZERO;
    for (i, a) in chain.iter().enumerate() {
        let al = a.life.c().max(1.0);
        if let Rotation::Euler(r) = &a.rotation {
            for (j, r) in r.iter().enumerate() {
                let w = r.rate(al).c() * FPS / 360.0;
                if w.abs() > orbit[1].abs().max(1e-3) {
                    let loc: Vec3 = chain[i..]
                        .iter()
                        .skip(1)
                        .map(|c| at3(&c.location, 0.0, c.life.c().max(1.0)))
                        .sum();
                    let mut flat = loc;
                    flat[j] = 0.0;
                    orbit = [flat.length() * p.scale, w];
                    axis = j;
                    arm = flat;
                }
            }
        }
    }
    let rise: f32 = chain[p.generator.min(chain.len() - 1)..]
        .iter()
        .map(|a| a.location[axis].rate(a.life.c().max(1.0)).c() * FPS * p.scale)
        .sum();
    // Centred on the turn, its y turned onto the turn's axis: y onto x (a
    // turn of -90° about z) or onto z (90° about x).
    // (Its place leaves out its own location, which the arm counts.)
    let own = at3(&node.location, 0.0, life);
    let p = Place {
        offset: p.offset + p.rot * ((own - arm) * p.scale),
        rot: match axis {
            0 => p.rot * quat_axis(Vec3::Z, -90.0),
            2 => p.rot * quat_axis(Vec3::X, 90.0),
            _ => p.rot,
        },
        ..p
    };
    if orbit[1] == 0.0
        && chain[p.generator..].iter().any(|a| {
            a.location[0].rate(a.life.c()).c().abs() + a.location[2].rate(a.life.c()).c().abs()
                > 1e-3
        })
    {
        cx.find(
            node,
            "a ribbon or track's sideways motion: only its rise and turn are kept",
        );
    }
    let alpha = colors.iter().map(|k| k.1[3]).fold(0.0, f32::max);
    let c = colors
        .iter()
        .find(|k| k.1[3] >= alpha - 1e-4)
        .map_or([1.0; 4], |k| k.1);
    let at = p.delay / FPS;
    let mut s = json!({"life": q(span / FPS), "node": {
        "kind": "trail", "width": qs([width[0] * p.scale * p.own, width[1] * p.scale * p.own]),
        "lifetime": q(life / FPS), "color": qs([c[0], c[1], c[2], alpha])
    }});
    element_head(&mut s, at, &p);
    if let Some(fx) = effect {
        s["node"]["effect"] = reference(&fx);
    }
    if orbit[1] != 0.0 {
        s["node"]["orbit"] = json!(qs(orbit));
    }
    if rise.abs() > 1e-3 {
        s["node"]["rise"] = json!(q(rise));
    }
    cx.elements.push(s);
    cx.end = cx.end.max(at + (span + life) / FPS);
}
