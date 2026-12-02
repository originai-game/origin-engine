use super::*;

/// The node's colour over its life (linear rgb, alpha with its fades), as keys.
/// Its colour over its life: its centre, or with `share` each random
/// channel that share of the way from its least to its most.
pub(super) fn color_keys(node: &Node, life: f32, share: Option<f32>) -> Vec<(f32, [f32; 4])> {
    let l = life.max(1.0);
    let fin = node.render.fade_in;
    let fout = node.render.fade_out.filter(|_| !node.render.fade_out_after);
    let f = |t: f32| {
        let fr = t * l;
        let c = share.map_or_else(|| node.color.at(fr, l), |u| node.color.at_share(fr, l, u));
        let mut a = c[3];
        if let Some((frames, ease)) = fin
            && frames > 0.0
            && fr < frames
        {
            a *= ease.eval(fr / frames).clamp(0.0, 1.0);
        }
        if let Some((frames, ease)) = fout
            && frames > 0.0
            && fr > l - frames
        {
            a *= (1.0 - ease.eval((fr - (l - frames)) / frames)).clamp(0.0, 1.0);
        }
        [linear(c[0]), linear(c[1]), linear(c[2]), a.clamp(0.0, 1.0)]
    };
    let mut keep = Vec::new();
    if let Some((fr, _)) = fin {
        keep.push(fr / l);
    }
    if let Some((fr, _)) = fout {
        keep.push(1.0 - fr / l);
    }
    curve::keys(f, &keep, og_render_data::MAX_CURVE_KEYS, 0.01)
}

/// A uniform scale over the node's life: (its largest value, keys of it over that).
pub(super) fn scale_keys(node: &Node, life: f32) -> (f32, Vec<(f32, [f32; 1])>, bool) {
    let l = life.max(1.0);
    let s = |t: f32| {
        let v = at3(&node.scale, t * l, l);
        [v.x.abs(), v.y.abs(), v.z.abs()]
    };
    // The peak of the size drawn (the axes' mean), so a flat curve is the
    // size itself and not its longest axis.
    let mut peak: f32 = 0.0;
    let mut square = true;
    for i in 0..=16 {
        let v = s(i as f32 / 16.0);
        peak = peak.max((v[0] * v[1]).sqrt());
        if (v[0] - v[1]).abs() > 0.25 * v[0].max(v[1]).max(1e-4) {
            square = false;
        }
    }
    let peak = peak.max(1e-4);
    let keys = curve::keys(
        |t| {
            let v = s(t);
            [((v[0] * v[1]).sqrt() / peak).max(0.0)]
        },
        &[],
        og_render_data::MAX_CURVE_KEYS,
        0.01,
    );
    (peak, keys, square)
}

/// One channel's keys over the life ([`curve::keys`]).
type Keys = Vec<(f32, [f32; 1])>;

/// An unevenly scaled sprite's width and height over its life, each on
/// the peak width (its `size`): (peak width, width keys, height keys) at
/// shared times.
pub(super) fn width_height_keys(node: &Node, life: f32) -> (f32, Keys, Keys) {
    let l = life.max(1.0);
    let s = |t: f32| {
        let v = at3(&node.scale, t * l, l);
        [v.x.abs(), v.y.abs()]
    };
    let peak = (0..=16)
        .map(|i| s(i as f32 / 16.0)[0])
        .fold(0.0, f32::max)
        .max(1e-4);
    let keys = curve::keys(
        |t| {
            let v = s(t);
            [v[0] / peak, v[1] / peak]
        },
        &[],
        og_render_data::MAX_CURVE_KEYS,
        0.01,
    );
    let one = |c: usize| keys.iter().map(|(t, v)| (*t, [v[c]])).collect();
    (peak, one(0), one(1))
}

