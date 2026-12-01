//! Resolved class/style record caching, interaction state tracking, and
//! `data-*` context refreshes.

use super::*;

/// The states input and the accessibility props set on op nodes, which
/// their classes may read: NSH's core sets `selected:`, `checked:`,
/// `indeterminate:`, `aria-expanded:`, `aria-pressed:`, `aria-busy:` and
/// `aria-invalid:` from a view's `accessibilityState`, as ours does from
/// the props of the same names.
pub(in crate::tree) const INTERACTION: [u16; 13] = [
    PRESSED,
    HOVERED,
    FOCUSED,
    DISABLED,
    FOCUS_WITHIN,
    FOCUS_VISIBLE,
    SELECTED,
    CHECKED,
    INDETERMINATE,
    EXPANDED,
    ARIA_PRESSED,
    BUSY,
    INVALID,
];

/// The states a group's descendants read (`group-hover:`,
/// `group-checked:`): all of [`INTERACTION`].
pub(in crate::tree) const GROUP_STATES: u16 = {
    let mut all = 0;
    let mut i = 0;
    while i < INTERACTION.len() {
        all |= INTERACTION[i];
        i += 1;
    }
    all
};

/// Cached interaction-state and presence metadata for a class string alone
/// (`style == ""`). Inline declarations carry no Tailwind variants, so every
/// `(class, style)` entry reuses its class string's metadata without
/// re-probing all interaction states or presence variants.
#[derive(Clone, Copy, Default)]
struct ClassMeta {
    tracked: u16,
    has_starting: bool,
    has_exit: bool,
}

/// How many unreferenced inline-styled entries may remain cached before
/// orphaned ones are evicted and their slot ids recycled.
const INLINE_ORPHAN_CAP: usize = 64;

/// How many unreferenced `data-*` / `@container` context strings may remain
/// cached before orphaned ones are evicted and their slot ids recycled.
const DATA_ORPHAN_CAP: usize = 128;

/// The records of the class and style pairs the op nodes use, each
/// resolved once; an entry's key is `class\0style`. `presence` holds an
/// entry's `starting:` and `exit:` records where they differ from its own.
#[derive(Default)]
pub struct Classes {
    index: FxHashMap<Box<str>, u32>,
    keys: Vec<Box<str>>,
    pub(super) records: Vec<Record>,
    presence: Vec<[Option<Box<Record>>; 2]>,
    /// Each entry's interaction states its record reads, and its records
    /// under the ones it reads, made the first time they are met.
    tracked: Vec<u16>,
    /// Live `El::class` references to each entry; inline-styled entries
    /// whose count drops to 0 are recycled once `orphan_styled` grows past
    /// [`INLINE_ORPHAN_CAP`].
    refs: Vec<u32>,
    free: Vec<u32>,
    orphan_styled: Vec<u32>,
    class_meta: FxHashMap<Box<str>, ClassMeta>,
    stated: FxHashMap<(u32, u16, u32), Record>,
    /// The data contexts met, by id less one (0: none), reference-counted
    /// and bounded via [`DATA_ORPHAN_CAP`].
    datas: Vec<Box<str>>,
    data_index: FxHashMap<Box<str>, u32>,
    data_refs: Vec<u32>,
    data_free: Vec<u32>,
    orphan_datas: Vec<u32>,
    buf: String,
    resolve: Option<Resolve>,
}

/// The interaction states an entry's record reads: each one that changes
/// it alone, or all of them when only a combination (`hover:focus:`)
/// does.
fn tracks(resolve: Option<&Resolve>, c: &str, s: &str, base: &Record) -> u16 {
    let Some(f) = resolve else {
        return 0;
    };
    let mut t = 0;
    for bit in INTERACTION {
        if f(c, s, bit, "") != *base {
            t |= bit;
        }
    }
    let all = INTERACTION.iter().fold(0, |a, b| a | b);
    if t != all && f(c, s, all, "") != f(c, s, t, "") {
        t = all;
    }
    t
}

/// An entry's record, and its `starting:` and `exit:` ones where they
/// differ from it, using `meta` to skip probing absent presence variants.
fn resolved_with(
    resolve: Option<&Resolve>,
    c: &str,
    s: &str,
    meta: ClassMeta,
) -> (Record, [Option<Box<Record>>; 2]) {
    let Some(f) = resolve else {
        return (Record::default(), [None, None]);
    };
    let base = f(c, s, 0, "");
    let starting = meta
        .has_starting
        .then(|| Box::new(f(c, s, STARTING, "")))
        .filter(|r| **r != base);
    let exit = meta
        .has_exit
        .then(|| Box::new(f(c, s, EXIT, "")))
        .filter(|r| **r != base);
    (base, [starting, exit])
}

