//! Probe inspection (`dump_ui`, op boxes), accessibility updates, and
//! host text-input target queries.

use super::*;

/// The roles a player operates: what the model may press or move.
const CONTROLS: &[&str] = &[
    "button",
    "link",
    "checkbox",
    "radio",
    "switch",
    "slider",
    "scrollbar",
    "textbox",
    "combobox",
    "option",
    "tab",
    "spinbutton",
    "menuitem",
    "listbox",
    "grid",
    "tree",
    "radiogroup",
];

/// Paint observations read off the latest laid-out UI frame for `og ui check`.
#[derive(Clone, Debug, Default)]
pub struct CheckPaint {
    pub overlaps: Vec<og_api::wire::NativeUiOverlap>,
    pub texts: Vec<og_api::wire::NativeUiText>,
    pub fills: Vec<og_api::wire::NativeUiFill>,
    pub draws: u32,
}

/// What two boxes are compared by for an overlap ([`meet`]), in CSS px.
struct Outline {
    /// The box, x0, y0, x1, y1, and its corner radii from the top left on.
    rect: [f32; 4],
    radius: [f32; 4],
    /// What of it shows.
    visible: [f32; 4],
}

impl Outline {
    /// Where it lies at the height `y`: what of its corners is cut there is not it.
    fn across(&self, y: f32) -> [f32; 2] {
        let ([x0, y0, x1, y1], [tl, tr, br, bl]) = (self.rect, self.radius);
        let cut = |r: f32, from: f32| {
            let up = (r - from).clamp(0.0, r);
            r - (r * r - up * up).sqrt()
        };
        [
            (x0 + cut(tl, y - y0).max(cut(bl, y1 - y))).max(self.visible[0]),
            (x1 - cut(tr, y - y0).max(cut(br, y1 - y))).min(self.visible[2]),
        ]
    }
}

/// The box (x, y, width, height) about where two outlines lie over each other,
/// read a CSS px of height at a time; `None` where that is a pixel's touch.
fn meet(a: &Outline, b: &Outline) -> Option<[f32; 4]> {
    let top = a.visible[1].max(b.visible[1]);
    let high = a.visible[3].min(b.visible[3]) - top;
    if high <= 1.0 {
        return None;
    }
    let rows = high.ceil();
    let row = high / rows;
    let mut o = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for i in 0..rows as u32 {
        let y = top + i as f32 * row;
        let ([a0, a1], [b0, b1]) = (a.across(y + 0.5 * row), b.across(y + 0.5 * row));
        let (x0, x1) = (a0.max(b0), a1.min(b1));
        if x1 > x0 {
            o = [o[0].min(x0), o[1].min(y), o[2].max(x1), o[3].max(y + row)];
        }
    }
    let (w, h) = (o[2] - o[0], o[3] - o[1]);
    (w > 1.0 && h > 1.0 && w * h > 2.0).then_some([o[0], o[1], w, h])
}

/// Of op nodes, each its id, its parent's and whether it draws on screen: those that
/// do, or that something in them does. A zone that only takes touches is not one.
fn drawing(ops: impl Iterator<Item = (u32, u32, bool)> + Clone) -> std::collections::HashSet<u32> {
    let parents: std::collections::HashMap<_, _> = ops.clone().map(|n| (n.0, n.1)).collect();
    let mut found = std::collections::HashSet::new();
    for (id, _, _) in ops.filter(|n| n.2) {
        let mut at = Some(id);
        while let Some(id) = at.filter(|&id| id != 0 && found.insert(id)) {
            at = parents.get(&id).copied();
        }
    }
    found
}

impl Ui {
    /// The focused `Input` for the host shell's text-entry overlay
    /// (`packages/engine/src/web/text-input.ts`), in CSS px, or `Value::Null`.
    pub(crate) fn text_target(&self) -> Value {
        let Some(mut target) = self.tree.as_ref().and_then(|t| t.text_target()) else {
            return Value::Null;
        };
        let u = self.unit;
        if u != 1.0 {
            for v in target.rect.iter_mut().chain(&mut target.caret) {
                *v *= u;
            }
        }
        target.to_json()
    }

