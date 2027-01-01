//! The TS renderer's ops applied to the arena: a
//! decoded IDL batch, each op patching the element it names. An
//! op node is an element of the tree like a document's, so layout, text,
//! icons and paint serve it unchanged; its record comes from its class and
//! style through the resolver, once per distinct pair.

use super::*;
use crate::a11y;
use og_api::wire::{UiHostTag, UiOp};
use rustc_hash::FxHashMap;

pub use og_api::wire::UiEventKind as Event;

pub(super) trait EventBit {
    fn bit(self) -> u32;
}

impl EventBit for Event {
    fn bit(self) -> u32 {
        1 << self as u32
    }
}

/// An event an op node fired, for the renderer to dispatch by id.
#[derive(Clone, Debug, PartialEq)]
pub struct Fired {
    pub id: u32,
    pub event: Event,
    /// The pointer on the UI's surface.
    pub x: f32,
    pub y: f32,
    /// A key's name (`key`) and a control's new value (`change`).
    pub key: Box<str>,
    pub value: Box<str>,
    pub bounds: Option<og_api::wire::UiRect>,
    pub scroll: Option<og_api::wire::UiScrollExtents>,
}

impl Fired {
    pub(super) fn at(id: u32, event: Event, x: f32, y: f32) -> Fired {
        Fired {
            id,
            event,
            x,
            y,
            key: Box::default(),
            value: Box::default(),
            bounds: None,
            scroll: None,
        }
    }
}

/// A boxed [`crate::classes::StyleResolver`] used by [`Tree::set_resolver`].
pub type Resolve = Box<dyn crate::classes::StyleResolver>;
pub use crate::classes::{ClassMeta, ClassesResolver, StyleResolver};

use crate::classes::state::{
    ARIA_PRESSED, BUSY, CHECKED, DISABLED, EXIT, EXPANDED, FOCUS_VISIBLE, FOCUS_WITHIN, FOCUSED,
    HOVERED, INDETERMINATE, INVALID, PRESSED, SELECTED, STARTING,
};

mod cache;
mod inspect;
mod lifecycle;
mod scroll;
pub use cache::Classes;
pub(super) use cache::GROUP_STATES;
pub(in crate::tree) use scroll::ScrollParts;

