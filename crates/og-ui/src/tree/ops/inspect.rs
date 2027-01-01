//! Probe dumps (`dump_ops`), accessibility tree snapshots, and op-node box
//! queries.

use super::*;

/// An op node as the probe lists it ([`Tree::dump_ops`]).
#[derive(Clone, Debug, PartialEq)]
pub struct OpNode<'a> {
    pub id: u32,
    pub parent: u32,
    pub node: Id,
    /// Retained host kind, author classes and inline declarations.
    pub kind: &'static str,
    pub class: &'a str,
    pub style: &'a str,
    /// Root mount layer rank, inherited through logical parents.
    pub layer: u8,
    /// Padding and border widths, top/right/bottom/left, in layout units.
    pub padding: [f32; 4],
    pub border: [f32; 4],
    /// Declared margins resolved against the containing width; `None` denotes `auto`.
    pub margin: [Option<f32>; 4],
    pub rect: [f32; 4],
    /// The laid-out box on screen (x0, y0, x1, y1), through its transform,
    /// before ancestor cuts.
    pub bounds: [f32; 4],
    /// The part of it a scroller or a box cutting its overflow lets show
    /// on screen (x0, y0, x1, y1): `rect`, or under a transform the box
    /// bounding `rect` drawn through it, cut to `clip`.
    pub visible: [f32; 4],
    /// The rectangle on screen it is drawn cut to (x0, y0, x1, y1), by
    /// its ancestors' scrollers and overflow; `None` when nothing cuts it.
    pub clip: Option<[f32; 4]>,
    /// Whether `clip` cuts any of it.
    pub clipped: bool,
    /// Whether an ancestor scroll container can scroll this node into view.
    pub scrollable: bool,
    pub shown: bool,
    pub text: &'a str,
    /// Where its laid-out lines cut a word with no UAX #14 break there,
    /// each as `end of the line|start of the next`: a text measured
    /// narrower than it draws. Empty: none.
    pub broken: Vec<String>,
    /// Its text as drawn: the ink (linear RGB, alpha with its opacity),
    /// the font size in CSS px, and each line's box (x, y, width, height:
    /// the em at its baseline) before `transform`. Empty lines: it draws
    /// no text.
    pub ink: [f32; 4],
    /// The outline its glyphs stand in: an outlining text shadow (one
    /// that reaches round every side of the glyph: layers offset both
    /// ways on both axes, or blurred) or a text stroke, as its colour
    /// (linear RGBA, alpha with its opacity) and how far it reaches past
    /// the glyph in CSS px. `None`: none, or only a drop shadow.
    pub halo: Option<[f32; 5]>,
    pub size: f32,
    pub lines: Vec<[f32; 4]>,
    /// The transform its lines are drawn through, `[a, b, c, d, tx, ty]`
    /// (a point `(x, y)` lands at `(a x + c y + tx, b x + d y + ty)`), when
    /// it or an ancestor has one: a line's quad on screen is its box
    /// through it.
    pub transform: Option<[f32; 6]>,
    /// A press squashes it: an enabled control a finger presses that its
    /// own `active:` classes move.
    pub press: bool,
    /// Its classes give it a `starting:` record it enters from (0) and an
    /// `exit:` record it leaves to (1).
    pub presence: [bool; 2],
    /// A `modal` view: a dialog the rest waits behind.
    pub modal: bool,
    /// It draws a nine-sliced frame its fill colours (a tint mask): that
    /// fill (linear RGB, alpha), at rest. `None`: no such frame.
    pub frame: Option<[f32; 4]>,
    /// Its `name` (what `anchor` finds it by), `agentActions` and
    /// `agentId`: empty for none.
    pub name: &'a str,
    pub agent: &'a str,
    pub agent_id: &'a str,
    /// It is `draggable`, and a `dropTarget`.
    pub draggable: bool,
    pub drop_target: bool,
    /// The hold-to-confirm duration, progress and current held state.
    pub hold: Option<og_api::wire::UiHoldState>,
    /// Whether this node participates in normal layout flow (not `position: absolute`).
    pub in_flow: bool,
    /// Whether the author declared `data-og-overlap` to permit intentional overlaps.
    pub allow_overlap: bool,
    /// The opening of a painted picture it is (`data-opening`): empty for none.
    pub opening: &'a str,
    /// Its corner radii as they fit its box (top left, top right, bottom right,
    /// bottom left), which cut what it draws and where a press reaches it.
    pub radius: [f32; 4],
    /// It draws something itself: a ground, a text, a picture, a line.
    pub draws: bool,
    /// A thumb's own control (a stick, a pad, a touch button, a look or
    /// cancel zone), which feeds an input action.
    pub touch: bool,
    /// Its `tabIndex` is negative: a pointer's own, which the keys pass by.
    pub pointer_only: bool,
    /// It answers a press or a drag, so a finger reaches it [`og_ui_model::TOUCH_TARGET`]
    /// square at the least, however small it is drawn.
    pub grows: bool,
    /// Its place in the order the tree is painted in: a higher one is on top.
    pub rank: usize,
}