    /// Text copied or cut from a focused `Input` since the last frame.
    pub(crate) fn take_copy(&mut self) -> Option<String> {
        self.tree.as_mut().and_then(|t| t.take_copy())
    }

    /// The accessibility tree's update for the web shell's mirror
    /// ([`og_ui::a11y::web`]), when what it shows changed since the
    /// last one; in CSS px, as the tree lays out.
    pub(crate) fn a11y(&mut self) -> Option<Value> {
        let tree = self.tree.as_ref()?;
        let update = tree.a11y(&mut self.a11y, tree.focused(), self.unit)?;
        Some(og_ui::a11y::web(&update))
    }

    /// The accessibility update for a native window's AccessKit adapter
    /// (`client`: what that session was sent), at `width` physical pixels
    /// across: the tree's CSS px scaled to them by its root.
    pub(crate) fn a11y_native(
        &self,
        client: &mut og_ui::a11y::Tree,
        width: u32,
    ) -> Option<og_ui::a11y::accesskit::TreeUpdate> {
        let tree = self.tree.as_ref()?;
        let css = tree.size().0.max(1.0);
        tree.a11y(client, tree.focused(), width as f32 / css)
    }

    /// The spans as the probe's timings name them.
    pub(crate) fn timings(&self) -> Vec<(String, f64)> {
        let s = &self.spans;
        vec![
            ("og.ui.next.build".into(), s.build),
            ("og.ui.next.frame".into(), s.frame),
            ("og.ui.next.commit".into(), s.commit),
            ("og.ui.next.layout".into(), s.layout),
        ]
    }

    /// The TSX renderer's nodes, as the probe's UI dump lists them.
    pub(crate) fn elements(&self) -> Vec<og_probe::UiElement> {
        self.tree
            .as_ref()
            .map(|tree| Self::op_elements(tree, self.unit).0)
            .unwrap_or_default()
    }

    /// The accessibility tree as the probe's semantic `ui` lists it, a
    /// parent before its children, in the surface's CSS px; each node with
    /// the agent actions, the id and the drag facts of the TSX element it
    /// is, and that element's path.
    pub(crate) fn semantic(&self) -> Vec<og_probe::SemanticNode> {
        let Some(tree) = self.tree.as_ref() else {
            return Vec::new();
        };
        let unit = self.unit;
        let ops = tree.dump_ops();
        let names = element_names(ops.iter().map(|n| (n.id, n.parent, n.agent_id)));
        let path = |id: u32| names.get(&id).map_or(String::new(), |n| n.1.clone());
        let by_id: std::collections::HashMap<_, _> = ops.iter().map(|n| (n.id, n)).collect();
        let by_node: std::collections::HashMap<_, _> = ops.iter().map(|n| (n.node, n)).collect();
        let outline = tree.a11y_outline();
        let nodes: std::collections::HashSet<_> = outline.iter().map(|o| o.id).collect();
        // A node's id is its element's `agentId`, else that of the nearest
        // element around it with one and no other node between them (a
        // control whose component carries its id on a wrapper).
        let id_of = |mut id: u32| loop {
            let Some(op) = by_id.get(&id) else {
                return String::new();
            };
            if !op.agent_id.is_empty() {
                return op.agent_id.to_owned();
            }
            match by_id.get(&op.parent) {
                Some(up) if !nodes.contains(&up.node) => id = up.id,
                _ => return String::new(),
            }
        };
        outline
            .into_iter()
            .map(|o| {
                let op = by_node.get(&o.id);
                og_probe::SemanticNode {
                    r#ref: o.id.to_string(),
                    parent: if o.parent == 0 {
                        String::new()
                    } else {
                        o.parent.to_string()
                    },
                    id: op.map_or(String::new(), |n| id_of(n.id)),
                    role: o.facts.role.into(),
                    name: o.facts.name,
                    value: o.facts.value,
                    states: o.facts.states.iter().map(|s| s.to_string()).collect(),
                    reader: o.actions.iter().map(|s| s.to_string()).collect(),
                    agent: op.map_or(Vec::new(), |n| {
                        n.agent.split_whitespace().map(str::to_owned).collect()
                    }),
                    draggable: op.is_some_and(|n| n.draggable),
                    drop_target: op.is_some_and(|n| n.drop_target),
                    range: o.range,
                    hold: op.and_then(|n| n.hold.clone()),
                    rect: o.rect.map(|v| v * unit),
                    path: op.map_or(String::new(), |n| path(n.id)),
                }
            })
            .collect()
    }