impl Tree {
    fn apply_ops(&mut self, ops: &[UiOp]) -> Result<(), String> {
        self.scroll_bounds_memo.get_mut().clear();
        // Nodes whose `cue` or `cueKey` changed in this batch: `(el, cue_changed, key_changed)`.
        let mut cue_candidates: Vec<(u32, bool, bool)> = Vec::new();
        for op in ops {
            match op {
                // create
                UiOp::Create(op) => {
                    let id = op.id;
                    let tag = op.tag;
                    let kind = match tag {
                        UiHostTag::Text => Kind::Text,
                        UiHostTag::Image => Kind::Image,
                        UiHostTag::Icon => Kind::Icon,
                        _ => Kind::Box,
                    };
                    // An `Input` shows its text in a text leaf of its own.
                    let e = self.create(id, kind, tag == UiHostTag::Input)?;
                    self.input.per[e as usize].scroller = tag == UiHostTag::Scroll;
                    self.els[e as usize].scroller = tag == UiHostTag::Scroll;
                    if tag == UiHostTag::Line {
                        self.els[e as usize].line = Some(Box::default());
                    }
                    if tag == UiHostTag::Path {
                        self.els[e as usize].path = Some(Box::default());
                    }
                    if tag == UiHostTag::Effect {
                        self.els[e as usize].effect = Some(Box::default());
                    }
                    self.input.per[e as usize].input = tag == UiHostTag::Input;
                    self.sem
                        .create(self.els[e as usize].node, a11y::Kind::of(tag));
                    if tag == UiHostTag::Input {
                        self.field_class(e);
                    }
                    if tag == UiHostTag::Scroll {
                        self.init_scroll(e);
                    }
                }
                // createText
                UiOp::CreateText(op) => {
                    let id = op.id;
                    let text = op.text.as_str();
                    let e = self.create(id, Kind::Label, true)?;
                    self.set_text(e, text);
                    self.sem.create(self.els[e as usize].node, a11y::Kind::Text);
                }
                // setText
                UiOp::SetText(op) => {
                    let e = self.op(op.id)?;
                    let text = op.text.as_str();
                    self.set_text(e, text);
                }
                // setClass, setStyle
                UiOp::SetClass(value) | UiOp::SetStyle(value) => {
                    let class = matches!(op, UiOp::SetClass(_));
                    let e = self.op(value.id)?;
                    let text = value.text.as_str();
                    // An `Input`'s class keeps its default field slot.
                    if class && self.input.per[e as usize].input {
                        self.input.per[e as usize].own_class = text.into();
                        self.field_class(e);
                        continue;
                    }
                    // A native `<Scroll>` keeps `group/scroll flex-auto min-w-0 min-h-0`.
                    if class && self.els[e as usize].scroll.is_some() {
                        self.set_scroll_class(e, text);
                        continue;
                    }
                    let old = self.els[e as usize].class;
                    let old_desc = class
                        && (self.classes.has_container(old)
                            || self.classes.groups(old).next().is_some());
                    let new = self.classes.with(old, class, text);
                    let shows = |t: &Tree| t.els[e as usize].record.skin.opacity > 0.0;
                    let (was, showed) = (self.place_of(e), shows(self));
                    let placed = !self.classes.declarations(old).0.is_empty();
                    self.swap_class(e, new);
                    self.restyle(e);
                    let moved = self.place_of(e) != was;
                    let first = !class && !self.input.per[e as usize].styled;
                    if !class {
                        self.input.per[e as usize].styled = super::placed::places(text);
                    }
                    // What fits is asked again: a shift lays nothing out.
                    if !self.shrinkers.is_empty() && (moved || shows(self) != showed) {
                        self.arena.remeasure_one(self.els[e as usize].node);
                    }
                    if moved && (placed || !class) {
                        self.moved(e);
                    }
                    if first {
                        self.input.per[e as usize].moves = 0;
                    }
                    if class {
                        if old_desc {
                            self.mark_data_subtree(e);
                        } else {
                            self.mark_data_smart(e);
                        }
                    }
                }
                // setProp
                UiOp::SetProp(op) => {
                    let e = self.op(op.id)?;
                    let (name, value) = (op.name.as_str(), op.value.as_str());
                    let node = self.els[e as usize].node;
                    let was = self.sem.get(node).range[2];
                    if name != "value" || !self.input.per[e as usize].input {
                        self.sem.prop(node, name, value);
                    }
                    // A slider moved to a new value sounds its `step` with normalized pitch `rise`.
                    let s = self.sem.get(node);
                    if name == "valueNow"
                        && s.role == Some(Some(accesskit::Role::Slider))
                        && was.is_some()
                        && s.range[2] != was
                    {
                        let min = s.range[0].unwrap_or(0.0);
                        let max = s.range[1].unwrap_or(100.0);
                        let val = s.range[2].unwrap_or(min);
                        let rise = if (max - min).abs() > 1e-6 {
                            Some(((val - min) / (max - min)).clamp(0.0, 1.0) as f32)
                        } else {
                            None
                        };
                        self.sound_with(e, "step", rise);
                    }
                    match name {
                        "contentClass" if self.els[e as usize].scroll.is_some() => {
                            self.set_scroll_content_class(e, value);
                        }
                        "scrollbar" if self.els[e as usize].scroll.is_some() => {
                            let show_v = value != "false" && value != "x";
                            let show_h = value != "false" && value != "y";
                            self.set_scroll_bars(e, Some(show_v), Some(show_h));
                        }
                        "scaleX" | "scaleY" | "translateX" | "translateY" | "rotateRad"
                        | "directOpacity" => {
                            if let Ok(v) = value.trim().parse::<f32>()
                                && v.is_finite()
                            {
                                self.apply_direct_xf_prop(e, name, v);
                            }
                        }
                        "disabled" => {
                            let on = !matches!(value, "" | "false" | "0");
                            let was = self.els[e as usize].disabled;
                            self.els[e as usize].disabled = on;
                            self.set_state(e, DISABLED, on);
                            // A control drawn disabled that becomes ready
                            // calls for attention once (`animate-nudge`).
                            if was && !on && self.els[e as usize].entering.is_none() {
                                let cue = self.classes.get("animate-nudge", "");
                                let lp = self.classes.record(cue, 0, 0).motion.animate;
                                if let Some(lp) = lp {
                                    let el = &self.els[e as usize];
                                    self.motion.cue(el.node, lp, &el.record.skin);
                                    self.paint = true;
                                }
                            }
                        }
                        "tabIndex" => {
                            self.input.per[e as usize].tab =
                                value.trim().parse().unwrap_or(input::NO_TAB);
                        }
                        "modal" => {
                            let on = !matches!(value, "" | "false" | "0" | "null");
                            self.input.per[e as usize].modal = on;
                            self.input.modal_els.retain(|&m| m != e);
                            if on {
                                self.input.modal_els.push(e);
                            }
                        }
                        "actions" => self.input.per[e as usize].actions = value.into(),
                        // What an agent may call on it, and the id `#id`
                        // selectors name it by (definePrimitive's root).
                        "agentActions" => self.input.per[e as usize].agent = value.trim().into(),
                        "agentId" => self.input.per[e as usize].agent_id = value.trim().into(),
                        "keys" => self.input.per[e as usize].keys = value.trim().into(),
                        "autofocus" => {
                            // Asked once per value: a retained renderer
                            // sets the prop again whenever what it reads
                            // changes, and the same value again is no new
                            // ask (a screen shown again keeps the focus it
                            // had); a different one (a focus request's
                            // fresh value) is.
                            let on = !matches!(value, "" | "false" | "0" | "null");
                            let ask = if on {
                                value
                                    .bytes()
                                    .fold(5381u32, |h, b| h.wrapping_mul(33) ^ u32::from(b))
                                    | 1
                            } else {
                                0
                            };
                            let was =
                                std::mem::replace(&mut self.input.per[e as usize].autofocus, ask);
                            if !on {
                                self.input.autofocus.retain(|&a| a != e);
                            } else if was != ask && !self.input.autofocus.contains(&e) {
                                self.input.autofocus.push(e);
                            }
                        }
                        "hold" => {
                            self.input.per[e as usize].hold = value.trim().parse().unwrap_or(0.0);
                        }
                        "holdAction" => {
                            self.input.per[e as usize].hold_action = value.trim().into();
                        }
                        "touchStick" | "touchPad" | "touchButton" | "touchLook" | "touchCancel" => {
                            let kind = match name {
                                "touchStick" => og_ui_model::UiZoneKind::Stick,
                                "touchPad" => og_ui_model::UiZoneKind::Pad,
                                "touchLook" => og_ui_model::UiZoneKind::Look,
                                "touchCancel" => og_ui_model::UiZoneKind::Cancel,
                                _ => og_ui_model::UiZoneKind::Button,
                            };
                            let action = value.trim();
                            let per = &mut self.input.per[e as usize];
                            if !action.is_empty() {
                                if per
                                    .zone
                                    .as_ref()
                                    .is_none_or(|z| z.0 != kind || &*z.1 != action)
                                {
                                    per.zone_input = None;
                                }
                                per.zone = Some((kind, action.into()));
                            } else if per.zone.as_ref().is_some_and(|z| z.0 == kind) {
                                per.zone = None;
                                per.zone_input = None;
                            }
                            let zone = per.zone.is_some();
                            self.input.zone_els.retain(|&z| z != e);
                            if zone {
                                self.input.zone_els.push(e);
                            }
                            // Answering a press decides whether it squashes.
                            self.restyle(e);
                        }
                        "value" | "placeholder" if self.input.per[e as usize].input => {
                            let p = &mut self.input.per[e as usize];
                            if name == "placeholder" {
                                p.placeholder = value.into();
                            } else if p.value != value {
                                // Set from outside: the caret goes to the end.
                                p.value.clear();
                                p.value.push_str(value);
                                p.composing.clear();
                                p.caret = p.value.len();
                                p.anchor = p.caret;
                                // Another text: what undo knew is gone.
                                p.undo.clear();
                                p.redo.clear();
                                p.last_edit = Default::default();
                            }
                            self.show_value(e);
                        }
                        "type" if self.input.per[e as usize].input => {
                            let v = value.trim();
                            let p = &mut self.input.per[e as usize];
                            p.input_type = v.into();
                            p.secret = p.secret_prop.unwrap_or(v == "password");
                            self.show_value(e);
                        }
                        "inputMode" if self.input.per[e as usize].input => {
                            self.input.per[e as usize].input_mode = value.trim().into();
                        }
                        "autoComplete" if self.input.per[e as usize].input => {
                            self.input.per[e as usize].autocomplete = value.trim().into();
                        }
                        "secret" if self.input.per[e as usize].input => {
                            let p = &mut self.input.per[e as usize];
                            if value.is_empty() || value == "null" {
                                p.secret_prop = None;
                                p.secret = &*p.input_type == "password";
                            } else {
                                let on = !matches!(value, "false" | "0");
                                p.secret_prop = Some(on);
                                p.secret = on;
                            }
                            self.show_value(e);
                        }
                        "multiline" if self.input.per[e as usize].input => {
                            self.input.per[e as usize].multiline =
                                !matches!(value, "" | "false" | "0" | "null");
                            self.field_class(e);
                            self.inherit(e);
                        }
                        // `rows`: a multi-line field that many lines tall.
                        "rows" if self.input.per[e as usize].input => {
                            let rows = value.trim().parse::<u16>().unwrap_or(0);
                            let p = &mut self.input.per[e as usize];
                            p.rows = rows;
                            p.multiline |= rows > 1;
                            self.field_class(e);
                            self.inherit(e);
                        }
                        "maxLength" if self.input.per[e as usize].input => {
                            self.input.per[e as usize].max_length =
                                value.trim().parse::<usize>().unwrap_or(0);
                        }
                        "readOnly" if self.input.per[e as usize].input => {
                            let on = !matches!(value, "" | "false" | "0" | "null");
                            self.input.per[e as usize].read_only = on;
                            // `data-readonly:` classes draw it.
                            self.mark(e, "readonly", on);
                        }
                        "focusGroup" => {
                            self.input.per[e as usize].group = match value.trim() {
                                "wrap" => Some(true),
                                "stop" | "true" => Some(false),
                                _ => None,
                            };
                        }
                        "focusMemory" => {
                            self.input.per[e as usize].memory =
                                !matches!(value, "" | "false" | "0" | "null");
                        }
                        "focusRoving" => {
                            self.input.per[e as usize].roving =
                                !matches!(value, "" | "false" | "0" | "null");
                        }
                        "focusCursor" => {
                            self.input.per[e as usize].cursor =
                                !matches!(value, "" | "false" | "0" | "null");
                        }
                        "focusNextUp" => {
                            self.input.per[e as usize].focus_next[0] = value.trim().into();
                        }
                        "focusNextDown" => {
                            self.input.per[e as usize].focus_next[1] = value.trim().into();
                        }
                        "focusNextLeft" => {
                            self.input.per[e as usize].focus_next[2] = value.trim().into();
                        }
                        "focusNextRight" => {
                            self.input.per[e as usize].focus_next[3] = value.trim().into();
                        }
                        "draggable" => self.input.per[e as usize].drag = value.trim().into(),
                        "dropTarget" => self.input.per[e as usize].drop = value.trim().into(),
                        "dropAccept" => {
                            self.input.per[e as usize].drop_accept = value.trim().into();
                        }
                        "shrinkTo" => {
                            let to = value.trim().parse::<f32>().unwrap_or(0.0);
                            let p = &mut self.input.per[e as usize];
                            p.shrink_to = if to > 0.0 && to < 1.0 { to } else { 0.0 };
                            (p.shrunk, p.spills) = (1.0, [false; 2]);
                            if p.shrink_to > 0.0 && !self.shrinkers.contains(&e) {
                                self.shrinkers.push(e);
                            }
                            self.inherit(e);
                        }
                        "shrinkPlaced" => {
                            let now = self.time;
                            let p = &mut self.input.per[e as usize];
                            p.shrink_placed = !matches!(value, "" | "false" | "0" | "null");
                            p.moved_at = now;
                        }
                        "edgeRotate" => {
                            let v = value.trim();
                            self.input.per[e as usize].edge_rotate = match v {
                                "" | "false" | "null" => None,
                                "true" => Some(0.0),
                                s => s
                                    .parse::<f32>()
                                    .ok()
                                    .filter(|n| n.is_finite())
                                    .map(f32::to_radians),
                            };
                            self.paint = true;
                        }
                        "pinned" => {
                            let on = !matches!(value, "" | "false" | "0" | "null");
                            let node = self.els[e as usize].node;
                            self.input.per[e as usize].pinned = on;
                            self.input.pinned.retain(|&n| n != node);
                            if on {
                                self.input.pinned.push(node);
                            }
                            self.paint = true;
                        }
                        "thumb" => {
                            self.input.per[e as usize].thumb = value.trim().into();
                            if !self.input.thumbs.contains(&e) {
                                self.input.thumbs.push(e);
                            }
                            self.inherit(e);
                        }
                        "knob" => {
                            self.input.per[e as usize].rides_knob =
                                !matches!(value, "" | "false" | "0" | "null");
                            self.paint = true;
                        }
                        "floatingStick" => {
                            self.input.per[e as usize].floating_stick =
                                !matches!(value, "" | "false" | "0" | "null");
                        }
                        "touchAim" => {
                            self.input.per[e as usize].aim = value.trim().into();
                        }
                        "touchValue" => {
                            self.input.per[e as usize].zone_value =
                                value.trim().parse::<f32>().unwrap_or(0.0).clamp(-1.0, 1.0);
                        }
                        "deadZone" => {
                            self.input.per[e as usize].dead_zone =
                                value.trim().parse::<f32>().unwrap_or(0.0).clamp(0.0, 0.95);
                        }
                        "glyph" | "glyphFallback" => {
                            let per = &mut self.input.per[e as usize];
                            if name == "glyph" {
                                per.glyph = value.into();
                            } else {
                                per.glyph_fallback = value.into();
                            }
                            self.input.glyphs_wanted = true;
                            // The glyph is the node's text: it lays out in
                            // a text leaf of its own, as an `Input`'s does.
                            if self.els[e as usize].leaf.is_none() {
                                let node = self.els[e as usize].node;
                                self.els[e as usize].leaf = Some(self.arena.text(node, "", 16.0));
                                self.inherit(e);
                            }
                        }
                        "closed" | "fit" if self.els[e as usize].line.is_some() => {
                            let line = self.els[e as usize].line.as_mut().expect("a line");
                            match name {
                                "closed" => line.closed = !matches!(value, "" | "false" | "0"),
                                _ => line.contain = value == "contain",
                            }
                            self.paint = true;
                        }
                        "d" | "fillRule" | "fit" if self.els[e as usize].path.is_some() => {
                            let path = self.els[e as usize].path.as_mut().expect("a path");
                            match name {
                                "d" => {
                                    let v = value.trim();
                                    let rule = path.path.fill_rule;
                                    path.path = if v.is_empty() {
                                        og_draw::ui::path::UiPath {
                                            fill_rule: rule,
                                            ..Default::default()
                                        }
                                    } else {
                                        match og_draw::ui::path::parse_svg_path(v) {
                                            Ok(bez) => og_draw::ui::path::UiPath {
                                                path: bez,
                                                fill_rule: rule,
                                            },
                                            Err(_) => og_draw::ui::path::UiPath {
                                                fill_rule: rule,
                                                ..Default::default()
                                            },
                                        }
                                    };
                                }
                                "fillRule" => {
                                    path.path.fill_rule = if value.trim() == "evenodd" {
                                        og_draw::ui::path::UiFillRule::EvenOdd
                                    } else {
                                        og_draw::ui::path::UiFillRule::NonZero
                                    };
                                }
                                _ => path.contain = value == "contain",
                            }
                            self.paint = true;
                        }
                        // `<Effect>`'s source and playback controls (`effect`).
                        "effect" | "params" | "solo" | "mute" | "seed" | "delay" | "restart"
                        | "unit"
                            if self.els[e as usize].effect.is_some() =>
                        {
                            self.set_effect(e, name, value);
                        }
                        // `sound`: the pack event the node sounds when it
                        // first paints (its slot's, else the pack's).
                        "sound" => {
                            self.input.per[e as usize].cue = value.into();
                            self.paint = true;
                        }
                        // `exitSound`: the pack event the node sounds when
                        // removed/unmounted (e.g. `"close"` on overlays).
                        "exitSound" => {
                            self.input.per[e as usize].exit_cue = value.into();
                        }
                        // `haptic`: preset override played with this node's
                        // non-hover interactions and cues (`"none"` silences).
                        "haptic" => {
                            self.input.per[e as usize].haptic = value.into();
                        }
                        // `feedback`: the skin's part its events sound and
                        // feel like.
                        "feedback" => {
                            self.input.per[e as usize].feedback = value.into();
                        }
                        // `cue` + `cueKey`: prop-driven one-shot juice cue (`shake`,
                        // `flash`, `recoil`, `beat`, `nudge`, `stamp`, `pop`).
                        "cue" => {
                            let v = value.trim();
                            if *self.input.per[e as usize].motion_cue != *v {
                                self.input.per[e as usize].motion_cue = v.into();
                                if let Some(c) = cue_candidates.iter_mut().find(|c| c.0 == e) {
                                    c.1 = true;
                                } else {
                                    cue_candidates.push((e, true, false));
                                }
                            }
                        }
                        "cueKey" => {
                            let v = value.trim();
                            if *self.input.per[e as usize].motion_cue_key != *v {
                                self.input.per[e as usize].motion_cue_key = v.into();
                                if let Some(c) = cue_candidates.iter_mut().find(|c| c.0 == e) {
                                    c.2 = true;
                                } else {
                                    cue_candidates.push((e, false, true));
                                }
                            }
                        }
                        "trauma" => {
                            if let Ok(v) = value.trim().parse::<f32>()
                                && v.is_finite()
                                && v > 0.0
                            {
                                self.add_ui_trauma(v);
                            }
                        }
                        // `anchor` an entity's number or a world point
                        // `x,y,z` (empty: back in flow): the host places
                        // the node (§2.2); any other text is a UI
                        // node's `name`, which the tree places it on.
                        "anchor" => {
                            let v = value.trim();
                            let node_name = !v.is_empty()
                                && v.split([',', ' '])
                                    .any(|t| !t.is_empty() && t.parse::<f64>().is_err());
                            let n: Vec<f32> = value
                                .split([',', ' '])
                                .filter(|t| !t.is_empty())
                                .map(|t| t.parse().unwrap_or(0.0))
                                .collect();
                            let target = match n[..] {
                                _ if node_name => {
                                    Some(super::AnchorTarget::Node(self.name_index(v)))
                                }
                                [] => None,
                                [x, y, z] => Some(super::AnchorTarget::Point([x, y, z])),
                                _ => value
                                    .trim()
                                    .parse::<f64>()
                                    .ok()
                                    .map(|b| super::AnchorTarget::Entity(b as u64)),
                            };
                            let node = self.els[e as usize].node;
                            let a = self.els[e as usize]
                                .anchor
                                .get_or_insert_with(|| Box::new(super::Anchor::new()));
                            let was = a.target.is_some();
                            if a.target != target {
                                a.pinned = None;
                                (a.fly_from, a.arrived) = (None, false);
                            }
                            a.target = target;
                            match target {
                                Some(_) if was => {}
                                // Off the screen until the host places it.
                                Some(_) => {
                                    (a.shown, a.ticked, a.seen) = (false, false, None);
                                    self.anchored.push(e);
                                    self.sem.place(node, None);
                                    self.reapply(e);
                                }
                                None if was => {
                                    self.anchored.retain(|&a| a != e);
                                    self.sem.unplace(node);
                                    for name in [
                                        "clamped",
                                        "edge-top",
                                        "edge-right",
                                        "edge-bottom",
                                        "edge-left",
                                        "side-top",
                                        "side-right",
                                        "side-bottom",
                                        "side-left",
                                        "occluded",
                                        "lod-near",
                                        "lod-mid",
                                        "lod-far",
                                    ] {
                                        self.mark(e, name, false);
                                    }
                                    self.reapply(e);
                                }
                                None => {}
                            }
                            self.paint = true;
                        }
                        // Programmatic scroll positioning (`scrollTop` / `scrollLeft`),
                        // e.g. from `createVirtualizer.scrollToIndex`.
                        "scrollTop" | "scrollLeft" => {
                            let axis = usize::from(name == "scrollTop");
                            let v = value.trim().parse::<f32>().ok().filter(|n| n.is_finite());
                            self.els[e as usize].pending_scroll[axis] = v;
                            if v.is_some() {
                                self.paint = true;
                            }
                        }
                        // How the host places it (§2.2): `lift` a world
                        // offset, `occlusion` none, fade or hide behind
                        // geometry, `declutter` none, stack or hide over
                        // another, `priority` which keeps its place,
                        // `clamp` edge pins it inside the screen,
                        // `clampMargin` 1/2/4-sided px from its edge,
                        // `anchorPlacement`/`anchorOffset`/`anchorFlip`/
                        // `anchorMatchWidth`/`anchorConstrainSize`/
                        // `anchorSafeArea` floating positioning middleware,
                        // `anchorPin` keeps the world point first seen,
                        // `flyTo` the node it flies to over `flyTime`
                        // seconds after `flyDelay`, `flyArc` px high,
                        // `scaleAt` / `scaleMin` / `scaleMax` distance scaling,
                        // `maxDistance` depth culling, `lod` `[near, far]`.
                        "lift"
                        | "occlusion"
                        | "declutter"
                        | "priority"
                        | "clamp"
                        | "clampMargin"
                        | "anchorPlacement"
                        | "anchorOffset"
                        | "anchorFlip"
                        | "anchorMatchWidth"
                        | "anchorConstrainSize"
                        | "anchorSafeArea"
                        | "anchorPin"
                        | "flyTo"
                        | "flyTime"
                        | "flyDelay"
                        | "flyArc"
                        | "scaleAt"
                        | "scaleMin"
                        | "scaleMax"
                        | "maxDistance"
                        | "lod"
                        | "worldSize"
                        | "worldNormal" => {
                            let v = value.trim();
                            let fly =
                                (name == "flyTo" && !v.is_empty()).then(|| self.name_index(v));
                            let a = self.els[e as usize]
                                .anchor
                                .get_or_insert_with(|| Box::new(super::Anchor::new()));
                            match name {
                                "flyTo" => {
                                    if a.fly != fly {
                                        (a.fly, a.fly_from, a.arrived) = (fly, None, false);
                                    }
                                }
                                "lift" => {
                                    a.lift = [0.0; 3];
                                    for (l, t) in a
                                        .lift
                                        .iter_mut()
                                        .zip(v.split([',', ' ']).filter(|t| !t.is_empty()))
                                    {
                                        *l = t.parse().unwrap_or(0.0);
                                    }
                                }
                                "occlusion" => {
                                    a.occlusion = match v {
                                        "fade" => super::Occlusion::Fade,
                                        "hide" => super::Occlusion::Hide,
                                        "depth" => super::Occlusion::Depth,
                                        "depth-fade" => super::Occlusion::DepthFade,
                                        _ => super::Occlusion::None,
                                    }
                                }
                                "declutter" => {
                                    a.declutter = match v {
                                        "stack" => super::Declutter::Stack,
                                        "hide" => super::Declutter::Hide,
                                        _ => super::Declutter::None,
                                    }
                                }
                                "priority" => a.priority = v.parse().unwrap_or(0.0),
                                "clamp" => a.clamp = v == "edge",
                                "clampMargin" => {
                                    let vals: Vec<f32> = v
                                        .split([',', ' '])
                                        .filter(|t| !t.is_empty())
                                        .filter_map(|t| {
                                            t.parse::<f32>().ok().filter(|n| n.is_finite())
                                        })
                                        .collect();
                                    a.margin = match vals.as_slice() {
                                        [all] => [*all; 4],
                                        [vert, horiz] => [*vert, *horiz, *vert, *horiz],
                                        [t, r, b, l, ..] => [*t, *r, *b, *l],
                                        _ => [super::CLAMP_MARGIN; 4],
                                    };
                                }
                                "anchorPlacement" => {
                                    a.placement = super::Placement::parse(v);
                                }
                                "anchorOffset" => {
                                    a.offset = v
                                        .parse::<f32>()
                                        .ok()
                                        .filter(|n| n.is_finite())
                                        .unwrap_or(4.0);
                                }
                                "anchorFlip" => {
                                    a.flip = !matches!(v, "false" | "0" | "none");
                                }
                                "anchorMatchWidth" => {
                                    a.match_width = !matches!(v, "" | "false" | "0" | "null");
                                }
                                "anchorConstrainSize" => {
                                    a.constrain_size = !matches!(v, "" | "false" | "0" | "null");
                                }
                                "anchorPin" => {
                                    a.pin = !matches!(v, "" | "false" | "0" | "null");
                                    if !a.pin {
                                        a.pinned = None;
                                    }
                                }
                                "flyTime" => {
                                    a.fly_time = v
                                        .parse::<f32>()
                                        .ok()
                                        .filter(|n| n.is_finite() && *n > 0.0)
                                        .unwrap_or(super::anchors::FLY_TIME);
                                }
                                "flyDelay" => {
                                    a.fly_delay = v
                                        .parse::<f32>()
                                        .ok()
                                        .filter(|n| n.is_finite() && *n > 0.0)
                                        .unwrap_or(0.0);
                                }
                                "flyArc" => {
                                    a.fly_arc = v
                                        .parse::<f32>()
                                        .ok()
                                        .filter(|n| n.is_finite())
                                        .unwrap_or(0.0);
                                }
                                "anchorSafeArea" => {
                                    a.safe_area = match v {
                                        "hud" => super::SafeArea::Hud,
                                        "none" => super::SafeArea::None,
                                        _ => super::SafeArea::Safe,
                                    };
                                }
                                "scaleAt" => {
                                    a.scale_at = v
                                        .parse::<f32>()
                                        .ok()
                                        .filter(|n| n.is_finite() && *n > 0.0)
                                        .unwrap_or(0.0);
                                }
                                "scaleMin" => {
                                    a.scale_min = v
                                        .parse::<f32>()
                                        .ok()
                                        .filter(|n| n.is_finite() && *n > 0.0)
                                        .unwrap_or(0.5);
                                }
                                "scaleMax" => {
                                    a.scale_max = v
                                        .parse::<f32>()
                                        .ok()
                                        .filter(|n| n.is_finite() && *n > 0.0)
                                        .unwrap_or(1.5);
                                }
                                "maxDistance" => {
                                    a.max_distance = v
                                        .parse::<f32>()
                                        .ok()
                                        .filter(|n| n.is_finite() && *n > 0.0)
                                        .unwrap_or(0.0);
                                }
                                "worldSize" => {
                                    let vals: Vec<f32> = v
                                        .split([',', ' '])
                                        .filter(|t| !t.is_empty())
                                        .filter_map(|t| {
                                            t.parse::<f32>()
                                                .ok()
                                                .filter(|n| n.is_finite() && *n > 0.0)
                                        })
                                        .collect();
                                    a.world_size = match vals.as_slice() {
                                        [w] => Some([*w, 0.0]),
                                        [w, h, ..] => Some([*w, *h]),
                                        _ => None,
                                    };
                                }
                                "worldNormal" => {
                                    let vals: Vec<f32> = v
                                        .split([',', ' '])
                                        .filter(|t| !t.is_empty())
                                        .filter_map(|t| {
                                            t.parse::<f32>().ok().filter(|n| n.is_finite())
                                        })
                                        .collect();
                                    a.world_normal = match vals.as_slice() {
                                        [nx, ny, nz, ..] if nx * nx + ny * ny + nz * nz > 1e-8 => {
                                            Some([*nx, *ny, *nz])
                                        }
                                        _ => None,
                                    };
                                }
                                _ => {
                                    a.lod = [0.0; 2];
                                    for (slot, tok) in a
                                        .lod
                                        .iter_mut()
                                        .zip(v.split([',', ' ']).filter(|t| !t.is_empty()))
                                    {
                                        *slot = tok
                                            .parse::<f32>()
                                            .ok()
                                            .filter(|n| n.is_finite() && *n > 0.0)
                                            .unwrap_or(0.0);
                                    }
                                }
                            }
                            self.paint = true;
                        }
                        // The box image's own props over its classes':
                        // `src` a texture handle, the wipe a number per tick.
                        "src" => self.set_src(e, value),
                        "frame" => self.set_frame(e, value),
                        "wipe" | "wipeStart" | "wipeCcw" | "wipeRound" => {
                            let props = self.els[e as usize].image.get_or_insert_with(|| {
                                Box::new(super::ImageProps {
                                    handle: f64::NAN,
                                    ..Default::default()
                                })
                            });
                            let number = value.parse::<f32>().ok().filter(|n| n.is_finite());
                            match name {
                                "wipe" => {
                                    let next = number.map(|w| w.clamp(0.0, 1.0));
                                    props.wipe = next;
                                    let target = next.unwrap_or(1.0);
                                    if self.els[e as usize].record.skin.image.wipe != target {
                                        let mut next_rec = self.els[e as usize].record.clone();
                                        next_rec.skin.image.wipe = target;
                                        let old = std::mem::replace(
                                            &mut self.els[e as usize].record,
                                            next_rec,
                                        );
                                        let el = &self.els[e as usize];
                                        if el.entering.is_none() {
                                            self.motion.restyle(el.node, &old, &el.record);
                                        }
                                    }
                                }
                                "wipeStart" => props.wipe_start = number,
                                "wipeRound" => {
                                    props.wipe_round = (!value.is_empty())
                                        .then_some(!matches!(value, "false" | "0"))
                                }
                                _ => {
                                    props.wipe_ccw = (!value.is_empty())
                                        .then_some(!matches!(value, "false" | "0"))
                                }
                            }
                            self.paint = true;
                        }
                        "name" if self.els[e as usize].kind == Kind::Icon => {
                            self.set_text(e, value);
                        }
                        // `ruby`: a span's annotation (tree/para.rs).
                        "ruby" if self.els[e as usize].kind == Kind::Text => {
                            if *self.els[e as usize].ruby != *value {
                                self.els[e as usize].ruby = value.into();
                                self.para_touch(e);
                            }
                        }
                        // Native per-character typewriter reveal (`revealChars`: number or empty).
                        "revealChars" => {
                            let next = value
                                .trim()
                                .parse::<f32>()
                                .ok()
                                .filter(|v| v.is_finite() && *v >= 0.0);
                            if self.input.per[e as usize].reveal_chars != next {
                                self.input.per[e as usize].reveal_chars = next;
                                self.paint = true;
                            }
                        }
                        // Kinetic per-character text effect (`charFx`: wave|shake|jitter|pop|rainbow).
                        "charFx" => {
                            let code = match value.trim() {
                                "wave" => 1,
                                "shake" => 2,
                                "jitter" => 3,
                                "pop" => 4,
                                "rainbow" => 5,
                                _ => 0,
                            };
                            if self.input.per[e as usize].char_fx != code {
                                self.input.per[e as usize].char_fx = code;
                                self.paint = true;
                            }
                        }
                        // `name`: what `anchor` and `spotlight` find it by.
                        "name" => {
                            self.set_el_name(e, value.trim());
                            self.paint = true;
                        }
                        // `spotlight`: the named node its ground lights.
                        "spotlight" => {
                            self.input.per[e as usize].spotlight = value.trim().into();
                            if !self.spotlights.contains(&e) {
                                self.spotlights.push(e);
                            }
                            // Off until the next frame finds its node.
                            if value.trim().is_empty() {
                                self.mark(e, "lit", false);
                            }
                            self.paint = true;
                        }
                        // An accessibility state is also the class state
                        // of its name, as NSH's core sets it from a view's
                        // `accessibilityState`: `checked` true is
                        // `checked:`, "mixed" `indeterminate:`.
                        "checked" | "pressed" | "selected" | "expanded" | "busy" | "invalid" => {
                            let v = value.trim().trim_matches('"');
                            let on = matches!(v, "true" | "1");
                            match name {
                                "checked" => {
                                    self.set_state(e, CHECKED, on);
                                    self.set_state(e, INDETERMINATE, v == "mixed");
                                }
                                "pressed" => self.set_state(e, ARIA_PRESSED, on),
                                "selected" => self.set_state(e, SELECTED, on),
                                "expanded" => self.set_state(e, EXPANDED, on),
                                "busy" => self.set_state(e, BUSY, on),
                                _ => self.set_state(e, INVALID, on),
                            }
                        }
                        // A `data-*` attribute, on unless empty or false:
                        // the classes' `data-*:` variants read it here,
                        // their `group-data-*:` ones in its group's nodes.
                        n if n.starts_with("data-") => {
                            let n = &n["data-".len()..];
                            let on = !matches!(value, "" | "false");
                            let attrs = &mut self.els[e as usize].attrs;
                            let prefix = format!("[{n}=");
                            attrs.retain(|a| !a.starts_with(&prefix));
                            match (attrs.binary_search_by(|a| (**a).cmp(n)), on) {
                                (Err(at), true) => attrs.insert(at, n.into()),
                                (Ok(at), false) => drop(attrs.remove(at)),
                                _ => {}
                            }
                            if !value.is_empty() && !value.chars().any(char::is_whitespace) {
                                let equality: Box<str> = format!("[{n}={value}]").into();
                                let at = attrs.binary_search(&equality).unwrap_or_else(|at| at);
                                attrs.insert(at, equality);
                            }
                            self.mark_data_smart(e);
                        }
                        // Mount layer rank (`hud` .. `system`), read by `Tree::order` on root mounts.
                        "layer" => {
                            let rank = match value.trim() {
                                "hud" | "" => 0,
                                "menu" => 1,
                                "modal" => 2,
                                "popover" => 3,
                                "toast" => 4,
                                "tooltip" => 5,
                                "system" => 6,
                                other => {
                                    self.warnings.push(format!(
                                        "node {} is on layer \"{other}\", which is none of hud, menu, modal, popover, toast, tooltip and system: it is drawn on hud, under every other layer, its text in the hud's halo",
                                        self.els[e as usize].node,
                                    ));
                                    0
                                }
                            };
                            if self.els[e as usize].layer != rank {
                                self.els[e as usize].layer = rank;
                                self.ordered = false;
                                self.paint = true;
                                // A root's layer decides the text shadow it inherits.
                                if self.els[e as usize].parent == NONE {
                                    self.reapply(e);
                                }
                            }
                        }
                        // The rest are read by their own heads: roles and
                        // labels by a11y.
                        _ => {}
                    }
                }
                UiOp::Control(op) => {
                    let e = self.op(op.id)?;
                    if op.value.is_some_and(|v| !v.is_finite()) {
                        return Err("a touch control vector must be finite".into());
                    }
                    if self.input.per[e as usize].zone.is_none() {
                        return Err("semantic input needs a touch control".into());
                    }
                    // Never arm a hidden, disabled or modal-blocked control for later.
                    let shown = self.abs.get(e as usize).is_some_and(|a| a.2);
                    if op.value.is_none()
                        || shown && !self.els[e as usize].disabled && self.reachable(e)
                    {
                        self.input.per[e as usize].zone_input = op.value;
                    }
                }
                // listen
                UiOp::Listen(op) => {
                    let e = self.op(op.id)?;
                    let ev = op.event;
                    let on = op.on;
                    if ev == Event::Layout {
                        self.input.per[e as usize].layout = None;
                    }
                    let el = &mut self.els[e as usize];
                    el.listens = if on {
                        el.listens | ev.bit()
                    } else {
                        el.listens & !ev.bit()
                    };
                    let was = el.clickable;
                    el.clickable = el.listens & (Event::Press.bit() | Event::Tap.bit()) != 0;
                    let (node, pressable) = (el.node, el.clickable);
                    self.sem.pressable(node, pressable);
                    if was != pressable {
                        // Answering a press decides whether it squashes.
                        self.restyle(e);
                    }
                }
                // insert
                UiOp::Insert(op) => {
                    let parent = op.parent;
                    let child = self.op(op.child)?;
                    let attached = self.els[child as usize].arena_parent != NONE
                        || self
                            .arena
                            .children(0)
                            .contains(&self.els[child as usize].node);
                    let returning = self.leaving.iter().any(|l| l.0 == child)
                        || self.motion.exiting(self.els[child as usize].node);
                    let before = op.before;
                    let (p, pnode) = match parent {
                        0 => (NONE, 0),
                        id => {
                            let raw_p = self.op(id)?;
                            let p = self.scroll_content_target(raw_p);
                            (p, self.els[p as usize].node)
                        }
                    };
                    if p != NONE {
                        let mut anc = p;
                        while anc != NONE {
                            if anc == child {
                                return Err(format!(
                                    "og.ui: cannot insert node {} into itself or its descendant {}",
                                    op.child, parent
                                ));
                            }
                            anc = self.els[anc as usize].parent;
                        }
                    }
                    let sibling = match before {
                        u32::MAX => None,
                        id => Some(self.op(id)?),
                    };
                    let before = sibling.map(|e| self.els[e as usize].node);
                    // The paragraph it leaves and the one it joins lay out again.
                    self.para_touch(self.els[child as usize].parent);
                    self.set_parent(child, p, sibling);
                    if self.els[child as usize].record.fixed {
                        self.arena.attach(self.els[child as usize].node, 0, None);
                        self.els[child as usize].arena_parent = NONE;
                    } else {
                        let arena_before = if p == NONE {
                            before
                        } else {
                            self.arena_before(p, child)
                        };
                        self.arena
                            .attach(self.els[child as usize].node, pnode, arena_before);
                        self.els[child as usize].arena_parent = p;
                    }
                    self.sync_fixed_subtree(child, true);
                    self.para_touch(child);
                    self.mark_data_subtree(child);
                    let held = self.leaving.iter().any(|l| l.0 == child)
                        && !self.motion.exiting(self.els[child as usize].node);
                    self.leaving.retain(|l| l.0 != child);
                    let el = &self.els[child as usize];
                    self.sem.exiting(el.node, false);
                    if held {
                        // Put back while what is under it exits: they turn back.
                        let mut stack: Vec<u32> = self.els[child as usize].children.clone();
                        while let Some(d) = stack.pop() {
                            let el = &self.els[d as usize];
                            if el.dead {
                                continue;
                            }
                            stack.extend_from_slice(&el.children);
                            if self.motion.exiting(el.node) {
                                self.motion.enter(el.node, &el.record, None);
                            }
                        }
                    }
                    self.ordered = false;
                    self.paint = true;
                    self.reapply(child);
                    if attached && !returning {
                        continue;
                    }
                    // Into a parent already on screen it enters from its
                    // `starting:` record; the first build appears as it is.
                    let shown = match p {
                        NONE => !self.abs.is_empty(),
                        p => self.abs.get(p as usize).is_some_and(|a| a.2),
                    };
                    let wait = if shown {
                        self.handoff(child) + self.cascade(child)
                    } else {
                        0.0
                    };
                    let el = &self.els[child as usize];
                    let from = self.classes.presence(el.class, 0).filter(|_| shown);
                    // One put back while it exits turns back from where it
                    // is, and restyles as a drawn node does.
                    if !self.motion.exiting(el.node) {
                        let el = &mut self.els[child as usize];
                        if el.entering.replace(shown).is_none() {
                            self.entering.push(child);
                        }
                    }
                    let el = &self.els[child as usize];
                    self.motion.enter_after(el.node, &el.record, from, wait);
                    if shown {
                        self.enter_subtree(child, wait);
                        if self.els[child as usize].record.glide.is_some() {
                            self.glide_from(child);
                        }
                    }
                }
                UiOp::SetPoints(op) => {
                    let e = self.op(op.id)?;
                    let line = self.els[e as usize]
                        .line
                        .as_mut()
                        .ok_or("setPoints requires a line")?;
                    if op
                        .points
                        .iter()
                        .any(|p| !p.x.is_finite() || !p.y.is_finite())
                    {
                        return Err("line vertices must be finite".into());
                    }
                    line.points = op.points.iter().flat_map(|p| [p.x, p.y]).collect();
                    self.paint = true;
                }
                UiOp::SetViewBox(op) => {
                    let e = self.op(op.id)?;
                    let view = op.bounds.as_ref().map(|b| [b.x, b.y, b.width, b.height]);
                    if view.is_some_and(|v| {
                        v.iter().any(|n| !n.is_finite()) || v[2] <= 0.0 || v[3] <= 0.0
                    }) {
                        return Err("viewBox needs finite coordinates and positive extents".into());
                    }
                    if let Some(line) = self.els[e as usize].line.as_mut() {
                        line.view = view;
                    } else if let Some(path) = self.els[e as usize].path.as_mut() {
                        path.view = view;
                    } else {
                        return Err("setViewBox requires a line or path".into());
                    }
                    self.paint = true;
                }
                UiOp::SetMaterial(op) => {
                    let e = self.op(op.id)?;
                    self.els[e as usize].material = match &op.material {
                        Some(binding) => {
                            let resolve = self
                                .materials
                                .as_ref()
                                .ok_or("UI materials are unavailable")?;
                            Some(Box::new((binding.clone(), resolve(binding)?)))
                        }
                        None => None,
                    };
                    self.paint = true;
                }
                // remove
                UiOp::Remove(op) => {
                    let child = self.op(op.child)?;
                    self.play_exit_sounds(child);
                    self.para_touch(self.els[child as usize].parent);
                    if self.els[child as usize].record.glide.is_some() {
                        self.left_glide(child);
                    }
                    let el = &self.els[child as usize];
                    // With an `exit:` record it stays drawn, not hit,
                    // until its exit settles.
                    let to = self.classes.presence(el.class, 1);
                    if self.motion.exit(el.node, &el.record, to) || self.exit_under(child) {
                        self.sem.exiting(self.els[child as usize].node, true);
                        self.leaving.push((child, false));
                        self.paint = true;
                        continue;
                    }
                    self.arena.detach(self.els[child as usize].node);
                    self.sync_fixed_subtree(child, false);
                    self.set_parent(child, NONE, None);
                    self.els[child as usize].arena_parent = NONE;
                    self.ordered = false;
                    self.paint = true;
                }
                // release
                UiOp::Release(op) => {
                    let e = self.op(op.id)?;
                    self.para_touch(self.els[e as usize].parent);
                    self.release(e);
                    self.ordered = false;
                    self.paint = true;
                }
                // placeholder: an anchor that takes no room
                UiOp::Placeholder(op) => {
                    let e = self.create(op.id, Kind::Box, false)?;
                    self.sem
                        .create(self.els[e as usize].node, a11y::Kind::Placeholder);
                    self.els[e as usize].hidden = 1;
                    self.inherit(e);
                }
                // strings: a string table the bundle's components import,
                // for the host to register as base strings
                UiOp::Strings(op) => {
                    self.strings.push(op.id.clone());
                }
                UiOp::Refresh(op) => self.refresh_components(op.begin),
            }
        }
        for (e, cue_changed, key_changed) in cue_candidates {
            let el = &self.els[e as usize];
            if el.dead {
                continue;
            }
            let per = &self.input.per[e as usize];
            if per.motion_cue.is_empty() {
                continue;
            }
            let fire = if !per.motion_cue_key.is_empty() {
                key_changed && !matches!(&*per.motion_cue_key, "0" | "false")
            } else {
                cue_changed
            };
            if fire {
                let cue = per.motion_cue.clone();
                // The skin's part may sound and feel it (`feedback: { shake }`).
                self.sound(e, &cue);
                let el = &self.els[e as usize];
                if &*cue == "trauma" {
                    self.add_ui_trauma(0.55);
                } else if let Some(lp) = crate::motion::Loop::cue(&cue) {
                    self.motion.cue(el.node, lp, &el.record.skin);
                    self.paint = true;
                }
            }
        }
        Ok(())
    }