/// Whether `skin` paints a surface: a fill, a gradient or drawn art that
/// covers at least half of what is behind it. A scrim or a tint thinner
/// than that leaves the ground what it was.
fn covers(skin: &crate::record::Skin) -> bool {
    const HALF: f32 = 0.5;
    skin.fill[3] >= HALF
        || skin.image.texture != 0
        || skin.gradient.as_ref().is_some_and(|g| {
            g.stops[..usize::from(g.count)]
                .iter()
                .all(|s| s.1[3] >= HALF)
        })
}

/// Whether `record` lays its box across its parent's (`absolute inset-0`).
fn fills_parent(record: &Record) -> bool {
    let s = taffy::Style::from(&record.layout);
    let zero = |v: taffy::LengthPercentageAuto| {
        let raw = v.into_raw();
        !v.is_auto() && !raw.has_calc() && raw.value() == 0.0
    };
    s.position == taffy::Position::Absolute
        && [s.inset.top, s.inset.right, s.inset.bottom, s.inset.left]
            .into_iter()
            .all(zero)
}

impl Classes {
    /// Theme colour role `role` as `text-<role>` resolves it, in the
    /// page's scheme or the other one; transparent without a resolver.
    pub(in crate::tree) fn tone(&self, role: &str, other: bool) -> Rgba {
        let Some(f) = &self.resolve else {
            return [0.0; 4];
        };
        let state = if other {
            crate::classes::OTHER_SCHEME
        } else {
            0
        };
        f(&format!("text-{role}"), "", state, "").skin.ink
    }

    /// The interaction states entry `i` reads.
    pub(in crate::tree) fn tracked(&self, i: u32) -> u16 {
        self.tracked.get(i as usize).copied().unwrap_or(0)
    }

    /// Entry `i`'s record under interaction states `states` and data
    /// context `data`.
    pub(in crate::tree) fn record(&mut self, i: u32, states: u16, data: u32) -> &Record {
        let st = states & (self.tracked(i) | crate::classes::OTHER_SCHEME);
        if st == 0 && data == 0 {
            return &self.records[i as usize];
        }
        let resolve = self.resolve.as_ref();
        let key = &self.keys[i as usize];
        let d = data.checked_sub(1).map_or("", |d| &*self.datas[d as usize]);
        self.stated.entry((i, st, data)).or_insert_with(|| {
            let (c, s) = Self::split(key);
            resolve.map_or_else(Record::default, |f| f(c, s, st, d))
        })
    }

    /// The id of data context `data` (0 for none), interned and recycled via
    /// reference counting so dynamic `data-*` / `@container` keys never leak.
    pub(in crate::tree) fn data_id(&mut self, data: &str) -> u32 {
        if data.is_empty() {
            return 0;
        }
        if let Some(&i) = self.data_index.get(data) {
            return i;
        }
        let boxed: Box<str> = data.into();
        if let Some(id) = self.data_free.pop() {
            let slot = (id - 1) as usize;
            self.datas[slot] = boxed.clone();
            self.data_refs[slot] = 0;
            self.data_index.insert(boxed, id);
            id
        } else {
            self.datas.push(boxed.clone());
            self.data_refs.push(0);
            let id = self.datas.len() as u32;
            self.data_index.insert(boxed, id);
            id
        }
    }

    pub(in crate::tree) fn acquire_data(&mut self, id: u32) {
        if let Some(slot) = id.checked_sub(1)
            && let Some(r) = self.data_refs.get_mut(slot as usize)
        {
            *r = r.saturating_add(1);
        }
    }

    pub(in crate::tree) fn release_data(&mut self, id: u32) {
        let Some(slot) = id.checked_sub(1) else {
            return;
        };
        let Some(r) = self.data_refs.get_mut(slot as usize) else {
            return;
        };
        *r = r.saturating_sub(1);
        if *r == 0 && !self.datas[slot as usize].is_empty() {
            self.orphan_datas.push(id);
            if self.orphan_datas.len() > DATA_ORPHAN_CAP {
                self.evict_orphan_datas();
            }
        }
    }

    fn evict_orphan_datas(&mut self) {
        let keep = DATA_ORPHAN_CAP / 2;
        let drain_end = self.orphan_datas.len().saturating_sub(keep);
        let mut evicted: Vec<u32> = Vec::new();
        for id in self.orphan_datas.drain(..drain_end) {
            let slot = (id - 1) as usize;
            if self.data_refs[slot] == 0 && !self.datas[slot].is_empty() {
                let key = std::mem::take(&mut self.datas[slot]);
                self.data_index.remove(&key);
                self.data_free.push(id);
                evicted.push(id);
            }
        }
        if !evicted.is_empty() {
            self.stated.retain(|&(_, _, d), _| !evicted.contains(&d));
        }
    }

    /// The groups entry `i`'s classes make it (`group`: `""`,
    /// `group/name`: `name`).
    pub(in crate::tree) fn groups(&self, i: u32) -> impl Iterator<Item = &str> {
        self.records[i as usize].groups.iter().map(String::as_str)
    }