    /// The TSX renderer's nodes that show, and the focus order as their
    /// paths, with the accessibility tree built whole now (only when the
    /// probe asks). Each is what a game-making agent reads: its id and
    /// `path` ([`element_names`]: what `touch`, `touch_move_to` and the
    /// captures name), its box and text; a control's `role`; `disabled`,
    /// `checked` and `focused` among its states; its name only where its
    /// text is not it.
    fn op_elements(tree: &Tree, unit: f32) -> (Vec<og_probe::UiElement>, Vec<String>, Vec<String>) {
        const STATES: &[&str] = &["disabled", "checked", "focused"];
        let (facts, order) = tree.a11y_snapshot();
        let ops = tree.dump_ops();
        let drawing = drawing(ops.iter().map(|n| (n.id, n.parent, n.shown && n.draws)));
        let (vw, vh) = tree.size();
        let (vw, vh) = (vw * unit, vh * unit);
        let names = element_names(ops.iter().map(|n| (n.id, n.parent, n.agent_id)));
        let name = |id: u32| names.get(&id).map_or(String::new(), |n| n.0.clone());
        let path = |id: u32| names.get(&id).map_or(String::new(), |n| n.1.clone());
        let by_node: std::collections::HashMap<_, _> = ops.iter().map(|n| (n.node, n.id)).collect();
        let order = order
            .iter()
            .filter_map(|node| by_node.get(node).map(|&id| path(id)))
            .collect();
        let mut warnings = Vec::new();
        let elements = ops
            .iter()
            // What a scroller or a cut box hides entirely is not on screen;
            // a box that is empty of itself (a text with no face to measure
            // it, a zero-size view) still is, where it is laid out.
            .filter(|n| {
                n.shown
                    && !(n.clipped
                        && (n.visible[2] <= n.visible[0] || n.visible[3] <= n.visible[1]))
            })
            .map(|n| {
                let f = facts.get(&n.node);
                let control = f
                    .is_some_and(|f| CONTROLS.contains(&f.role) || f.states.contains(&"focusable"));
                let p = path(n.id);
                if control && !n.scrollable && vw > 0.0 && vh > 0.0 {
                    let [bx0, by0, bx1, by1] = n.bounds.map(|v| v * unit);
                    if bx1 > bx0 && by1 > by0 {
                        let past = (-bx0).max(-by0).max(bx1 - vw).max(by1 - vh);
                        if past > 1.0 {
                            warnings.push(format!(
                                "'{}' is laid out {} px past the {}x{} screen",
                                p,
                                past.round() as u32,
                                vw.round() as u32,
                                vh.round() as u32,
                            ));
                        }
                    }
                }
                // In the surface's CSS px, as og-ui's elements are.
                // The part that shows on screen; clipped when its
                // ancestors' cuts take some of it.
                let [x0, y0, x1, y1] = n.visible;
                let clipped = n.clipped;
                let [x, y, width, height] = [x0, y0, x1 - x0, y1 - y0].map(|v| v * unit);
                og_probe::UiElement {
                    id: name(n.id),
                    parent: if n.parent == 0 {
                        String::new()
                    } else {
                        name(n.parent)
                    },
                    path: p,
                    kind: n.kind.into(),
                    text: n.text.into(),
                    value: f.map_or(String::new(), |f| f.value.clone()),
                    role: f.filter(|_| control).map_or("", |f| f.role).into(),
                    name: f
                        .filter(|f| control && f.name != n.text)
                        .map_or(String::new(), |f| f.name.clone()),
                    states: f.map_or(Vec::new(), |f| {
                        let mut s: Vec<String> = f
                            .states
                            .iter()
                            .filter(|s| STATES.contains(s))
                            .map(|s| s.to_string())
                            .collect();
                        s.dedup();
                        s
                    }),
                    disabled: f.is_some_and(|f| f.states.contains(&"disabled")),
                    clipped,
                    x,
                    y,
                    width,
                    height,
                    detail: {
                        let mut d = serde_json::Map::new();
                        // Its op id and its parent's (0 at the root), which
                        // `id` and `parent` give way to an `agentId`.
                        d.insert("op".into(), json!({ "id": n.id, "parent": n.parent }));
                        let layer = [
                            "hud", "menu", "modal", "popover", "toast", "tooltip", "system",
                        ]
                        .get(n.layer as usize)
                        .copied()
                        .unwrap_or("hud");
                        d.insert("layer".into(), json!(layer));
                        // Neither it nor anything in it draws.
                        if !drawing.contains(&n.id) {
                            d.insert("draws".into(), json!(false));
                        }
                        d.insert("class".into(), json!(n.class));
                        d.insert("style".into(), json!(n.style));
                        d.insert("padding".into(), json!(n.padding.map(|v| v * unit)));
                        d.insert("border".into(), json!(n.border.map(|v| v * unit)));
                        d.insert(
                            "margin".into(),
                            json!(n.margin.map(|v| v.map(|v| v * unit))),
                        );
                        // A word its lines cut where UAX #14 has no break.
                        if !n.broken.is_empty() {
                            d.insert("brokenWords".into(), json!(n.broken));
                        }
                        // The screen rectangle its ancestors' scrollers and
                        // overflow cut it to (x, y, width, height): of its
                        // textLines, only what lies inside is drawn.
                        if let Some([cx0, cy0, cx1, cy1]) = n.clip {
                            d.insert(
                                "clip".into(),
                                json!([cx0, cy0, cx1 - cx0, cy1 - cy0].map(|v| v * unit)),
                            );
                            if n.clipped {
                                let [x0, y0, x1, y1] = n.bounds;
                                d.insert(
                                    "bounds".into(),
                                    json!([x0, y0, x1 - x0, y1 - y0].map(|v| v * unit)),
                                );
                            }
                        }
                        // Its text as drawn, for reading its ground in a
                        // frame: the ink as sRGB 0-255 with alpha 0-1, the
                        // font size and each line's box, in CSS px, before
                        // its transform.
                        if !n.lines.is_empty() {
                            let [r, g, b, a] = n.ink;
                            let srgb = og_core::color::linear_to_srgb8;
                            d.insert("ink".into(), json!([srgb(r), srgb(g), srgb(b), a]));
                            // The outline its glyphs stand in, as the ink
                            // is, and how far it reaches past them in CSS px.
                            if let Some([r, g, b, a, reach]) = n.halo {
                                d.insert(
                                    "halo".into(),
                                    json!([srgb(r), srgb(g), srgb(b), a, reach * unit]),
                                );
                            }
                            d.insert("fontSize".into(), json!(n.size * unit));
                            let lines: Vec<[f32; 4]> =
                                n.lines.iter().map(|l| l.map(|v| v * unit)).collect();
                            d.insert("textLines".into(), json!(lines));
                            // A transformed text's lines are boxes through
                            // this matrix (the quad it draws in).
                            if let Some([a, b, c, d2, tx, ty]) = n.transform {
                                d.insert(
                                    "textTransform".into(),
                                    json!([a, b, c, d2, tx * unit, ty * unit]),
                                );
                            }
                        }
                        // Its motion facts (og-ui `OpNode`): a press
                        // squashes it, and it enters from a `starting:`
                        // record and leaves to an `exit:` one.
                        if n.press {
                            d.insert("press".into(), json!(true));
                        }
                        let presence: Vec<&str> = ["enter", "exit"]
                            .into_iter()
                            .zip(n.presence)
                            .filter_map(|(k, on)| on.then_some(k))
                            .collect();
                        if !presence.is_empty() {
                            d.insert("presence".into(), json!(presence));
                        }
                        if n.modal {
                            d.insert("modal".into(), json!(true));
                        }
                        if !n.opening.is_empty() {
                            d.insert("opening".into(), json!(n.opening));
                        }
                        // The fill its nine-sliced frame is drawn in, sRGB
                        // 0-255 with alpha 0-1: a nested frame on the same
                        // ground as its parent's does not show.
                        if let Some([r, g, b, a]) = n.frame {
                            let srgb = og_core::color::linear_to_srgb8;
                            d.insert("frame".into(), json!([srgb(r), srgb(g), srgb(b), a]));
                        }
                        d.into_iter().collect()
                    },
                    ..Default::default()
                }
            })
            .collect();
        (elements, order, warnings)
    }