impl Tree {
    /// The accessibility update to send `client` after this frame, when
    /// what it shows changed: the arena's nodes with their semantics, at
    /// the viewport's size and `scale` (physical px per CSS px). `focus`:
    /// the arena node the keyboard's focus is on.
    pub fn a11y(
        &self,
        client: &mut a11y::Tree,
        focus: Option<Id>,
        scale: f32,
    ) -> Option<accesskit::TreeUpdate> {
        let (width, height) = self.size;
        let viewport = a11y::Viewport {
            width,
            height,
            scale,
        };
        client.update(&self.arena, &self.sem, focus, viewport)
    }

    /// Every live op node, for the probe: its op id, its op parent's (0 at
    /// a mount's top), its arena node, its box on screen (x, y, width,
    /// height) as last painted, whether it shows, and its text. What is on
    /// its way out (an exit playing) is gone already, as for a reader.
    pub fn dump_ops(&self) -> Vec<OpNode<'_>> {
        let mut ranks = vec![0; self.els.len()];
        for (rank, &e) in self.stacking.order.iter().enumerate() {
            ranks[e as usize] = rank;
        }
        self.els
            .iter()
            .enumerate()
            .filter(|&(e, el)| !el.dead && el.js != NONE && !self.leaving_in(e as u32))
            .filter_map(|(e, el)| {
                let &(x, y, shown, _) = self.abs.get(e)?;
                let mut b = self.arena.box_of(el.node);
                // A span in a paragraph is where a press on it lands.
                let (x, y) = match self.span_piece(e as u32) {
                    Some([sx, sy, w, h]) => {
                        (b.w, b.h) = (w, h);
                        (sx, sy)
                    }
                    None => (x, y),
                };
                let transform_mat = self
                    .xfs
                    .get(e)
                    .copied()
                    .filter(|&xf| xf != 0)
                    .and_then(|xf| self.painted_transforms.get(xf as usize).copied());
                let transform =
                    transform_mat.map(|[a, b, c, d, tx, ty, _, _]| [a, b, c, d, tx, ty]);
                // Its box on screen: through its transform, the box that
                // bounds it there, where the cuts (screen space) apply.
                let own = match transform_mat {
                    None => [x, y, x + b.w, y + b.h],
                    Some(m) => og_draw::paint::transform_bounds(&m, [x, y, x + b.w, y + b.h])
                        .unwrap_or([x, y, x, y]),
                };
                // An anchored node escapes its ancestors' clips.
                let clip = match el.arena_parent {
                    _ if el.anchored().is_some() => None,
                    NONE => None,
                    p => self.cuts.get(p as usize).copied().filter(|c| {
                        c[0] > f32::MIN || c[1] > f32::MIN || c[2] < f32::MAX || c[3] < f32::MAX
                    }),
                };
                let cut = clip.unwrap_or(own);
                let visible = [
                    own[0].max(cut[0]),
                    own[1].max(cut[1]),
                    own[2].min(cut[2]).max(own[0].max(cut[0])),
                    own[3].min(cut[3]).max(own[1].max(cut[1])),
                ];
                let clipped = visible != own;
                let scrollable = {
                    let mut p = el.parent;
                    let mut found = false;
                    while p != NONE {
                        if self
                            .input
                            .per(p)
                            .is_some_and(|per| per.scroller || per.spills != [false; 2])
                        {
                            found = true;
                            break;
                        }
                        p = self.els[p as usize].parent;
                    }
                    found
                };
                // Its text as the last paint laid it out.
                let glyphs = el
                    .leaf
                    .filter(|_| !el.text.is_empty())
                    .and_then(|leaf| self.texts.leaf(leaf))
                    .filter(|g| !g.fill.is_empty() && *g.text == *el.text);
                let parent = match el.parent {
                    NONE => 0,
                    p => self.els[p as usize].js,
                };
                let (class, style) = self.classes.declarations(el.class);
                let mut root = e;
                while self.els[root].parent != NONE {
                    root = self.els[root].parent as usize;
                }
                let border = el.record.skin.border;
                let [l, t, r, bo] = b.inset;
                let margin = taffy::CoreStyle::margin(&el.record.layout);
                let basis = self
                    .arena
                    .parent(el.node)
                    .map_or(self.size.0, |p| self.arena.box_of(p).w);
                Some(OpNode {
                    id: el.js,
                    parent,
                    node: el.node,
                    kind: match self.sem.get(el.node).kind {
                        a11y::Kind::View => "view",
                        a11y::Kind::Text => "text",
                        a11y::Kind::Image => "image",
                        a11y::Kind::Icon => "icon",
                        a11y::Kind::Scroll => "scroll",
                        a11y::Kind::Input => "input",
                        a11y::Kind::Line => "line",
                        a11y::Kind::Effect => "effect",
                        a11y::Kind::Path => "path",
                        a11y::Kind::Placeholder => "placeholder",
                    },
                    class,
                    style,
                    layer: self.els[root].layer,
                    padding: std::array::from_fn(|k| ([t, r, bo, l][k] - border[k]).max(0.0)),
                    border,
                    margin: [margin.top, margin.right, margin.bottom, margin.left]
                        .map(|v| v.resolve_to_option(basis, rune_taffy::calc::resolve)),
                    rect: [x, y, b.w, b.h],
                    bounds: own,
                    visible,
                    clip,
                    clipped,
                    scrollable,
                    shown,
                    text: &el.text,
                    broken: glyphs.map_or(Vec::new(), crate::text::Leaf::broken_words),
                    ink: self.shown.get(e).map_or([0.0; 4], |s| {
                        [s.ink[0], s.ink[1], s.ink[2], s.ink[3] * s.alpha]
                    }),
                    halo: self
                        .shown
                        .get(e)
                        .and_then(|s| halo(s.ink, s.alpha, &s.text_shadows, &s.text_stroke)),
                    size: glyphs.map_or(0.0, |g| g.size()),
                    lines: glyphs.zip(el.leaf).map_or(Vec::new(), |(g, leaf)| {
                        let lb = self.arena.box_of(leaf);
                        let size = g.size();
                        g.lines
                            .iter()
                            .map(|&[dx, baseline, w]| {
                                [x + lb.x + dx, y + lb.y + baseline - 0.8 * size, w, size]
                            })
                            .collect()
                    }),
                    transform,
                    press: el.squash
                        && self.presses(e as u32)
                        && self
                            .input
                            .per(e as u32)
                            .is_none_or(|p| p.states & DISABLED == 0)
                        && !self.catcher(e as u32),
                    presence: [0, 1].map(|k| self.classes.presence(el.class, k).is_some()),
                    modal: self.input.per(e as u32).is_some_and(|p| p.modal),
                    frame: {
                        let im = &el.record.skin.image;
                        (im.texture != 0
                            && im.slice != [0.0; 4]
                            && im.tint == crate::record::Tint::Fill)
                            .then_some(el.record.skin.fill)
                    },
                    name: self.input.per(e as u32).map_or("", |p| &p.name),
                    agent: self.input.per(e as u32).map_or("", |p| &p.agent),
                    agent_id: self.input.per(e as u32).map_or("", |p| &p.agent_id),
                    draggable: self.input.per(e as u32).is_some_and(|p| !p.drag.is_empty()),
                    drop_target: self.input.per(e as u32).is_some_and(|p| !p.drop.is_empty()),
                    hold: self.hold_state(e as u32),
                    in_flow: el.record.layout.position() != taffy::Position::Absolute,
                    allow_overlap: el.attrs.iter().any(|a| a.as_ref() == "og-overlap"),
                    opening: el
                        .attrs
                        .iter()
                        .find_map(|a| a.strip_prefix("[opening=")?.strip_suffix(']'))
                        .unwrap_or(""),
                    radius: super::super::paint::radii(
                        self.motion.skin(el.node, &el.record.skin).radius,
                        b.w,
                        b.h,
                    ),
                    draws: self.draws(e),
                    touch: self.input.zone_els.contains(&(e as u32)),
                    pointer_only: self.sem.get(el.node).tab_index.is_some_and(|t| t < 0),
                    grows: self.grows(e) || self.input.zone_els.contains(&(e as u32)),
                    rank: ranks[e],
                })
            })
            .collect()
    }

    /// The accessibility tree now, built whole ([`a11y::snapshot`]), with
    /// the focus where input put it: each arena node's facts and the focus
    /// order. For readers that ask once (the probe).
    pub fn a11y_snapshot(&self) -> (rustc_hash::FxHashMap<Id, a11y::Facts>, Vec<Id>) {
        let (width, height) = self.size;
        let viewport = a11y::Viewport {
            width,
            height,
            scale: 1.0,
        };
        a11y::snapshot(&self.arena, &self.sem, self.focused(), viewport)
    }

    /// The accessibility tree now as a reader walks it ([`a11y::outline`]),
    /// with the focus where input put it: the probe's semantic tree.
    pub fn a11y_outline(&self) -> Vec<a11y::Outlined> {
        let (width, height) = self.size;
        let viewport = a11y::Viewport {
            width,
            height,
            scale: 1.0,
        };
        a11y::outline(&self.arena, &self.sem, self.focused(), viewport)
    }

    /// The viewport the tree lays out in, CSS px.
    pub fn size(&self) -> (f32, f32) {
        self.size
    }

    /// Op node `id`'s box (x, y, width, height) as last painted, in the
    /// tree's units, when it shows.
    pub fn op_box(&self, id: u32) -> Option<[f32; 4]> {
        let e = self.op(id).ok()? as usize;
        let &(x, y, shown, _) = self.abs.get(e)?;
        let b = self.arena.box_of(self.els[e].node);
        shown.then_some([x, y, b.w, b.h])
    }
}