    /// The container names entry `i`'s classes define (`@container`: `""`,
    /// `@container/name`: `name`).
    pub(in crate::tree) fn containers(&self, i: u32) -> impl Iterator<Item = &str> {
        self.records[i as usize]
            .containers
            .iter()
            .map(String::as_str)
    }

    /// Whether entry `i` declares `@container` or `@container/<name>`.
    pub(in crate::tree) fn has_container(&self, i: u32) -> bool {
        self.containers(i).next().is_some()
    }

    /// Entry `i`'s `starting:` (0) or `exit:` (1) record.
    pub(in crate::tree) fn presence(&self, i: u32, k: usize) -> Option<&Record> {
        self.presence[i as usize][k].as_deref()
    }

    fn split(key: &str) -> (&str, &str) {
        key.split_once('\0').unwrap_or((key, ""))
    }

    pub(in crate::tree) fn declarations(&self, i: u32) -> (&str, &str) {
        Self::split(&self.keys[i as usize])
    }

    pub(in crate::tree) fn acquire(&mut self, i: u32) {
        if let Some(r) = self.refs.get_mut(i as usize) {
            *r = r.saturating_add(1);
        }
    }

    pub(in crate::tree) fn release(&mut self, i: u32) {
        let Some(r) = self.refs.get_mut(i as usize) else {
            return;
        };
        *r = r.saturating_sub(1);
        if *r == 0
            && !self.keys[i as usize].is_empty()
            && !Self::split(&self.keys[i as usize]).1.is_empty()
        {
            self.orphan_styled.push(i);
            if self.orphan_styled.len() > INLINE_ORPHAN_CAP {
                self.evict_orphans();
            }
        }
    }

    fn evict_orphans(&mut self) {
        let keep = INLINE_ORPHAN_CAP / 2;
        let drain_end = self.orphan_styled.len().saturating_sub(keep);
        let mut evicted: Vec<u32> = Vec::new();
        for idx in self.orphan_styled.drain(..drain_end) {
            let slot = idx as usize;
            if self.refs[slot] == 0
                && !self.keys[slot].is_empty()
                && !Self::split(&self.keys[slot]).1.is_empty()
            {
                let key = std::mem::take(&mut self.keys[slot]);
                self.index.remove(&key);
                self.presence[slot] = [None, None];
                self.tracked[slot] = 0;
                self.free.push(idx);
                evicted.push(idx);
            }
        }
        if !evicted.is_empty() {
            self.stated.retain(|&(i, _, _), _| !evicted.contains(&i));
        }
    }

    fn class_meta(&mut self, c: &str) -> ClassMeta {
        if let Some(&m) = self.class_meta.get(c) {
            return m;
        }
        let Some(f) = self.resolve.as_ref() else {
            return ClassMeta::default();
        };
        let base = f(c, "", 0, "");
        let meta = ClassMeta {
            tracked: tracks(Some(f), c, "", &base),
            has_starting: f(c, "", STARTING, "") != base,
            has_exit: f(c, "", EXIT, "") != base,
        };
        self.class_meta.insert(c.into(), meta);
        meta
    }

    pub(super) fn get(&mut self, class: &str, style: &str) -> u32 {
        self.buf.clear();
        self.buf.push_str(class);
        self.buf.push('\0');
        self.buf.push_str(style);
        self.lookup()
    }

    /// Entry `old` with its class (true) or its style replaced.
    pub(super) fn with(&mut self, old: u32, class: bool, text: &str) -> u32 {
        let (c, s) = self
            .keys
            .get(old as usize)
            .map_or(("", ""), |k| Self::split(k));
        self.buf.clear();
        self.buf.push_str(if class { text } else { c });
        self.buf.push('\0');
        self.buf.push_str(if class { s } else { text });
        self.lookup()
    }

