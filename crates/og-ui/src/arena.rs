//! The element arena: every element a slot indexed by `u32`, laid out on
//! rune-taffy's dense store. An element's layout style is a typed
//! `CompactStyle` set when its record is applied; a write that changes
//! nothing marks nothing. A frame with nothing dirty returns at once: no
//! traversal, no layout and no allocation. When elements come, go or move,
//! the store is reconciled along the paths to what changed: an unchanged
//! subtree keeps its slots as they are, unread.

use rune_taffy::{BoxLayout, CompactStyle, LayoutStore, SlotId};
use taffy::{AvailableSpace, LayoutInput, ResolveOrZero, Size};

/// An element's index in its arena.
pub type Id = u32;

const NONE: Id = u32::MAX;

#[derive(Clone, Debug)]
struct Node {
    parent: Id,
    children: Vec<Id>,
    key: u64,
    style: CompactStyle,
    /// What its `space-*` gives its children ([`spaced`]).
    space: crate::record::Spacing,
    /// Its `orbit-*`: where its children sit ([`Arena::set_orbit`]).
    orbit: Option<[f32; 3]>,
    /// Whether this node is a `@container` / `@container/<name>` query container
    /// (applies Taffy layout containment and zero auto min-inline-size).
    container: bool,
    /// A text leaf's text and how it runs, and the hash of both: what the
    /// store's measure key is, made when either changes.
    text: Option<(String, Run)>,
    measure: Option<u64>,
    /// What changed in it or under it since the last reconcile ([`WALK`],
    /// [`KIDS`], [`REMEASURE`]).
    walk: u8,
    /// The reconcile that last reached it.
    reached: u64,
    /// A text leaf's recent measures (min, max and constrained widths) plus
    /// first baseline (`f32::NAN` when none), by the width given
    /// ([`Avail::key`]; `EMPTY`: unused): layout asks the same sizes many
    /// times, and a measure breaks lines. Cleared when its text or run changes.
    memo: std::cell::Cell<[(u64, f32, f32, f32); MEMO_SLOTS]>,
    slot: SlotId,
    /// Released back to [`Arena::free`], awaiting reuse.
    dead: bool,
}

/// [`Node::walk`]: it or a node under it changed; a reconcile syncs it.
const WALK: u8 = 1;
/// Its children came, went or moved: each syncs its own style again (its
/// parent's `space-*` margin depends on which child is last).
const KIDS: u8 = 2;
/// Its text measures again though its text and run are the same.
const REMEASURE: u8 = 4;

/// The hash of a text leaf's text and run: its measure key in the store.
fn measure_key(text: &str, run: &Run) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = rustc_hash::FxHasher::default();
    text.hash(&mut h);
    run.hash(&mut h);
    h.finish()
}

const EMPTY: u64 = u64::MAX - 2;
const MEMO_SLOTS: usize = 8;
const NO_MEMO: [(u64, f32, f32, f32); MEMO_SLOTS] = [(EMPTY, 0.0, 0.0, f32::NAN); MEMO_SLOTS];

