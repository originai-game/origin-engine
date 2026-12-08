//! Native Rust `<Scroll>` built-in viewport/document/dual-axis scrollbar management.
//!
//! Creating a `<Scroll>` element allocates its internal `document` and dual-axis
//! scrollbar tracks/thumbs (`v_track`/`v_thumb`/`h_track`/`h_thumb`) as private
//! internal elements (`El::internal = true`, `El::js = NONE`), collapsing 26+ JS
//! wire ops down to 1 `Create { tag: Scroll }` + optional `SetContentClass`.

use super::*;

const VBAR_CLASS: &str = "absolute z-10 top-1 bottom-1 end-0.5 w-2.5 flex-col items-center pointer-coarse:w-1.5 group-data-overflow-x/scroll:bottom-3.5";
const HBAR_CLASS: &str = "absolute z-10 start-1 end-1 bottom-0.5 h-2.5 flex-row items-center pointer-coarse:h-1.5 group-data-overflow-y/scroll:end-3.5";
const VTHUMB_CLASS: &str = "w-1 rounded-full bg-white/25 transition duration-instant hover:scale-x-150 hover:bg-white/45 active:scale-x-150 active:bg-white/60";
const HTHUMB_CLASS: &str = "h-1 rounded-full bg-white/25 transition duration-instant hover:scale-y-150 hover:bg-white/45 active:scale-y-150 active:bg-white/60";
const VIEWPORT_BASE_CLASS: &str = "flex-auto min-w-0 min-h-0";
const DOCUMENT_BASE_CLASS: &str = "flex-col flex-none w-full min-h-full";

/// Internal child element indices and scrollbar state owned by a `UiHostTag::Scroll` host.
#[derive(Clone, Debug)]
pub(in crate::tree) struct ScrollParts {
    pub doc: u32,
    pub v_track: u32,
    pub _v_thumb: u32,
    pub h_track: u32,
    pub _h_thumb: u32,
    pub show_v: bool,
    pub show_h: bool,
    pub own_class: Box<str>,
    pub content_class: Box<str>,
}

/// Whether `classes` already specifies an explicit end/bottom padding utility
/// (matching the old `rt.ts` `\bpe-` / `\bpb-` gutter guard).
fn has_utility_prefix(classes: &str, prefix: &str) -> bool {
    classes.split_ascii_whitespace().any(|tok| {
        let base = tok.rsplit(':').next().unwrap_or(tok);
        base.starts_with(prefix)
    })
}

impl Tree {
    /// Initializes native `<Scroll>` internals (`vTrack/vThumb`, `hTrack/hThumb`, `document`)
    /// on freshly created scroll element `scroll`.
    pub(super) fn init_scroll(&mut self, scroll: u32) {
        let v_track = self.create_internal(Kind::Box);
        let v_thumb = self.create_internal(Kind::Box);
        let h_track = self.create_internal(Kind::Box);
        let h_thumb = self.create_internal(Kind::Box);
        let doc = self.create_internal(Kind::Box);

        self.attach_internal(v_track, v_thumb);
        self.attach_internal(scroll, v_track);
        self.attach_internal(h_track, h_thumb);
        self.attach_internal(scroll, h_track);
        self.attach_internal(scroll, doc);

        // Configure vertical track & thumb.
        self.apply_internal_class(v_track, VBAR_CLASS);
        self.set_internal_pinned(v_track, true);
        self.sem
            .prop(self.els[v_track as usize].node, "role", "scrollbar");
        self.mark(v_track, "axis-y", true);
        self.apply_internal_class(v_thumb, VTHUMB_CLASS);
        self.set_internal_thumb(v_thumb, ".");

        // Configure horizontal track & thumb.
        self.apply_internal_class(h_track, HBAR_CLASS);
        self.set_internal_pinned(h_track, true);
        self.sem
            .prop(self.els[h_track as usize].node, "role", "scrollbar");
        self.mark(h_track, "axis-x", true);
        self.apply_internal_class(h_thumb, HTHUMB_CLASS);
        self.set_internal_thumb(h_thumb, ".");

        self.els[scroll as usize].scroll = Some(Box::new(ScrollParts {
            doc,
            v_track,
            _v_thumb: v_thumb,
            h_track,
            _h_thumb: h_thumb,
            show_v: true,
            show_h: true,
            own_class: Box::default(),
            content_class: Box::default(),
        }));

        self.sync_scroll_classes(scroll);
        self.sync_scroll_document_class(scroll);
    }

    /// Returns the internal document element when `e` is a native `<Scroll>` host, else `e`.
    #[inline]
    pub(super) fn scroll_content_target(&self, e: u32) -> u32 {
        self.els
            .get(e as usize)
            .and_then(|el| el.scroll.as_deref())
            .map_or(e, |s| s.doc)
    }

    /// Updates a `<Scroll>` viewport's author `class` while preserving `group/scroll @Layout.viewport`.
    pub(super) fn set_scroll_class(&mut self, scroll: u32, own_class: &str) {
        if let Some(parts) = self.els[scroll as usize].scroll.as_deref_mut() {
            parts.own_class = own_class.into();
        }
        self.sync_scroll_classes(scroll);
    }

    /// Updates a `<Scroll>` document's `contentClass` while preserving `@Layout.document` and gutters.
    pub(super) fn set_scroll_content_class(&mut self, scroll: u32, content_class: &str) {
        if let Some(parts) = self.els[scroll as usize].scroll.as_deref_mut() {
            parts.content_class = content_class.into();
        }
        self.sync_scroll_document_class(scroll);
    }