    /// The entry of the key in `buf`, resolved the first time it is seen.
    fn lookup(&mut self) -> u32 {
        if let Some(&i) = self.index.get(self.buf.as_str()) {
            return i;
        }
        let key: Box<str> = self.buf.as_str().into();
        let (c, s) = Self::split(&key);
        let (record, presence, tracked) = if s.is_empty() {
            if let Some(f) = self.resolve.as_ref() {
                let base = f(c, "", 0, "");
                let starting = Some(Box::new(f(c, "", STARTING, ""))).filter(|r| **r != base);
                let exit = Some(Box::new(f(c, "", EXIT, ""))).filter(|r| **r != base);
                let tr = match self.class_meta.get(c) {
                    Some(&m) => m.tracked,
                    None => {
                        let tr = tracks(Some(f), c, "", &base);
                        self.class_meta.insert(
                            c.into(),
                            ClassMeta {
                                tracked: tr,
                                has_starting: starting.is_some(),
                                has_exit: exit.is_some(),
                            },
                        );
                        tr
                    }
                };
                (base, [starting, exit], tr)
            } else {
                (Record::default(), [None, None], 0)
            }
        } else {
            let meta = self.class_meta(c);
            let (record, presence) = resolved_with(self.resolve.as_ref(), c, s, meta);
            (record, presence, meta.tracked)
        };
        if let Some(i) = self.free.pop() {
            let slot = i as usize;
            self.records[slot] = record;
            self.presence[slot] = presence;
            self.tracked[slot] = tracked;
            self.refs[slot] = 0;
            self.keys[slot] = key.clone();
            self.index.insert(key, i);
            i
        } else {
            let i = self.keys.len() as u32;
            self.records.push(record);
            self.presence.push(presence);
            self.tracked.push(tracked);
            self.refs.push(0);
            self.keys.push(key.clone());
            self.index.insert(key, i);
            i
        }
    }

    pub(super) fn reresolve(&mut self) {
        self.stated.clear();
        self.class_meta.clear();
        for i in 0..self.keys.len() {
            if self.keys[i].is_empty() {
                continue;
            }
            let key = self.keys[i].clone();
            let (c, s) = Self::split(&key);
            let meta = self.class_meta(c);
            (self.records[i], self.presence[i]) = resolved_with(self.resolve.as_ref(), c, s, meta);
            self.tracked[i] = meta.tracked;
        }
    }
}

impl Tree {
    /// Gives op nodes' classes and styles their records (head 1's
    /// Tailwind), and resolves the ones in use again: a scheme or pack
    /// change calls it too.
    pub fn set_resolver(&mut self, resolve: Resolve) {
        let mut shadow = resolve("bg-bg", "", 0, "").skin.fill;
        shadow[3] *= 0.45;
        let fg = resolve("text-fg bg-focus", "", 0, "");
        self.cursor_colors = [shadow, fg.skin.ink, fg.skin.fill];
        self.page_dark = fg.dark;
        // The root passes down the theme's body text in its ink, as the
        // page's body does.
        let mut root = resolve("text-fg text-body font-body", "", 0, "");
        root.text.set = 0;
        self.root = Inherit {
            size: root.font_size,
            ink: root.skin.ink,
            text: root.text,
            opacity: 1.0,
            ..self.root
        };
        self.classes.resolve = Some(resolve);
        self.tone_colors.borrow_mut().clear();
        // Which nodes are in the other scheme is relative to the page's.
        for e in 0..self.els.len() as u32 {
            self.els[e as usize].other = self.other_scheme(e);
        }
        self.restyle_all();
        for e in 0..self.els.len() as u32 {
            let el = &self.els[e as usize];
            if !el.dead && el.parent == NONE {
                self.reapply(e);
            }
        }
        self.paint = true;
    }

    /// Whether it holds any op node.
    pub fn has_ops(&self) -> bool {
        self.by_js.iter().any(|&e| e != NONE)
    }

    /// Every op node takes its class entry's record again.
    pub fn restyle_all(&mut self) {
        self.classes.reresolve();
        for e in 0..self.els.len() as u32 {
            let el = &self.els[e as usize];
            if el.js != NONE && !el.dead {
                self.restyle(e);
            }
        }
    }

    /// Whether element `e` is drawn in the other scheme than the page's:
    /// the nearest `scheme-*` of it and its ancestors names that one.
    pub(super) fn other_scheme(&self, e: u32) -> bool {
        let mut at = e;
        while at != NONE {
            let el = &self.els[at as usize];
            if let Some(dark) = el.record.scheme {
                return dark != self.page_dark;
            }
            at = el.parent;
        }
        false
    }

    /// Whether the ground element `e` stands on is in the other scheme
    /// than the page's. The ground is the nearest surface under `e`: an
    /// ancestor that paints one ([`covers`]) or names a scheme (`scheme-*`,
    /// a screen over its key art), or a backdrop, an earlier sibling of
    /// `e` or of an ancestor laid across their parent (`absolute inset-0`)
    /// that paints one. It is in the scheme it is drawn in. With none up
    /// to the root, `e` stands bare over the scene, which no scheme
    /// lightens: the dark one, in a light page too.
    fn ground_other(&self, e: u32) -> bool {
        let mut child = e;
        let mut at = self.els[e as usize].parent;
        while at != NONE {
            let el = &self.els[at as usize];
            if el.record.scheme.is_some() || covers(&el.record.skin) {
                return el.other;
            }
            let backdrop = el
                .children
                .iter()
                .take_while(|&&s| s != child)
                .map(|&s| &self.els[s as usize])
                .find(|s| !s.dead && covers(&s.record.skin) && fills_parent(&s.record));
            if let Some(backdrop) = backdrop {
                return backdrop.other;
            }
            child = at;
            at = el.parent;
        }
        !self.page_dark
    }