    /// A TSX node's box on the UI's surface, in CSS px, as last laid out
    /// (the inspector's panel): the tree's og-ui units times the unit.
    #[cfg(not(feature = "publish"))]
    pub(crate) fn op_box(&self, id: u32) -> Option<[f32; 4]> {
        let b = self.tree.as_ref()?.op_box(id)?;
        Some(b.map(|v| v * self.unit))
    }

    /// The new core's op nodes as the probe lists them, the focus order as
    /// their paths, and any offscreen layout warnings: for `og inspect ui`.
    pub(crate) fn op_dump(&self) -> (Vec<og_probe::UiElement>, Vec<String>, Vec<String>) {
        self.tree
            .as_ref()
            .map(|tree| Self::op_elements(tree, self.unit))
            .unwrap_or_default()
    }

    /// Paint observations (overlaps, drawn text lines, fills, draw count) read
    /// from the freshest painted arena and retained op tree: for `og ui check`.
    pub(crate) fn check_paint(&self, paint: &og_render::paint::Paint) -> CheckPaint {
        let unit = self.unit;
        let draws = paint.quads.len() as u32;
        let fills: Vec<og_api::wire::NativeUiFill> = paint
            .quads
            .iter()
            .map(|q| (q, drawn_color(paint, q)))
            .filter(|(q, color)| {
                let is_fill = q.kind == og_render::paint::PaintKind::Solid as u32
                    || q.kind == og_render::paint::PaintKind::Gradient as u32
                    || q.kind == og_render::paint::PaintKind::Image as u32;
                is_fill && q.rect[2] * unit >= 8.0 && q.rect[3] * unit >= 8.0 && color[3] > 0.0
            })
            .map(|(q, color)| og_api::wire::NativeUiFill {
                rect: q.rect.map(|v| v * unit).to_vec(),
                color: color.to_vec(),
            })
            .collect();
        let Some(tree) = self.tree.as_ref() else {
            return CheckPaint {
                draws,
                fills,
                ..Default::default()
            };
        };
        let (facts, _) = tree.a11y_snapshot();
        let ops = tree.dump_ops();
        let drawing = drawing(ops.iter().map(|n| (n.id, n.parent, n.shown && n.draws)));
        let (vw, vh) = tree.size();
        let (vw, vh) = (vw * unit, vh * unit);
        let parent: std::collections::HashMap<u32, u32> =
            ops.iter().map(|n| (n.id, n.parent)).collect();
        let path = |mut id: u32| {
            let mut ids = vec![id];
            while let Some(&p) = parent.get(&id).filter(|&&p| p != 0) {
                ids.push(p);
                id = p;
            }
            ids.iter()
                .rev()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join("/")
        };
        let within = |p: &str, anc: &str| {
            p == anc
                || p.strip_prefix(anc)
                    .is_some_and(|rest| rest.starts_with('/'))
        };
        let paths: Vec<String> = ops.iter().map(|n| path(n.id)).collect();
        let top_modal: Option<&str> = ops
            .iter()
            .zip(&paths)
            .filter(|(n, _)| n.shown && n.modal)
            .map(|(_, p)| p.as_str())
            .next_back();
        let allow_overlap_paths: Vec<&str> = ops
            .iter()
            .zip(&paths)
            .filter(|(n, _)| n.allow_overlap)
            .map(|(_, p)| p.as_str())
            .collect();

        struct BoxEntry<'a> {
            path: &'a str,
            outline: Outline,
            in_flow: bool,
            control: bool,
            draws: bool,
            rank: usize,
        }
        let mut texts = Vec::new();
        let mut boxes: Vec<BoxEntry<'_>> = Vec::new();
        let surface_area = vw * vh;