    /// Updates scrollbar visibility (`show_v`, `show_h`) from `scrollbar` prop or `UiBoolProp::Scrollbar{X,Y}`.
    pub(super) fn set_scroll_bars(
        &mut self,
        scroll: u32,
        show_v: Option<bool>,
        show_h: Option<bool>,
    ) {
        let Some((v_track, h_track, sv, sh)) =
            self.els[scroll as usize].scroll.as_deref_mut().map(|p| {
                if let Some(v) = show_v {
                    p.show_v = v;
                }
                if let Some(h) = show_h {
                    p.show_h = h;
                }
                (p.v_track, p.h_track, p.show_v, p.show_h)
            })
        else {
            return;
        };
        let v_cls = if sv {
            VBAR_CLASS.to_owned()
        } else {
            format!("{VBAR_CLASS} hidden")
        };
        let h_cls = if sh {
            HBAR_CLASS.to_owned()
        } else {
            format!("{HBAR_CLASS} hidden")
        };
        self.apply_internal_class(v_track, &v_cls);
        self.apply_internal_class(h_track, &h_cls);
        self.sync_scroll_document_class(scroll);
    }

    fn sync_scroll_classes(&mut self, scroll: u32) {
        let combined = match self.els[scroll as usize].scroll.as_deref() {
            Some(p) if !p.own_class.is_empty() => {
                // When the author specifies an explicit fixed height/size (`h-32`, `size-64`)
                // without opting into flex growth, omit `@Layout.viewport`'s `flex-auto`
                // (`flex-grow: 1`) so the viewport honours its explicit height instead of
                // stretching past its content and suppressing overflow.
                let explicit_fixed_size = p.own_class.split_ascii_whitespace().any(|tok| {
                    let base = tok.rsplit(':').next().unwrap_or(tok);
                    (base.starts_with("h-") && base != "h-full" && base != "h-auto")
                        || (base.starts_with("size-") && base != "size-full" && base != "size-auto")
                });
                let wants_grow = p.own_class.split_ascii_whitespace().any(|tok| {
                    let base = tok.rsplit(':').next().unwrap_or(tok);
                    matches!(base, "flex-1" | "flex-auto" | "grow")
                });
                if explicit_fixed_size && !wants_grow {
                    format!("group/scroll min-w-0 min-h-0 {}", p.own_class)
                } else {
                    format!("group/scroll {VIEWPORT_BASE_CLASS} {}", p.own_class)
                }
            }
            Some(_) => format!("group/scroll {VIEWPORT_BASE_CLASS}"),
            None => return,
        };
        let old = self.els[scroll as usize].class;
        let new = self.classes.with(old, true, &combined);
        self.swap_class(scroll, new);
        self.restyle(scroll);
        self.mark_data_subtree(scroll);
    }

    fn sync_scroll_document_class(&mut self, scroll: u32) {
        let Some((doc, cls)) = self.els[scroll as usize].scroll.as_deref().map(|p| {
            let gutter_v = if p.show_v && !has_utility_prefix(&p.content_class, "pe-") {
                " group-data-overflow-y/scroll:pe-3.5"
            } else {
                ""
            };
            let gutter_h = if p.show_h && !has_utility_prefix(&p.content_class, "pb-") {
                " group-data-overflow-x/scroll:pb-3.5"
            } else {
                ""
            };
            let wants_horizontal = (!p.show_v && p.show_h)
                || p.content_class.split_ascii_whitespace().any(|tok| {
                    let base = tok.rsplit(':').next().unwrap_or(tok);
                    matches!(base, "w-fit" | "w-max" | "flex-row" | "inline-flex")
                });
            let width_cls = if wants_horizontal {
                " w-fit min-w-full"
            } else {
                ""
            };
            let cls = if p.content_class.is_empty() {
                format!("{DOCUMENT_BASE_CLASS}{width_cls}{gutter_v}{gutter_h}")
            } else {
                format!(
                    "{DOCUMENT_BASE_CLASS}{width_cls}{gutter_v}{gutter_h} {}",
                    p.content_class
                )
            };
            (p.doc, cls)
        }) else {
            return;
        };
        self.apply_internal_class(doc, &cls);
    }

    fn attach_internal(&mut self, parent: u32, child: u32) {
        let pnode = self.els[parent as usize].node;
        let cnode = self.els[child as usize].node;
        self.set_parent(child, parent, None);
        self.arena.attach(cnode, pnode, None);
        self.els[child as usize].arena_parent = parent;
        self.ordered = false;
        self.paint = true;
    }

    fn apply_internal_class(&mut self, e: u32, text: &str) {
        let old = self.els[e as usize].class;
        let new = self.classes.with(old, true, text);
        self.swap_class(e, new);
        self.restyle(e);
        self.mark_data_smart(e);
    }

    fn set_internal_pinned(&mut self, e: u32, on: bool) {
        let node = self.els[e as usize].node;
        self.input.per[e as usize].pinned = on;
        self.input.pinned.retain(|&n| n != node);
        if on {
            self.input.pinned.push(node);
        }
    }

    fn set_internal_thumb(&mut self, e: u32, target: &str) {
        self.input.per[e as usize].thumb = target.into();
        if !self.input.thumbs.contains(&e) {
            self.input.thumbs.push(e);
        }
        self.inherit(e);
    }
}