    pub(in crate::tree) fn restyle(&mut self, e: u32) {
        let class = self.els[e as usize].class;
        let mut states = self.input.per(e).map_or(0, |p| p.states);
        if self.els[e as usize].other {
            states |= crate::classes::OTHER_SCHEME;
        }
        let data = self.els[e as usize].data;
        let mut record = self.classes.record(class, states, data).clone();
        // The focus ring every control shows while the keyboard or a pad
        // has it, as a browser's `:focus-visible { outline: auto }` does:
        // the pack's `Focus.ring`, unless the element's own classes style
        // its focus (they read `focus-visible:`) or draw an outline.
        // (An entry that reads a combination of states tracks them all, so
        // whether focus-visible changes its record is asked directly.)
        // The ring lies outside the control, on what the control stands on,
        // so its colour is the focus colour of that ground
        // ([`Tree::ground_other`]).
        if states & FOCUS_VISIBLE != 0
            && record.skin.outline.width == 0.0
            && *self.classes.record(class, states & !FOCUS_VISIBLE, data) == record
        {
            let ring = self.classes.get("@Focus.ring", "");
            let ground = if self.ground_other(e) {
                crate::classes::OTHER_SCHEME
            } else {
                0
            };
            record.skin.outline = self.classes.record(ring, ground, 0).skin.outline;
        }
        if let Some(w) = self.els[e as usize].image.as_ref().and_then(|im| im.wipe) {
            record.skin.image.wipe = w;
        }
        // The press every control that answers one shows, as a game's
        // buttons squash under a finger: the pack's `Press.feedback`, its
        // pose under `active:` laid over the element's own transform and
        // its transform's curve kept up and down (in on its `active:`
        // curve, back on its spring), unless the element's own classes
        // move it under a press. A disabled control and a press catcher
        // (a screen's "tap to start") stay still.
        let mut squash = false;
        if self.presses(e) {
            let own_press = |c: &mut Classes, s: u16| c.record(class, s, data).skin.transform;
            let own = own_press(&mut self.classes, states | PRESSED)
                != own_press(&mut self.classes, states & !PRESSED);
            let press = self.classes.get("@Press.feedback", "");
            let p = self
                .classes
                .record(press, states | PRESSED, 0)
                .skin
                .transform;
            squash = own || !p.is_identity();
            if !own && states & DISABLED == 0 && !self.catcher(e) {
                let p = self.classes.record(press, states & PRESSED, 0).clone();
                if p.motion.props & crate::motion::TRANSFORM != 0 {
                    record.motion.transform = Some((p.motion.ease, p.motion.duration));
                }
                let t = &mut record.skin.transform;
                let s = p.skin.transform.scale;
                t.scale = [t.scale[0] * s[0], t.scale[1] * s[1]];
                t.translate = [
                    t.translate[0] + p.skin.transform.translate[0],
                    t.translate[1] + p.skin.transform.translate[1],
                ];
            }
        }
        self.els[e as usize].squash = squash;
        let record = &record;
        if self.els[e as usize].record != *record {
            // The new record's transition runs the change; a node not
            // drawn since it was made or inserted enters again with it.
            let old = std::mem::replace(&mut self.els[e as usize].record, record.clone());
            if old.scheme != self.els[e as usize].record.scheme {
                self.mark_data_subtree(e);
            }
            // Dynamic `position: fixed` toggling reparents the arena node
            // between viewport root `0` and its logical parent while keeping
            // logical `parent` intact for events and style inheritance.
            if old.fixed != self.els[e as usize].record.fixed {
                let node = self.els[e as usize].node;
                let logical_parent = self.els[e as usize].parent;
                if self.els[e as usize].record.fixed {
                    self.fixed_count = self.fixed_count.saturating_add(1);
                    if self.arena.parent(node).is_some() {
                        self.arena.attach(node, 0, None);
                        self.els[e as usize].arena_parent = NONE;
                        self.ordered = false;
                    }
                } else {
                    self.fixed_count = self.fixed_count.saturating_sub(1);
                    if logical_parent != NONE && self.arena.parent(node) == Some(0) {
                        let pnode = self.els[logical_parent as usize].node;
                        let before = self.arena_before(logical_parent, e);
                        self.arena.attach(node, pnode, before);
                        self.els[e as usize].arena_parent = logical_parent;
                        self.ordered = false;
                    }
                }
            }
            let el = &self.els[e as usize];
            match el.entering {
                Some(shown) => {
                    let from = self.classes.presence(el.class, 0).filter(|_| shown);
                    self.motion.enter(el.node, &el.record, from);
                }
                None => self.motion.restyle(el.node, &old, &el.record),
            }
            self.reapply(e);
            self.restyle_emitter(e);
            self.paint = true;
        }
    }