/// The node's blend; a strip's (a trail's) is additive or alpha.
pub(super) fn blend(cx: &mut Ctx<'_>, node: &Node, strip: bool) -> &'static str {
    match node.render.blend {
        2 => "additive",
        0 | 1 => "alpha",
        3 if !strip => "subtractive",
        4 if !strip => "multiply",
        3 => {
            cx.find(node, "a subtractive trail: drawn alpha blended");
            "alpha"
        }
        4 => {
            cx.find(node, "a multiplicative trail: drawn alpha blended");
            "alpha"
        }
        b => {
            cx.find(node, format!("blend {b}: drawn alpha blended"));
            "alpha"
        }
    }
}

/// The `look` line of a node drawn with Effekseer's `blend` (`blend`'s
/// word): Effekseer draws unlit, so its alpha blend is an emissive look
/// that hides what lies behind (opacity 1) and its additive one a glow.
pub(super) fn look_of(blend: &str) -> Value {
    match blend {
        "additive" => json!({"kind": "emissive"}),
        "subtractive" => json!({"kind": "subtract"}),
        "multiply" => json!({"kind": "multiply"}),
        _ => json!({"kind": "emissive", "opacity": 1}),
    }
}

/// The main-texture UV lines of an effect material for the node's UV
/// (a region, a scroll), and whether a flipbook took it instead.
fn uv_block(cx: &mut Ctx<'_>, node: &Node, size: Option<[f32; 2]>) -> Option<Value> {
    let region = |start: [f32; 2], sz: [f32; 2], scroll: [f32; 2]| -> Option<Value> {
        let [w, h] = size?;
        let tile = [sz[0] / w, sz[1] / h];
        let off = [start[0] / w, start[1] / h];
        let scroll = [scroll[0] * FPS / w, scroll[1] * FPS / h];
        let mut s = json!({});
        if (tile[0] - 1.0).abs() > 1e-3 || (tile[1] - 1.0).abs() > 1e-3 {
            s["tile"] = json!(qs(tile));
        }
        if off[0].abs() > 1e-4 || off[1].abs() > 1e-4 {
            s["offset"] = json!(qs(off));
        }
        if scroll[0].abs() > 1e-5 || scroll[1].abs() > 1e-5 {
            s["scroll"] = json!(qs(scroll));
        }
        Some(s)
    };
    match &node.render.uv {
        Uv::Default | Uv::Animation { .. } => None,
        Uv::Fixed { start, size: sz } => {
            let s = region(*start, *sz, [0.0; 2]);
            if s.is_none() {
                cx.find(
                    node,
                    "a UV region of a texture whose size is not known (not a PNG)",
                );
            }
            s.filter(|s| !s.as_object().expect("UV object").is_empty())
        }
        Uv::Scroll {
            start,
            size: sz,
            speed,
        } => {
            if speed.iter().any(|r| r.h().abs() > 1e-4) {
                cx.find(node, "random UV scroll speed: its mean used");
            }
            let s = region(
                [start[0].c(), start[1].c()],
                [sz[0].c(), sz[1].c()],
                [speed[0].c(), speed[1].c()],
            );
            if s.is_none() {
                cx.find(
                    node,
                    "a UV region of a texture whose size is not known (not a PNG)",
                );
            }
            s.filter(|s| !s.as_object().expect("UV object").is_empty())
        }
        Uv::Curve => None,
    }
}

/// A flipbook `sheet` line for an animated UV that covers the texture's grid.
pub(super) fn sheet_line(
    cx: &mut Ctx<'_>,
    node: &Node,
    size: Option<[f32; 2]>,
    life: f32,
) -> Option<Value> {
    let Uv::Animation {
        start,
        size: cell,
        frame_length,
        count,
        loop_type,
    } = &node.render.uv
    else {
        return None;
    };
    let frames = count[0] * count[1];
    let Some([w, h]) = size else {
        cx.find(
            node,
            "UV animation of a texture whose size is not known (not a PNG)",
        );
        return None;
    };
    let cols = (w / cell[0].max(1.0)).round().max(1.0) as i32;
    let rows = (h / cell[1].max(1.0)).round().max(1.0) as i32;
    if start[0] > 0.5 || start[1] > 0.5 || cols < count[0] {
        cx.find(node, "UV animation over a part of its texture: drawn whole");
        return None;
    }
    let mode = match (frame_length, loop_type) {
        (None, _) => json!({"kind": "off"}),
        (Some(len), 0) => {
            json!({"kind": "life", "cycles": q((life / (len * frames as f32)).min(1.0))})
        }
        (Some(len), lt) => {
            if *lt == 2 {
                cx.find(node, "ping-pong UV animation: looped");
            }
            json!({"kind": "fps", "fps": q(FPS / len)})
        }
    };
    Some(json!({"columns": cols, "rows": rows, "frames": frames, "mode": mode}))
}

/// An effect material file for a mesh or an emitter, or `None` when the
/// emitter needs none.
#[allow(clippy::too_many_arguments)]
pub(super) fn effect_file(
    cx: &mut Ctx<'_>,
    node: &Node,
    leaf: &str,
    texture: Option<&(String, Option<[f32; 2]>)>,
    mesh: bool,
    alpha: Option<&[(f32, [f32; 4])]>,
    blend: &str,
    polar: bool,
    life: f32,
) -> Option<String> {
    let uv = uv_block(cx, node, texture.and_then(|t| t.1));
    let alpha_tex = node
        .render
        .alpha_texture
        .as_deref()
        .and_then(|p| cx.texture_path(node, p))
        .map(|(id, _)| id);
    let flow_tex = node
        .render
        .uv_distortion
        .as_ref()
        .and_then(|(p, intensity)| {
            cx.texture_path(node, p)
                .map(|(id, _)| (id, (*intensity * 0.05).clamp(0.005, 0.25)))
        });
    let has_advanced = alpha_tex.is_some()
        || flow_tex.is_some()
        || node.render.falloff.is_some()
        || node.render.alpha_cutoff.is_some()
        || (mesh && node.render.soft_distance.is_some());
    if !mesh && uv.is_none() && !has_advanced {
        return None;
    }
    let mut s = json!({});
    if texture.is_some() || uv.is_some() || polar {
        let mut main = json!({"channel": "rgba"});
        if let Some((id, _)) = texture {
            main["texture"] = reference(id);
        }
        let mut uv = uv.unwrap_or_else(|| json!({}));
        if polar {
            uv["polar"] = json!(true);
        }
        main["uv"] = uv;
        s["main"] = main;
    }
    if let Some(id) = alpha_tex {
        s["mask"] = json!({"texture": reference(&id), "channel": "alpha"});
    }
    if let Some((id, strength)) = flow_tex {
        s["flowMap"] = json!({"texture": reference(&id)});
        s["flow"] = json!({"strength": q(strength), "frequency": 0.5});
    }
    if let Some((pow, invert)) = node.render.falloff {
        s["fresnel"] = json!({"power": q(pow), "strength": 1, "invert": invert});
    }
    if mesh && let Some(d) = node.render.soft_distance {
        s["softDepth"] = json!(q(d.max(0.0)));
    }
    if let Some(AlphaCutoff {
        threshold,
        edge_threshold,
        edge_color,
        edge_scaling,
    }) = &node.render.alpha_cutoff
    {
        let l = life.max(1.0);
        if threshold.is_fixed() {
            s["erosion"] = json!(q(threshold.at(0.0, l).clamp(0.0, 1.0)));
        } else {
            let keys = curve::keys(
                |t| [threshold.at(t * l, l).clamp(0.0, 1.0)],
                &[],
                og_render_data::MAX_CURVE_KEYS,
                0.01,
            );
            if keys.len() > 1 && !curve::flat(&keys, 1e-3) {
                s["erosion"] = json!({"kind": "curve", "keys": curve_value(&keys)});
            } else {
                s["erosion"] = json!(q(keys[0].1[0]));
            }
        }
        s["erosionSoftness"] = json!(0.05);
        if *edge_threshold > 0.0 {
            let r = linear(edge_color[0]) * edge_scaling;
            let g = linear(edge_color[1]) * edge_scaling;
            let b = linear(edge_color[2]) * edge_scaling;
            s["erosionEdge"] =
                json!({"width": q(*edge_threshold), "color": qs([r, g, b, edge_color[3]])});
        }
    }
    if let Some(keys) = alpha {
        let a = keys.iter().map(|k| k.1[3]).fold(0.0, f32::max).max(1e-4);
        let line: Vec<[f64; 2]> = keys
            .iter()
            .map(|(t, c)| qs([*t, (c[3] / a).clamp(0.0, 1.0)]))
            .collect();
        if keys.iter().any(|k| (k.1[3] - keys[0].1[3]).abs() > 1e-3) {
            s["alpha"] = json!({"kind": "curve", "keys": line});
        }
    }
    s["look"] = look_of(blend);
    if mesh {
        s["doubleSided"] = json!(true);
    }
    Some(cx.declare(leaf, OutKind::Effect, s))
}