    /// Applies IDL operations in order. A refused op stops
    /// the batch; the ones before it stay applied, and the data contexts
    /// follow them.
    pub fn apply(&mut self, ops: &[UiOp]) -> Result<(), String> {
        let applied = self.apply_ops(ops);
        self.refresh_data();
        applied
    }

    /// The string tables the batches since the last call named, by
    /// bundle id: the host registers each as base strings.
    pub fn take_strings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.strings)
    }

    /// Flushes deferred scroll/layout events and returns the number of queued
    /// events awaiting TS dispatch (published to `FrameHeader::ui_events_pending`).
    pub fn pending_event_count(&mut self) -> usize {
        self.fire_scrolled();
        self.fire_layout();
        self.events.len()
    }

    pub fn take_events(&mut self) -> Vec<og_api::wire::UiFiredEvent> {
        self.fire_scrolled();
        self.fire_layout();
        self.events
            .drain(..)
            .map(|f| og_api::wire::UiFiredEvent {
                id: f.id,
                event: f.event,
                x: f.x,
                y: f.y,
                key: f.key.into(),
                value: f.value.into(),
                bounds: f.bounds,
                scroll: f.scroll,
            })
            .collect()
    }

    /// Whether a host needs to measure before replying to an op batch.
    pub fn has_layout_listeners(&self) -> bool {
        self.els
            .iter()
            .any(|el| !el.dead && el.listens & Event::Layout.bit() != 0)
    }

    /// Report layout, not painted transforms or opacity: a component can
    /// measure before its first paint, including during an opacity entrance.
    fn fire_layout(&mut self) {
        for (e, el) in self.els.iter().enumerate() {
            if el.dead || el.listens & Event::Layout.bit() == 0 {
                continue;
            }
            let mut ancestor = e as u32;
            let mut visible = true;
            while ancestor != NONE {
                let el = &self.els[ancestor as usize];
                visible &=
                    !el.dead && el.hidden == 0 && !el.record.hidden && self.arena.shown(el.node);
                ancestor = el.parent;
            }
            if !visible {
                self.input.per[e].layout = None;
                continue;
            }
            let b = self.arena.box_of(el.node);
            let bounds = [b.x, b.y, b.w, b.h];
            if self.input.per[e].layout == Some(bounds) {
                continue;
            }
            self.input.per[e].layout = Some(bounds);
            let mut event = Fired::at(el.js, Event::Layout, 0.0, 0.0);
            event.bounds = Some(og_api::wire::UiRect {
                x: b.x,
                y: b.y,
                width: b.w,
                height: b.h,
            });
            self.events.push(event);
        }
    }

    /// Applies a direct scalar transform/opacity override (`DirectXf`) without touching
    /// inline styles or Taffy layout. First transform binding reserves a transform slot;
    /// every subsequent update sets `direct_xf_dirty` to take the zero-clone `retable()` path.
    pub(super) fn apply_direct_xf_prop(&mut self, e: u32, name: &str, value: f32) {
        let el = &mut self.els[e as usize];
        let mut changed = false;
        let mut is_xf = false;
        match name {
            "scaleX" => {
                if el.direct_xf.scale_x != value {
                    el.direct_xf.scale_x = value;
                    changed = true;
                }
                is_xf = true;
            }
            "scaleY" => {
                if el.direct_xf.scale_y != value {
                    el.direct_xf.scale_y = value;
                    changed = true;
                }
                is_xf = true;
            }
            "translateX" => {
                if el.direct_xf.tx != value {
                    el.direct_xf.tx = value;
                    changed = true;
                }
                is_xf = true;
            }
            "translateY" => {
                if el.direct_xf.ty != value {
                    el.direct_xf.ty = value;
                    changed = true;
                }
                is_xf = true;
            }
            "rotateRad" => {
                if el.direct_xf.rotate != value {
                    el.direct_xf.rotate = value;
                    changed = true;
                }
                is_xf = true;
            }
            "directOpacity" => {
                let v = value.clamp(0.0, 1.0);
                if el.direct_xf.opacity != v {
                    el.direct_xf.opacity = v;
                    changed = true;
                }
            }
            _ => {}
        }
        if is_xf && !el.has_direct_xf {
            el.has_direct_xf = true;
            self.paint = true;
        } else if changed {
            self.direct_xf_dirty = true;
        }
    }

    fn apply_scalar_prop(&mut self, e: u32, prop: crate::ops_codec::ScalarProp, value: f32) {
        use crate::ops_codec::ScalarProp;
        match prop {
            ScalarProp::Opacity
            | ScalarProp::ScaleX
            | ScalarProp::ScaleY
            | ScalarProp::TranslateX
            | ScalarProp::TranslateY
            | ScalarProp::RotateRad => {
                if !value.is_finite() {
                    return;
                }
                let name = match prop {
                    ScalarProp::Opacity => "directOpacity",
                    ScalarProp::ScaleX => "scaleX",
                    ScalarProp::ScaleY => "scaleY",
                    ScalarProp::TranslateX => "translateX",
                    ScalarProp::TranslateY => "translateY",
                    ScalarProp::RotateRad => "rotateRad",
                    _ => unreachable!(),
                };
                self.apply_direct_xf_prop(e, name, value);
            }
            ScalarProp::Wipe => {
                let props = self.els[e as usize].image.get_or_insert_with(|| {
                    Box::new(super::ImageProps {
                        handle: f64::NAN,
                        ..Default::default()
                    })
                });
                let next = value.is_finite().then(|| value.clamp(0.0, 1.0));
                props.wipe = next;
                let target = next.unwrap_or(1.0);
                if self.els[e as usize].record.skin.image.wipe != target {
                    let mut next_rec = self.els[e as usize].record.clone();
                    next_rec.skin.image.wipe = target;
                    let old = std::mem::replace(&mut self.els[e as usize].record, next_rec);
                    let el = &self.els[e as usize];
                    if el.entering.is_none() {
                        self.motion.restyle(el.node, &old, &el.record);
                    }
                }
                self.paint = true;
            }
            ScalarProp::Hold => {
                self.input.per[e as usize].hold = value;
            }
            ScalarProp::ScrollLeft | ScalarProp::ScrollTop => {
                let axis = usize::from(matches!(prop, ScalarProp::ScrollTop));
                let v = value.is_finite().then_some(value);
                self.els[e as usize].pending_scroll[axis] = v;
                if v.is_some() {
                    self.paint = true;
                }
            }
            ScalarProp::Delay => {
                if self.els[e as usize].effect.is_some() {
                    self.set_effect_delay(e, value);
                }
            }
        }
    }

    fn apply_bool_prop(&mut self, e: u32, prop: crate::ops_codec::BoolProp, on: bool) {
        use crate::ops_codec::BoolProp;
        let node = self.els[e as usize].node;
        self.sem.prop_bool(node, prop, on);
        match prop {
            BoolProp::Disabled => {
                let was = self.els[e as usize].disabled;
                self.els[e as usize].disabled = on;
                self.set_state(e, DISABLED, on);
                if was && !on && self.els[e as usize].entering.is_none() {
                    let cue = self.classes.get("animate-nudge", "");
                    let lp = self.classes.record(cue, 0, 0).motion.animate;
                    if let Some(lp) = lp {
                        let el = &self.els[e as usize];
                        self.motion.cue(el.node, lp, &el.record.skin);
                        self.paint = true;
                    }
                }
            }
            BoolProp::Modal => {
                self.input.per[e as usize].modal = on;
                self.input.modal_els.retain(|&m| m != e);
                if on {
                    self.input.modal_els.push(e);
                }
            }
            BoolProp::Checked => {
                self.set_state(e, CHECKED, on);
                self.set_state(e, INDETERMINATE, false);
            }
            BoolProp::Selected => self.set_state(e, SELECTED, on),
            BoolProp::Expanded => self.set_state(e, EXPANDED, on),
            BoolProp::Busy => self.set_state(e, BUSY, on),
            BoolProp::Invalid => self.set_state(e, INVALID, on),
        }
    }

    /// Decodes and applies a binary `CMD_UI_PATCH_SLICE` (`PatchOp`) payload.
    /// All 11 `ScalarProp`s, all 7 `BoolProp`s, and `<Scroll>` `SetContentClass`
    /// execute directly with zero intermediate string formatting or parsing.
    pub fn apply_patch_bytes(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.scroll_bounds_memo.get_mut().clear();
        use crate::ops_codec::{PatchOp, decode_ops, to_wire_op};
        let v2_ops = decode_ops(bytes)?;
        let mut buffered: Vec<UiOp> = Vec::new();
        for op in v2_ops {
            match op {
                PatchOp::SetScalar { id, prop, value } => {
                    if !buffered.is_empty() {
                        self.apply(&buffered)?;
                        buffered.clear();
                    }
                    let e = self.op(id)?;
                    self.apply_scalar_prop(e, prop, value);
                }
                PatchOp::SetBool { id, prop, value } => {
                    if !buffered.is_empty() {
                        self.apply(&buffered)?;
                        buffered.clear();
                    }
                    let e = self.op(id)?;
                    self.apply_bool_prop(e, prop, value);
                }
                PatchOp::SetContentClass { id, text } => {
                    if !buffered.is_empty() {
                        self.apply(&buffered)?;
                        buffered.clear();
                    }
                    let e = self.op(id)?;
                    self.set_scroll_content_class(e, &text);
                }
                other => buffered.push(to_wire_op(other)),
            }
        }
        if !buffered.is_empty() {
            self.apply(&buffered)?;
        }
        Ok(())
    }
}