    /// Replaces `e`'s class entry with `new`, maintaining reference counts and
    /// `@container` membership.
    pub(super) fn swap_class(&mut self, e: u32, new: u32) {
        let old = self.els[e as usize].class;
        if new != old {
            let was_container = self.classes.has_container(old);
            let is_container = self.classes.has_container(new);
            self.classes.acquire(new);
            self.classes.release(old);
            self.els[e as usize].class = new;
            if is_container && !was_container {
                self.els[e as usize].container_w = -1.0;
                self.els[e as usize].container_h = -1.0;
                self.arena.set_container(self.els[e as usize].node, true);
                if !self.containers.contains(&e) {
                    self.containers.push(e);
                }
            } else if !is_container && was_container {
                self.els[e as usize].container_w = -1.0;
                self.els[e as usize].container_h = -1.0;
                self.arena.set_container(self.els[e as usize].node, false);
                self.containers.retain(|&c| c != e);
            }
        }
    }

    /// Whether op element `e` is a control a finger presses: it answers a
    /// press, or it is an action's touch button (`touchButton`).
    /// An `Input`'s class: the game's own, after `@Field.frame` (or
    /// `@Field.area` when it is multi-line) unless the game's names a pack
    /// slot of its own. Its slot draws its box and its states.
    pub(in crate::tree) fn field_class(&mut self, e: u32) {
        let p = &self.input.per[e as usize];
        let own = p
            .own_class
            .split_whitespace()
            .any(|c| crate::classes::is_pack_slot(c).is_some());
        let class = match (own, p.multiline) {
            (true, _) => p.own_class.to_string(),
            (false, false) => format!("@Field.frame {}", p.own_class),
            (false, true) => format!("@Field.area {}", p.own_class),
        };
        let old = self.els[e as usize].class;
        let new = self.classes.with(old, true, &class);
        self.swap_class(e, new);
        let slot = class
            .split_whitespace()
            .find_map(crate::classes::is_pack_slot);
        self.input.per[e as usize].slot = slot.unwrap_or("").into();
        self.mark_data_subtree(e);
        self.restyle(e);
    }

    pub(in crate::tree) fn presses(&self, e: u32) -> bool {
        self.els[e as usize].clickable
            || self
                .input
                .per(e)
                .is_some_and(|p| matches!(p.zone, Some((og_input::ZoneKind::Button, _))))
    }

    /// Whether any node or subtree needs its `data-*` / group / `@container`
    /// context refreshed.
    pub(in crate::tree) fn has_data_dirty(&self) -> bool {
        self.data_dirty || !self.data_dirty_nodes.is_empty() || !self.data_dirty_subtrees.is_empty()
    }

    /// Marks only `e` (not its descendants) for `refresh_data()`.
    pub(in crate::tree) fn mark_data_node(&mut self, e: u32) {
        if !self.data_dirty && !self.data_dirty_nodes.contains(&e) {
            self.data_dirty_nodes.push(e);
        }
    }

    /// Marks `e` and its logical subtree for `refresh_data()`.
    pub(in crate::tree) fn mark_data_subtree(&mut self, e: u32) {
        if !self.data_dirty && !self.data_dirty_subtrees.contains(&e) {
            self.data_dirty_subtrees.push(e);
        }
    }

    /// Marks `e` as dirty — expanding to its whole subtree if `e` defines a
    /// `group`, a `@container`, or a `scheme-*` that descendants inherit.
    pub(in crate::tree) fn mark_data_smart(&mut self, e: u32) {
        if self.data_dirty {
            return;
        }
        let el = &self.els[e as usize];
        let affects_descendants = !el.record.groups.is_empty()
            || !el.record.containers.is_empty()
            || el.record.scheme.is_some()
            || self.classes.has_container(el.class)
            || self.classes.groups(el.class).next().is_some()
            || self.classes.records[el.class as usize].scheme.is_some();
        if affects_descendants {
            self.mark_data_subtree(e);
        } else {
            self.mark_data_node(e);
        }
    }