        for (n, p) in ops.iter().zip(&paths) {
            if !n.shown {
                continue;
            }
            if let Some(m) = top_modal
                && !within(p, m)
            {
                continue;
            }
            if !n.lines.is_empty() && !n.text.is_empty() {
                let clip_rect = match n.clip {
                    Some([cx0, cy0, cx1, cy1]) => {
                        [cx0, cy0, (cx1 - cx0).max(0.0), (cy1 - cy0).max(0.0)].map(|v| v * unit)
                    }
                    None => [0.0, 0.0, vw, vh],
                };
                for &[lx, ly, lw, lh] in &n.lines {
                    let bounds = match n.transform {
                        None => [lx, ly, lw, lh].map(|v| v * unit),
                        Some([a, b, c, d, tx, ty]) => {
                            let mut o = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
                            for [cx, cy] in
                                [[lx, ly], [lx + lw, ly], [lx, ly + lh], [lx + lw, ly + lh]]
                            {
                                let sx = a * cx + c * cy + tx;
                                let sy = b * cx + d * cy + ty;
                                o = [o[0].min(sx), o[1].min(sy), o[2].max(sx), o[3].max(sy)];
                            }
                            [o[0], o[1], (o[2] - o[0]).max(0.0), (o[3] - o[1]).max(0.0)]
                                .map(|v| v * unit)
                        }
                    };
                    texts.push(og_api::wire::NativeUiText {
                        text: n.text.to_owned(),
                        size: n.size * unit,
                        bounds: bounds.to_vec(),
                        clip: clip_rect.to_vec(),
                        color: n.ink.to_vec(),
                        source: Some(og_api::wire::NativeUiTextSource {
                            path: Some(p.clone()),
                            clipped: n.clipped,
                        }),
                    });
                }
            }
            let fully_clipped =
                n.clipped && (n.visible[2] <= n.visible[0] || n.visible[3] <= n.visible[1]);
            if fully_clipped {
                continue;
            }
            let f = facts.get(&n.node);
            let control =
                f.is_some_and(|f| CONTROLS.contains(&f.role) || f.states.contains(&"focusable"));
            if !control && n.lines.is_empty() {
                continue;
            }
            if allow_overlap_paths.iter().any(|ap| within(p, ap)) {
                continue;
            }
            let r = n.visible.map(|v| v * unit);
            let w = r[2] - r[0];
            let h = r[3] - r[1];
            if w <= 0.5 || h <= 0.5 {
                continue;
            }
            if surface_area > 0.0 && w * h >= 0.85 * surface_area {
                continue;
            }
            // As large as it is drawn; turned, the box about it has no corners of its own.
            let scale = match n.transform {
                None => 1.0,
                Some([a, b, c, d, ..]) if b == 0.0 && c == 0.0 => a.abs().min(d.abs()),
                Some(_) => 0.0,
            };
            boxes.push(BoxEntry {
                path: p.as_str(),
                outline: Outline {
                    rect: n.bounds.map(|v| v * unit),
                    radius: n.radius.map(|v| v * scale * unit),
                    visible: r,
                },
                in_flow: n.in_flow,
                control,
                draws: drawing.contains(&n.id),
                rank: n.rank,
            });
        }
        // One that draws nothing hides nothing: it is in the way of the controls it
        // lies on, whose touches it takes, and of nothing else.
        let clash = |a: &BoxEntry<'_>, b: &BoxEntry<'_>| {
            let (over, under) = if a.rank > b.rank { (a, b) } else { (b, a) };
            (over.draws && under.draws) || (!over.draws && under.control)
        };