/// How a text leaf's text runs: what its layout is made from, resolved
/// from its element's record ([`crate::record::Text`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    /// Font size, CSS px.
    pub size: f32,
    /// Letter spacing, CSS px.
    pub tracking: f32,
    /// Line height, CSS px; negative is CSS `normal`: the ascent and
    /// descent of the fonts drawn on the line.
    pub line: f32,
    pub weight: u16,
    /// Stays on one line.
    pub nowrap: bool,
    /// The most lines it takes (`line-clamp-*`); 0 all.
    pub clamp: u16,
    /// Its `font-family` list (a CSS list, interned); `None`: the theme's
    /// sans.
    pub family: Option<nsh_tailwind::style::FontFamily>,
    pub italic: bool,
    /// `font-variant-*` (NSH's `FontVariant` bits).
    pub variant: u8,
    /// `overflow-wrap`: 0 normal, 1 break-word, 2 anywhere.
    pub wrap: u8,
    pub hyphens: og_text::layout::Hyphens,
    /// `text-overflow: ellipsis`.
    pub ellipsis: bool,
    /// `text-align`: 0 start, 1 center, 2 right, 3 left, 4 justify, 5 end.
    pub align: u8,
    /// `text-transform`: 0 none, 1 uppercase, 2 lowercase, 3 capitalize.
    pub transform: u8,
    /// A one-line field's text (an `Input` without `multiline`): it stays
    /// on one line and takes no more width than its box has, as an HTML
    /// input's text scrolls inside it instead of widening it.
    pub field: bool,
    /// `writing-mode: vertical-rl`: its lines are columns, right to left,
    /// its glyphs upright.
    pub vertical: bool,
    /// `text-fit`: minimum font size (CSS px) for shrink-to-fit binary search;
    /// `0.0` disables auto-shrinking.
    pub fit_min: f32,
    /// `text-trim`: optical cap/alphabetic trimming (`text-box-trim`).
    pub trim: bool,
    /// `white-space`: 0 unset (preserve-breaks), 1 collapse (`normal`/`nowrap`), 2 pre, 3 pre-wrap, 4 pre-line.
    pub whitespace: u8,
    /// `word-break`: 0 normal, 1 break-all, 2 keep-all.
    pub word_break: u8,
}

impl Run {
    /// `size` px, untracked, lines 1.2 apart, wrapping.
    pub fn sized(size: f32) -> Run {
        Run {
            size,
            tracking: 0.0,
            line: size * 1.2,
            weight: 400,
            nowrap: false,
            clamp: 0,
            family: None,
            italic: false,
            variant: 0,
            wrap: 0,
            hyphens: og_text::layout::Hyphens::Manual,
            ellipsis: false,
            align: 0,
            transform: 0,
            field: false,
            vertical: false,
            fit_min: 0.0,
            trim: false,
            whitespace: 0,
            word_break: 0,
        }
    }

    /// Hashes everything a layout is made from.
    fn hash(&self, h: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        [self.size, self.tracking, self.line, self.fit_min]
            .map(f32::to_bits)
            .hash(h);
        (self.weight, self.nowrap, self.family, self.italic).hash(h);
        (
            self.variant,
            self.wrap,
            self.ellipsis,
            self.align,
            self.transform,
            self.field,
            self.vertical,
            self.trim,
            self.whitespace,
            self.word_break,
        )
            .hash(h);
        self.clamp.hash(h);
        self.hyphens.hash(h);
    }
}

/// The width a text leaf is measured at (CSS Sizing 3 §4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Avail {
    /// Its min-content size: broken at every opportunity.
    Min,
    /// Its max-content size: broken only where its text says.
    Max,
    /// Broken at this width, CSS px.
    Width(f32),
    /// Broken at this width with a definite height ceiling (`text-fit`), CSS px.
    Box(f32, f32),
}

impl Avail {
    pub(crate) fn key(self) -> u64 {
        match self {
            Avail::Max => u64::MAX,
            Avail::Min => u64::MAX - 1,
            Avail::Width(w) => u64::from(w.to_bits()),
            Avail::Box(w, h) if h.is_finite() && h > 0.0 => {
                u64::from(w.to_bits()) | (u64::from(h.to_bits()) << 32)
            }
            Avail::Box(w, _) => u64::from(w.to_bits()),
        }
    }

    fn of(key: u64) -> Avail {
        match key {
            u64::MAX => Avail::Max,
            k if k == u64::MAX - 1 => Avail::Min,
            k => {
                let w = f32::from_bits(k as u32);
                let hi = (k >> 32) as u32;
                if hi == 0 {
                    Avail::Width(w)
                } else {
                    Avail::Box(w, f32::from_bits(hi))
                }
            }
        }
    }
}

/// Measures a text leaf (its id, its text and run): its `(width, height, first_baseline)`
/// at the width it may take (`first_baseline` is `f32::NAN` when absent).
pub type Measure<'a> = dyn FnMut(Id, &str, &Run, Avail) -> (f32, f32, f32) + 'a;