    /// Works out op nodes' data contexts using O(N) top-down propagation on
    /// full refreshes and targeted dirty-subtree propagation otherwise.
    ///
    /// Emits:
    /// - tree-wide `density-<name>`
    /// - node's own `data-*` attrs
    /// - nearest ancestor groups' `{group}/@{states}` and `{group}/{attr}`
    /// - nearest ancestor `@container` content-box widths `{name}/#{w}` and
    ///   heights `{name}/h#{h}`, where named `@container/<name>` ALSO satisfies
    ///   unnamed `@sm:` queries (`/#{w}` and `/h#{h}`).
    pub(in crate::tree) fn refresh_data(&mut self) {
        if !self.has_data_dirty() {
            return;
        }
        let mut full = std::mem::take(&mut self.data_dirty);
        let subtrees = std::mem::take(&mut self.data_dirty_subtrees);
        let nodes = std::mem::take(&mut self.data_dirty_nodes);
        if subtrees.len() + nodes.len() > 32 {
            full = true;
        }
        let has_containers = !self.containers.is_empty();
        let mut buf = String::new();
        let mut ctx = AncestorCtx::default();

        if full {
            let n = self.els.len() as u32;
            for r in 0..n {
                if !self.els[r as usize].dead && self.els[r as usize].parent == NONE {
                    self.propagate_data_subtree(r, &mut ctx, has_containers, &mut buf);
                }
            }
            return;
        }

        // Targeted propagation for dirty subtrees, avoiding duplicate work when
        // both an ancestor and descendant were queued.
        let mut visited: Vec<u32> = Vec::new();
        let mut chain: Vec<u32> = Vec::new();
        for &r in &subtrees {
            if self.els.get(r as usize).is_none_or(|el| el.dead) {
                continue;
            }
            // Skip if an ancestor is also in `subtrees`.
            let mut anc = self.els[r as usize].parent;
            let mut covered = false;
            while anc != NONE {
                if subtrees.contains(&anc) {
                    covered = true;
                    break;
                }
                anc = self.els[anc as usize].parent;
            }
            if covered {
                continue;
            }
            self.fill_ancestor_ctx(
                self.els[r as usize].parent,
                has_containers,
                &mut ctx,
                &mut chain,
            );
            self.propagate_data_subtree_tracking(
                r,
                &mut ctx,
                has_containers,
                &mut buf,
                &mut visited,
            );
        }

        // Targeted single-node updates for non-group/non-container `data-*` edits.
        for &e in &nodes {
            if visited.contains(&e) || self.els.get(e as usize).is_none_or(|el| el.dead) {
                continue;
            }
            self.fill_ancestor_ctx(
                self.els[e as usize].parent,
                has_containers,
                &mut ctx,
                &mut chain,
            );
            self.apply_data_ctx(e, &ctx, &mut buf);
        }
    }

    fn fill_ancestor_ctx(
        &self,
        start: u32,
        has_containers: bool,
        ctx: &mut AncestorCtx,
        chain: &mut Vec<u32>,
    ) {
        ctx.clear();
        chain.clear();
        let mut p = start;
        while p != NONE {
            chain.push(p);
            p = self.els[p as usize].parent;
        }
        for &a in chain.iter().rev() {
            let _ = ctx.push(self, a, has_containers);
        }
    }

    fn propagate_data_subtree(
        &mut self,
        e: u32,
        ctx: &mut AncestorCtx,
        has_containers: bool,
        buf: &mut String,
    ) {
        if self.els[e as usize].dead {
            return;
        }
        self.apply_data_ctx(e, ctx, buf);
        let kids_len = self.els[e as usize].children.len();
        if kids_len == 0 {
            return;
        }
        let saved = ctx.push(self, e, has_containers);
        for k in 0..kids_len {
            let c = self.els[e as usize].children[k];
            self.propagate_data_subtree(c, ctx, has_containers, buf);
        }
        ctx.pop(saved);
    }

    fn propagate_data_subtree_tracking(
        &mut self,
        e: u32,
        ctx: &mut AncestorCtx,
        has_containers: bool,
        buf: &mut String,
        visited: &mut Vec<u32>,
    ) {
        if self.els[e as usize].dead {
            return;
        }
        visited.push(e);
        self.apply_data_ctx(e, ctx, buf);
        let kids_len = self.els[e as usize].children.len();
        if kids_len == 0 {
            return;
        }
        let saved = ctx.push(self, e, has_containers);
        for k in 0..kids_len {
            let c = self.els[e as usize].children[k];
            self.propagate_data_subtree_tracking(c, ctx, has_containers, buf, visited);
        }
        ctx.pop(saved);
    }

    fn apply_data_ctx(&mut self, e: u32, ctx: &AncestorCtx, buf: &mut String) {
        let el = &self.els[e as usize];
        if el.js == NONE || el.dead {
            return;
        }
        buf.clear();
        if let Some(density) = self
            .density
            .as_deref()
            .or_else(|| self.auto_pad.then_some("pad"))
        {
            buf.push_str("density-");
            buf.push_str(density);
            buf.push(' ');
        }
        for a in &el.attrs {
            buf.push_str(a);
            buf.push(' ');
        }
        for (g, p) in &ctx.groups {
            let st = self.input.per(*p).map_or(0, |pp| pp.states) & GROUP_STATES;
            if st != 0 {
                use std::fmt::Write;
                let _ = write!(buf, "{g}/@{st} ");
            }
            for a in &self.els[*p as usize].attrs {
                buf.push_str(g);
                buf.push('/');
                buf.push_str(a);
                buf.push(' ');
            }
        }
        for (cname, cw, ch) in &ctx.containers {
            use std::fmt::Write;
            let _ = write!(buf, "{cname}/#{cw} {cname}/h#{ch} ");
        }
        let id = self.classes.data_id(buf.trim_end());
        let other = self.els[e as usize]
            .record
            .scheme
            .map_or(ctx.other, |dark| dark != self.page_dark);
        let old_data = self.els[e as usize].data;
        let old_other = self.els[e as usize].other;
        if id != old_data || other != old_other {
            if id != old_data {
                self.classes.acquire_data(id);
                self.classes.release_data(old_data);
                self.els[e as usize].data = id;
            }
            self.els[e as usize].other = other;
            self.restyle(e);
        }
    }
}