        let mut overlaps = Vec::new();
        for i in 0..boxes.len() {
            let a = &boxes[i];
            for b in &boxes[i + 1..] {
                if within(a.path, b.path) || within(b.path, a.path) {
                    continue;
                }
                if !clash(a, b) {
                    continue;
                }
                if let Some(rect) = meet(&a.outline, &b.outline) {
                    overlaps.push(og_api::wire::NativeUiOverlap {
                        path: a.path.to_owned(),
                        other: b.path.to_owned(),
                        rect: rect.to_vec(),
                        in_flow: a.in_flow && b.in_flow,
                    });
                }
            }
        }

        CheckPaint {
            overlaps,
            texts,
            fills,
            draws,
        }
    }

    /// Whether the TSX tree's motion is still on its way to rest (finite
    /// animations, transitions and exits; never a loop): `dump_ui`'s
    /// `moving`.
    pub(crate) fn moving(&self) -> bool {
        self.tree.as_ref().is_some_and(|t| t.settling())
    }

    /// What `__runtime_probe__` reads beside the timings.
    pub(crate) fn probe(&self) -> Value {
        let s = &self.spans;
        let p = &self.paint;
        let (mut solid, mut gradient, mut glyph, mut path) = (0usize, 0usize, 0usize, 0usize);
        let (mut border, mut shadow, mut image, mut line, mut group) =
            (0usize, 0usize, 0usize, 0usize, 0usize);
        for q in &p.quads {
            match q.kind {
                k if k == og_render::paint::PaintKind::Solid as u32 => solid += 1,
                k if k == og_render::paint::PaintKind::Gradient as u32 => gradient += 1,
                k if k == og_render::paint::PaintKind::Raster as u32 => glyph += 1,
                k if k == og_render::paint::PaintKind::Border as u32 => border += 1,
                k if k == og_render::paint::PaintKind::Shadow as u32
                    || k == og_render::paint::PaintKind::InsetShadow as u32 =>
                {
                    shadow += 1;
                }
                k if k == og_render::paint::PaintKind::Image as u32 => image += 1,
                k if k == og_render::paint::PaintKind::Line as u32 => line += 1,
                k if k == og_render::paint::PaintKind::Path as u32 => path += 1,
                k if k == og_render::paint::PaintKind::Group as u32 => group += 1,
                _ => {}
            }
        }
        // The first glyphs' places, as the paint pass reads them.
        let glyphs: Vec<Value> = p
            .quads
            .iter()
            .filter(|q| q.kind == og_render::paint::PaintKind::Raster as u32)
            .take(4)
            .map(|q| {
                json!({
                    "x": q.rect[0], "y": q.rect[1], "width": q.rect[2], "height": q.rect[3],
                    "color": drawn_color(p, q), "clip": q.clip, "tier": q.a, "page": q.b,
                })
            })
            .collect();
        let kinds = json!({
            "solid": solid,
            "gradient": gradient,
            "glyph": glyph,
            "border": border,
            "shadow": shadow,
            "image": image,
            "line": line,
            "path": path,
            "group": group,
        });
        json!({
            "build_ms": s.build, "build_allocations": s.build_allocations,
            "frame_ms": s.frame, "commit_ms": s.commit, "layout_ms": s.layout,
            "allocations": s.allocations,
            "elements": s.elements, "quads": p.quads.len(), "gradients": p.gradients.len(),
            "kinds": kinds, "font": self.font, "glyphs": glyphs,
            "generation": p.generation,
        })
    }
}