#[derive(Clone, Debug)]
pub struct Arena {
    nodes: Vec<Node>,
    /// Released node ids ready to reuse in [`Arena::push`].
    free: Vec<Id>,
    store: LayoutStore,
    root_slot: SlotId,
    /// Something changed since the last layout.
    dirty: bool,
    /// An element was added or taken out: the store is reconciled along
    /// the marked paths ([`Node::walk`]). Else only `touched` is patched
    /// into it.
    structure: bool,
    /// Reconciles so far.
    commits: u64,
    /// Elements whose style (true) or text (false) changed since the
    /// last layout, each once.
    touched: Vec<(Id, bool)>,
    /// Text leaves whose text changed since the last layout, each once,
    /// their memo kept: one whose new text measures the same at the widths
    /// it was laid out at moves nothing (a clock's next minute).
    retexted: Vec<Id>,
    next_key: u64,
    /// Counts what moves what the arena shows: a layout that laid out, a
    /// text that changed.
    rev: u64,
}

impl Default for Arena {
    fn default() -> Self {
        Self::new()
    }
}

impl Arena {
    /// An arena holding its root (id 0), a flex column.
    pub fn new() -> Arena {
        let mut a = Arena {
            nodes: Vec::new(),
            free: Vec::new(),
            store: LayoutStore::new(),
            root_slot: SlotId(0),
            dirty: true,
            structure: true,
            touched: Vec::new(),
            retexted: Vec::new(),
            next_key: 0,
            rev: 0,
            commits: 0,
        };
        a.push(NONE);
        a
    }

    fn push(&mut self, parent: Id) -> Id {
        self.next_key += 1;
        let id = if let Some(id) = self.free.pop() {
            let n = &mut self.nodes[id as usize];
            n.parent = parent;
            n.children.clear();
            n.key = self.next_key;
            n.style = CompactStyle::default();
            n.space = crate::record::Spacing::default();
            n.orbit = None;
            n.container = false;
            n.text = None;
            n.measure = None;
            n.memo.set(NO_MEMO);
            n.slot = DETACHED;
            n.dead = false;
            id
        } else {
            let id = self.nodes.len() as Id;
            self.nodes.push(Node {
                parent,
                children: Vec::new(),
                key: self.next_key,
                style: CompactStyle::default(),
                space: crate::record::Spacing::default(),
                orbit: None,
                container: false,
                text: None,
                measure: None,
                walk: 0,
                reached: 0,
                memo: std::cell::Cell::new(NO_MEMO),
                // Not laid out yet: an empty box until a reconcile reaches it.
                slot: DETACHED,
                dead: false,
            });
            id
        };
        if parent != NONE {
            self.nodes[parent as usize].children.push(id);
            self.mark(parent, KIDS);
        }
        self.mark(id, 0);
        self.dirty = true;
        self.structure = true;
        id
    }

    /// Marks `id` changed (`bits` of [`Node::walk`] beside [`WALK`]) and
    /// every node above it on the way to its root.
    fn mark(&mut self, id: Id, bits: u8) {
        self.nodes[id as usize].walk |= WALK | bits;
        let mut p = self.nodes[id as usize].parent;
        while p != NONE {
            self.nodes[p as usize].walk |= WALK;
            p = self.nodes[p as usize].parent;
        }
    }

    /// A new element, the last child of `parent`.
    pub fn element(&mut self, parent: Id, style: CompactStyle) -> Id {
        let id = self.push(parent);
        self.nodes[id as usize].style = style;
        id
    }

    /// A new text leaf, the last child of `parent`.
    pub fn text(&mut self, parent: Id, text: &str, size: f32) -> Id {
        let id = self.push(parent);
        let run = Run::sized(size);
        self.nodes[id as usize].measure = Some(measure_key(text, &run));
        self.nodes[id as usize].text = Some((text.into(), run));
        id
    }

    /// Sets how a text leaf runs; the same run marks nothing.
    pub fn set_run(&mut self, id: Id, run: Run) {
        if let Some((t, r)) = &mut self.nodes[id as usize].text
            && *r != run
        {
            *r = run;
            self.nodes[id as usize].measure = Some(measure_key(t, &run));
            self.nodes[id as usize].memo.set(NO_MEMO);
            self.touch(id, false);
        }
    }