/// The outline a text in `ink` stands in ([`OpNode::halo`]): its text
/// stroke, else its text shadow when the layers reach round the glyph.
fn halo(
    ink: Rgba,
    alpha: f32,
    shadows: &crate::record::TextShadows,
    stroke: &crate::record::TextStroke,
) -> Option<[f32; 5]> {
    if stroke.width >= 1.0 && stroke.color[3] > 0.0 {
        let [r, g, b, a] = stroke.color;
        return Some([r, g, b, a * alpha, stroke.width / 2.0]);
    }
    let (mut sides, mut reach, mut color) = ([false; 4], 0.0f32, None);
    for (layer, kind) in shadows.each() {
        let c = crate::record::TextShadows::color(layer, kind, ink);
        if c[3] <= 0.0 {
            continue;
        }
        let [x, y] = layer.offset;
        let r = x.abs().max(y.abs()) + layer.blur / 2.0;
        if layer.blur >= 2.0 {
            sides = [true; 4];
        }
        sides[0] |= x > 0.0;
        sides[1] |= x < 0.0;
        sides[2] |= y > 0.0;
        sides[3] |= y < 0.0;
        reach = reach.max(r);
        color.get_or_insert(c);
    }
    let [r, g, b, a] = color.filter(|_| sides.iter().all(|s| *s))?;
    Some([r, g, b, a * alpha, reach])
}