/// Inherited ancestor group, `@container`, and `scheme-*` stack carried
/// top-down during `refresh_data()`, with flat rollback stacks so recursion
/// performs zero heap allocations on steady-state frames.
#[derive(Default)]
struct AncestorCtx {
    /// Active `(group_name, ancestor_el)` bindings; nearer ancestors replace
    /// farther ones in place.
    groups: Vec<(Box<str>, u32)>,
    /// Active `(container_name, content_w, content_h)` bindings; named
    /// containers ALSO update `""` so unnamed `@sm:` queries match them.
    containers: Vec<(Box<str>, f32, f32)>,
    group_undo: Vec<(usize, Option<u32>)>,
    container_undo: Vec<(usize, Option<(f32, f32)>)>,
    /// Whether the nearest `scheme-*` ancestor differs from `page_dark`.
    other: bool,
}

#[derive(Clone, Copy)]
struct SavedCtx {
    prev_other: bool,
    group_mark: usize,
    container_mark: usize,
}

impl AncestorCtx {
    fn clear(&mut self) {
        self.groups.clear();
        self.containers.clear();
        self.group_undo.clear();
        self.container_undo.clear();
        self.other = false;
    }

    fn push(&mut self, tree: &Tree, e: u32, has_containers: bool) -> SavedCtx {
        let el = &tree.els[e as usize];
        let prev_other = self.other;
        let group_mark = self.group_undo.len();
        let container_mark = self.container_undo.len();
        if let Some(dark) = el.record.scheme {
            self.other = dark != tree.page_dark;
        }
        for g in tree.classes.groups(el.class) {
            if let Some(pos) = self.groups.iter().position(|(name, _)| &**name == g) {
                let old = self.groups[pos].1;
                self.groups[pos].1 = e;
                self.group_undo.push((pos, Some(old)));
            } else {
                let pos = self.groups.len();
                self.groups.push((g.into(), e));
                self.group_undo.push((pos, None));
            }
        }
        if has_containers && el.container_w >= 0.0 {
            let mut set_unnamed = false;
            let cw = el.container_w;
            let ch = el.container_h;
            for cname in tree.classes.containers(el.class) {
                if cname.is_empty() {
                    set_unnamed = true;
                }
                Self::set_container_entry(
                    &mut self.containers,
                    &mut self.container_undo,
                    cname,
                    cw,
                    ch,
                );
            }
            // Per CSS Containment Level 3, any named `@container/<name>` ALSO
            // satisfies unnamed container queries (`@sm:`, `@max-md:`, etc.).
            if !set_unnamed && tree.classes.has_container(el.class) {
                Self::set_container_entry(
                    &mut self.containers,
                    &mut self.container_undo,
                    "",
                    cw,
                    ch,
                );
            }
        }
        SavedCtx {
            prev_other,
            group_mark,
            container_mark,
        }
    }

    fn set_container_entry(
        containers: &mut Vec<(Box<str>, f32, f32)>,
        undo: &mut Vec<(usize, Option<(f32, f32)>)>,
        cname: &str,
        cw: f32,
        ch: f32,
    ) {
        if let Some(pos) = containers.iter().position(|(name, _, _)| &**name == cname) {
            let old = (containers[pos].1, containers[pos].2);
            containers[pos].1 = cw;
            containers[pos].2 = ch;
            undo.push((pos, Some(old)));
        } else {
            let pos = containers.len();
            containers.push((cname.into(), cw, ch));
            undo.push((pos, None));
        }
    }

    fn pop(&mut self, saved: SavedCtx) {
        self.other = saved.prev_other;
        while self.group_undo.len() > saved.group_mark {
            let (pos, old) = self.group_undo.pop().expect("group_undo");
            match old {
                Some(prev) => self.groups[pos].1 = prev,
                None => self.groups.truncate(pos),
            }
        }
        while self.container_undo.len() > saved.container_mark {
            let (pos, old) = self.container_undo.pop().expect("container_undo");
            match old {
                Some((w, h)) => {
                    self.containers[pos].1 = w;
                    self.containers[pos].2 = h;
                }
                None => self.containers.truncate(pos),
            }
        }
    }
}