    /// Every text leaf measures again at the next layout: the font it
    /// measures in changed (a locale linked a face for what it lacked).
    pub fn remeasure(&mut self) {
        for id in 0..self.nodes.len() as Id {
            if !self.nodes[id as usize].dead && self.nodes[id as usize].text.is_some() {
                self.nodes[id as usize].memo.set(NO_MEMO);
                self.touch(id, false);
            }
        }
    }

    /// Text leaf `id` measures again at the next layout: what it is laid
    /// out from beside its text and run changed (a paragraph's spans).
    pub fn remeasure_one(&mut self, id: Id) {
        self.nodes[id as usize].memo.set(NO_MEMO);
        self.touch(id, false);
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.len() <= 1
    }

    pub fn parent(&self, id: Id) -> Option<Id> {
        let p = self.nodes[id as usize].parent;
        (p != NONE).then_some(p)
    }

    /// An element's children, in order.
    pub fn children(&self, id: Id) -> &[Id] {
        &self.nodes[id as usize].children
    }

    /// A text leaf's text and how it runs.
    pub fn text_run(&self, id: Id) -> &Option<(String, Run)> {
        &self.nodes[id as usize].text
    }

    /// A text leaf's text.
    pub fn text_of(&self, id: Id) -> Option<&str> {
        self.nodes[id as usize].text.as_ref().map(|(t, _)| &**t)
    }

    /// Whether it makes a box (its style is not `display: none`).
    pub fn shown(&self, id: Id) -> bool {
        self.nodes[id as usize].style.display() != taffy::Display::None
    }

    /// Counts what moved what the arena shows: each layout that laid
    /// something out and each text that changed. Equal: nothing did.
    pub fn rev(&self) -> u64 {
        self.rev
    }

    /// Sets an element's style; an equal style marks nothing.
    pub fn set_style(&mut self, id: Id, style: CompactStyle) {
        let n = &mut self.nodes[id as usize];
        if n.style != style {
            n.style = style;
            self.touch(id, true);
        }
    }

    /// Sets the margins an element gives its children but the last
    /// (`space-x-*`); its children lay out again when they change.
    pub fn set_space(&mut self, id: Id, space: crate::record::Spacing) {
        if self.nodes[id as usize].space != space {
            self.nodes[id as usize].space = space;
            for k in 0..self.nodes[id as usize].children.len() {
                self.touch(self.nodes[id as usize].children[k], true);
            }
        }
    }

    /// Sets an element's `orbit-*` ([`crate::record::Record::orbit`]) as
    /// `[from, step, gap]`, the gap its resolved `gap-*` in px:
    /// [`Arena::box_of`] then places each of its shown children on the
    /// circle instead of where the flow put it, so painting, hit testing
    /// and touch zones all read the orbit's place. A child should be
    /// `absolute`, out of the flow it leaves.
    pub fn set_orbit(&mut self, id: Id, orbit: Option<[f32; 3]>) {
        if self.nodes[id as usize].orbit != orbit {
            self.nodes[id as usize].orbit = orbit;
            self.touch(id, true);
        }
    }

    /// Marks whether `id` is a CSS `@container` query container (enables Taffy
    /// layout containment and inline-size containment clamping so descendants
    /// cannot oscillate the container's own width across multi-pass queries).
    pub fn set_container(&mut self, id: Id, container: bool) {
        if self.nodes[id as usize].container != container {
            self.nodes[id as usize].container = container;
            self.touch(id, true);
        }
    }

    /// Sets a text leaf's text; the same text marks nothing.
    pub fn set_text(&mut self, id: Id, text: &str) {
        let n = &mut self.nodes[id as usize];
        if let Some((t, run)) = &mut n.text
            && &**t != text
        {
            t.clear();
            t.push_str(text);
            n.measure = Some(measure_key(t, run));
            self.dirty = true;
            self.rev += 1;
            if !self.retexted.contains(&id) {
                self.retexted.push(id);
            }
        }
    }