/// Quad `q`'s colour as `paint` draws it: at its opacity entry.
fn drawn_color(paint: &og_render::paint::Paint, q: &og_render::paint::PaintQuad) -> [f32; 4] {
    let fade = paint.alphas.get(q.alpha as usize).copied().unwrap_or(1.0);
    [q.color[0], q.color[1], q.color[2], q.color[3] * fade]
}

/// What the probe names each TSX element by (`dump_ui`, `touch`,
/// `touch_move_to`): its `agentId` (a component's `id`) when it has one,
/// else its op id; and its path, those names from the root down. Takes each
/// element's op id, parent op id (0 at the root) and `agentId`.
fn element_names<'a>(
    ops: impl Iterator<Item = (u32, u32, &'a str)>,
) -> std::collections::HashMap<u32, (String, String)> {
    let ops: Vec<_> = ops.collect();
    let parent: std::collections::HashMap<u32, u32> =
        ops.iter().map(|&(id, parent, _)| (id, parent)).collect();
    let name: std::collections::HashMap<u32, String> = ops
        .iter()
        .map(|&(id, _, agent)| {
            let own = if agent.is_empty() {
                id.to_string()
            } else {
                agent.to_owned()
            };
            (id, own)
        })
        .collect();
    ops.iter()
        .map(|&(id, _, _)| {
            let mut chain = vec![name[&id].clone()];
            let mut at = id;
            while let Some(&p) = parent.get(&at).filter(|&&p| p != 0) {
                chain.push(name.get(&p).cloned().unwrap_or_else(|| p.to_string()));
                at = p;
            }
            chain.reverse();
            (id, (name[&id].clone(), chain.join("/")))
        })
        .collect()
}