    /// Settles the leaves whose text changed: one that measures the same
    /// at every width its memo holds keeps its box (the memo stays); any
    /// other is touched, its memo cleared. With the store reconciled whole,
    /// every one is cleared.
    fn settle_texts(&mut self, measure: &mut Measure<'_>) {
        for k in 0..self.retexted.len() {
            let id = self.retexted[k];
            let n = &self.nodes[id as usize];
            if n.dead {
                continue;
            }
            let memo = n.memo.get();
            let same = !self.structure
                && memo[0].0 != EMPTY
                && n.text.as_ref().is_some_and(|(t, run)| {
                    memo.iter().filter(|m| m.0 != EMPTY).all(|&(key, w, h, b)| {
                        let (nw, nh, nb) = measure(id, t, run, Avail::of(key));
                        nw == w && nh == h && nb.to_bits() == b.to_bits()
                    })
                });
            if !same {
                self.nodes[id as usize].memo.set(NO_MEMO);
                self.touch(id, false);
            }
        }
        self.retexted.clear();
    }

    fn touch(&mut self, id: Id, style: bool) {
        self.dirty = true;
        self.mark(id, if style { 0 } else { REMEASURE });
        if self.structure {
            return;
        }
        match self.touched.iter_mut().find(|(t, _)| *t == id) {
            Some((_, s)) => *s |= style,
            None => self.touched.push((id, style)),
        }
    }

    /// Takes `id` out of its parent's children: it and its subtree are no
    /// longer laid out.
    pub fn detach(&mut self, id: Id) {
        let p = self.nodes[id as usize].parent;
        if p != NONE {
            self.mark(p, KIDS);
            self.nodes[p as usize].children.retain(|&c| c != id);
            self.nodes[id as usize].parent = NONE;
            self.dirty = true;
            self.structure = true;
        }
    }

    /// Releases `id` (never the root 0) back into the free list for reuse.
    /// Callers must already have released or detached its descendants.
    pub fn release(&mut self, id: Id) {
        if id == 0 || self.nodes[id as usize].dead {
            return;
        }
        self.detach(id);
        let kids = std::mem::take(&mut self.nodes[id as usize].children);
        for c in kids {
            if self.nodes[c as usize].parent == id {
                self.nodes[c as usize].parent = NONE;
            }
        }
        let n = &mut self.nodes[id as usize];
        n.dead = true;
        n.slot = DETACHED;
        n.text = None;
        n.measure = None;
        n.memo.set(NO_MEMO);
        n.style = CompactStyle::default();
        n.space = crate::record::Spacing::default();
        n.orbit = None;
        n.container = false;
        self.free.push(id);
        self.dirty = true;
        self.structure = true;
    }

    /// Puts `id` under `parent`, before its child `before` (or last when
    /// `before` is none or not its child); a node elsewhere moves. A node
    /// already there changes nothing.
    pub fn attach(&mut self, id: Id, parent: Id, before: Option<Id>) {
        if self.nodes[id as usize].parent == parent {
            let kids = &self.nodes[parent as usize].children;
            let next = before
                .and_then(|b| kids.iter().position(|&c| c == b))
                .map_or(NONE, |at| kids[at]);
            let after = kids
                .iter()
                .position(|&c| c == id)
                .and_then(|at| kids.get(at + 1).copied())
                .unwrap_or(NONE);
            if after == next {
                return;
            }
        }
        self.detach(id);
        let kids = &mut self.nodes[parent as usize].children;
        let at = before
            .and_then(|b| kids.iter().position(|&c| c == b))
            .unwrap_or(kids.len());
        kids.insert(at, id);
        self.nodes[id as usize].parent = parent;
        self.mark(parent, KIDS);
        self.mark(id, 0);
        self.dirty = true;
        self.structure = true;
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Whether every element has its box: none came or went since the
    /// last layout, so each one's slot in the store is its own.
    pub fn settled(&self) -> bool {
        !self.structure
    }

    /// Whether the last layout that reached `id` gave it a box
    /// ([`Arena::box_of`]).
    pub fn placed(&self, id: Id) -> bool {
        self.nodes[id as usize].slot != DETACHED
    }

    /// Lays out what changed, in a `width` by `height` viewport. Answers
    /// whether anything was laid out; a clean arena returns at once.
    pub fn layout(&mut self, width: f32, height: f32, measure: &mut Measure<'_>) -> bool {
        // A new viewport is a change of the root's style, whatever else
        // changed or did not.
        let size = Size {
            width: taffy::Dimension::length(width),
            height: taffy::Dimension::length(height),
        };
        if taffy::CoreStyle::size(&self.nodes[0].style) != size {
            self.nodes[0].style.set_size(size);
            self.touch(0, true);
        }
        if !self.dirty {
            return false;
        }
        self.settle_texts(measure);
        if !self.structure && self.touched.is_empty() {
            // Only texts that kept their size changed: nothing moves.
            self.dirty = false;
            return false;
        }
        if self.structure {
            self.reconcile();
        } else {
            // The same elements: patch the ones that changed, clearing
            // their ancestors' caches, with no walk and no clone of the
            // others' styles.
            for k in 0..self.touched.len() {
                let (id, style) = self.touched[k];
                let nodes = &self.nodes;
                let slot = nodes[id as usize].slot;
                // A node out of the tree has nothing in the store to patch.
                if slot == DETACHED {
                    continue;
                }
                let parent = |i: Id| {
                    let p = nodes[i as usize].parent;
                    (p != NONE).then_some(p)
                };
                let up = std::iter::successors(parent(id), |&p| parent(p))
                    .map(|p| nodes[p as usize].slot);
                if style {
                    self.store
                        .set_style_and_mark_ancestors(slot, spaced(nodes, id), up);
                } else {
                    self.store.mark_dirty_and_ancestors(slot, up);
                }
            }
            self.touched.clear();
        }
        let nodes = &self.nodes;
        self.store.compute_layout(
            self.root_slot,
            Size {
                width: AvailableSpace::Definite(width),
                height: AvailableSpace::Definite(height),
            },
            |input: LayoutInput, ctx: Option<usize>, style: &CompactStyle| {
                // Every leaf gets its own size, padding and limits from its
                // style; a text leaf's content is its measured run.
                let text = ctx.and_then(|i| nodes[i].text.as_ref().map(|t| (i, t)));
                let mut first_base: Option<f32> = None;
                let mut out = taffy::compute_leaf_layout(
                    input,
                    style,
                    rune_taffy::calc::resolve,
                    |known, avail| {
                        let Some((i, (text, run))) = text else {
                            return Size::ZERO;
                        };
                        // CSS intrinsic sizes: min-content is the widest
                        // piece that cannot break, max-content the text
                        // broken only where it says.
                        // Columns (`writing-vertical-rl`) break at the height
                        // they may take: their intrinsic heights are the
                        // shortest and the longest column.
                        let avail = match (known.width, avail.width) {
                            _ if run.vertical => match (known.height, avail.height) {
                                (Some(h), _) | (None, AvailableSpace::Definite(h)) => {
                                    Avail::Width(h)
                                }
                                (None, AvailableSpace::MinContent) => Avail::Min,
                                (None, AvailableSpace::MaxContent) => Avail::Max,
                            },
                            (Some(w), _) | (None, AvailableSpace::Definite(w)) => {
                                let max_h = if run.fit_min > 0.0 {
                                    known.height.or(match avail.height {
                                        AvailableSpace::Definite(h) if h > 0.0 => Some(h),
                                        _ => None,
                                    })
                                } else {
                                    None
                                };
                                match max_h {
                                    Some(h) if h > 0.0 => Avail::Box(w, h),
                                    _ => Avail::Width(w),
                                }
                            }
                            (None, AvailableSpace::MinContent) => Avail::Min,
                            (None, AvailableSpace::MaxContent) => Avail::Max,
                        };
                        let n = &nodes[i];
                        let key = avail.key();
                        let mut memo = n.memo.get();
                        let (w, h, base) = match memo.iter().position(|m| m.0 == key) {
                            Some(pos) => {
                                let entry = memo[pos];
                                if pos > 0 {
                                    memo.copy_within(0..pos, 1);
                                    memo[0] = entry;
                                    n.memo.set(memo);
                                }
                                (entry.1, entry.2, entry.3)
                            }
                            None => {
                                let (w, h, base) = measure(i as Id, text, run, avail);
                                memo.copy_within(0..MEMO_SLOTS - 1, 1);
                                memo[0] = (key, w, h, base);
                                n.memo.set(memo);
                                (w, h, base)
                            }
                        };
                        if !run.vertical && base.is_finite() {
                            first_base = Some(base);
                        }
                        // A one-line field's text is no wider than it may be.
                        let w = match (run.field, avail) {
                            (false, _) | (true, Avail::Max) => w,
                            (true, Avail::Min) => 0.0,
                            (true, Avail::Width(a)) | (true, Avail::Box(a, _)) => w.min(a),
                        };
                        Size {
                            width: known.width.unwrap_or(w),
                            height: known.height.unwrap_or(h),
                        }
                    },
                );
                if let Some(base) = first_base {
                    let b = taffy::CoreStyle::border(style);
                    let p = taffy::CoreStyle::padding(style);
                    let top = b
                        .top
                        .resolve_or_zero(input.parent_size.width, rune_taffy::calc::resolve)
                        + p.top
                            .resolve_or_zero(input.parent_size.width, rune_taffy::calc::resolve);
                    out.baselines = taffy::Baselines {
                        first: Some(top + base),
                        last: Some(top + base),
                    };
                }
                out
            },
        );
        self.dirty = false;
        self.rev += 1;
        true
    }

    /// Reconciles the elements into the store (an element came, went or
    /// moved): the marked paths synced, every other subtree kept.
    fn reconcile(&mut self) {
        self.commits += 1;
        let commit = self.commits;
        self.store.begin_commit();
        let (slot, _) = sync(&mut self.store, &mut self.nodes, 0, commit, false);
        self.root_slot = slot;
        // A node the walk did not reach (taken out, released) has no slot
        // once the store compacts: it is marked detached, not left pointing
        // at a slot that may be another node's or past the end.
        for n in &mut self.nodes {
            if n.reached != commit {
                n.slot = DETACHED;
            }
        }
        // Slots move only when the store compacts.
        let nodes = &mut self.nodes;
        self.store
            .end_commit(&mut self.root_slot, |idx, s| nodes[idx as usize].slot = s);
        self.structure = false;
        self.touched.clear();
    }

    /// Resolved physical margins, left/top/right/bottom, for overflow extents.
    pub fn margin_of(&self, id: Id, width: f32) -> [f32; 4] {
        let m = taffy::CoreStyle::margin(&self.nodes[id as usize].style);
        [m.left, m.top, m.right, m.bottom].map(|v| {
            v.resolve_to_option(width, rune_taffy::calc::resolve)
                .unwrap_or(0.0)
        })
    }

    /// An element's box, relative to its parent's.
    /// A node out of the tree (taken out or released) has an empty box.
    pub fn box_of(&self, id: Id) -> BoxLayout {
        let mut b = match self.nodes[id as usize].slot {
            DETACHED => return BoxLayout::default(),
            slot => self.store.box_layout(slot),
        };
        let p = self.nodes[id as usize].parent;
        if let Some(&Node {
            orbit: Some([from, step, gap]),
            slot,
            ref children,
            ..
        }) = self.nodes.get(p as usize)
            && slot != DETACHED
        {
            // Its seat: the shown children before it, from `from` by
            // `step`, the hub's inscribed circle plus the gap plus its own.
            let i = children
                .iter()
                .take_while(|&&c| c != id)
                .filter(|&&c| self.shown(c))
                .count();
            let hub = self.store.box_layout(slot);
            let r = hub.w.min(hub.h) / 2.0 + gap + b.w.min(b.h) / 2.0;
            let a = (from + step * i as f32).to_radians();
            b.x = hub.w / 2.0 + r * og_core::math::cos(a) - b.w / 2.0;
            b.y = hub.h / 2.0 - r * og_core::math::sin(a) - b.h / 2.0;
        }
        b
    }

    /// Whether `id`'s children run past the end of its content box, as a
    /// scroller at offset 0 has more below.
    pub fn runs_past_end(&self, id: Id) -> bool {
        let b = self.box_of(id);
        let end = b.h - b.inset[3];
        self.nodes[id as usize].children.iter().any(|&c| {
            let k = self.box_of(c);
            k.h > 0.0 && k.y + k.h > end + 0.5
        })
    }
}

/// The slot of a node the last reconcile did not reach.
const DETACHED: SlotId = SlotId(u32::MAX);

/// `i`'s style with the margin its parent's `space-*` gives it (every child
/// but the last, on a side its own margin leaves at 0) and `@container`
/// inline-size/layout containment when `n.container` is set.
fn spaced(nodes: &[Node], i: Id) -> CompactStyle {
    let n = &nodes[i as usize];
    let p_space = nodes
        .get(n.parent as usize)
        .filter(|p| p.space != crate::record::Spacing::default() && p.children.last() != Some(&i))
        .map(|p| p.space);
    if p_space.is_none() && !n.container {
        return n.style.clone();
    }
    let mut s = taffy::Style::from(&n.style);
    if let Some(space) = p_space {
        let zero = taffy::LengthPercentageAuto::length(0.0);
        let m = &mut s.margin;
        if let Some((v, left)) = space.x {
            let side = if left { &mut m.left } else { &mut m.right };
            if *side == zero {
                *side = v;
            }
        }
        if let Some((v, top)) = space.y {
            let side = if top { &mut m.top } else { &mut m.bottom };
            if *side == zero {
                *side = v;
            }
        }
    }
    if n.container {
        s.contain = s.contain.union(taffy::Contain::LAYOUT);
        if s.min_size.width.is_auto() {
            s.min_size.width = taffy::LengthPercentageAuto::length(0.0);
        }
    }
    CompactStyle::from(&s)
}

/// Reconciles `i`'s subtree into the store, post-order; its slot and
/// whether anything in it changed. A subtree nothing in which changed
/// ([`Node::walk`]), whose own style its parent's change of children
/// leaves (`resync` false), keeps its slots ([`keep`]).
fn sync(
    store: &mut LayoutStore,
    nodes: &mut [Node],
    i: Id,
    commit: u64,
    resync: bool,
) -> (SlotId, bool) {
    let n = &nodes[i as usize];
    if n.walk == 0 && !resync && n.slot != DETACHED && store.can_reuse(n.key, n.slot) {
        let slot = n.slot;
        keep(store, nodes, i, commit);
        return (slot, false);
    }
    let kids = n.walk & KIDS != 0;
    let mark = store.begin_children();
    let mut children_dirty = false;
    for k in 0..nodes[i as usize].children.len() {
        let c = nodes[i as usize].children[k];
        let (s, d) = sync(store, nodes, c, commit, kids);
        store.push_child(s);
        children_dirty |= d;
    }
    let n = &nodes[i as usize];
    let (slot, dirty) = store.sync_node(
        n.key,
        i,
        spaced(nodes, i),
        n.measure,
        n.walk & REMEASURE != 0,
        mark,
        children_dirty,
    );
    let n = &mut nodes[i as usize];
    n.slot = slot;
    n.walk = 0;
    n.reached = commit;
    (slot, dirty)
}

/// Keeps `i`'s unchanged subtree in the store as the last reconcile left
/// it: each slot claimed again with its children, its layout cache warm.
fn keep(store: &mut LayoutStore, nodes: &mut [Node], i: Id, commit: u64) {
    store.reuse_slot(nodes[i as usize].slot, i);
    nodes[i as usize].reached = commit;
    for k in 0..nodes[i as usize].children.len() {
        let c = nodes[i as usize].children[k];
        keep(store, nodes, c, commit);
    }
}
