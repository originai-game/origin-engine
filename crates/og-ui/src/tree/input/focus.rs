//! Keyboard and gamepad focus, Tab order, roving tabindex, spatial focus
//! navigation, modal focus traps, actions, and per-frame input timers.

use super::*;

impl Tree {
    /// Whether op element `e` takes focus: shown, enabled, reachable, and
    /// a press listener, an input or a `tabIndex`.
    pub(in crate::tree) fn focusable(&self, e: u32) -> bool {
        let el = &self.els[e as usize];
        let Some(p) = self.input.per(e) else {
            return false;
        };
        let carrying = self.input.drag.filter(|d| d.live && d.keys);
        let takes = p.tab != NO_TAB
            || p.input
            || el.clickable
            || !p.drag.is_empty()
            || carrying.is_some_and(|d| !p.drop.is_empty() && self.accepts_drop(e, d.src));
        takes
            && !el.dead
            && el.js != NONE
            && self.abs.get(e as usize).is_some_and(|a| a.2)
            && !self.shown.get(e as usize).is_some_and(|s| s.out)
            && !self.disabled(e)
            && self.reachable(e)
    }

    pub(super) fn focusable_up(&self, e: u32) -> u32 {
        let mut e = e;
        while e != NONE {
            if self.els[e as usize].js != NONE && self.focusable(e) {
                return e;
            }
            e = self.els[e as usize].parent;
        }
        NONE
    }

    /// The op element with the keyboard focus, as its arena node (what
    /// the accessibility tree reports).
    pub fn focused(&self) -> Option<Id> {
        (self.input.focus != NONE).then(|| self.els[self.input.focus as usize].node)
    }

    /// The renderer's id of the focused op node.
    pub fn focused_id(&self) -> Option<u32> {
        (self.input.focus != NONE).then(|| self.els[self.input.focus as usize].js)
    }

    /// `e` is `a` or inside it.
    fn holds(&self, a: u32, mut e: u32) -> bool {
        while e != NONE {
            if e == a {
                return true;
            }
            e = self.els[e as usize].parent;
        }
        false
    }

    /// Moves the keyboard focus to `e` (NONE: nowhere): the old one hears
    /// `blur`, the new one `focus`; `focus:` sits on it, `focus-visible:`
    /// too when the keys moved it, and `focus-within:` on it and around.
    /// What contains them hears it too, as the focus crosses its edge:
    /// `blur` when the focus leaves it for somewhere outside, `focus` when
    /// it comes in from outside (a row hears the focus reach its control).
    pub(super) fn focus(&mut self, e: u32) {
        let old = self.input.focus;
        let visible = self.input.modality == Modality::Keyboard;
        if old == e {
            if e != NONE {
                self.set_state(e, FOCUS_VISIBLE, visible);
            }
            return;
        }
        if old != NONE {
            self.a11y_release(self.els[old as usize].node);
            if self
                .input
                .per(old)
                .is_some_and(|p| p.input && !p.composing.is_empty())
            {
                self.input.per[old as usize].composing.clear();
                self.show_value(old);
            }
            self.set_state(old, FOCUSED, false);
            self.set_state(old, FOCUS_VISIBLE, false);
            let mut a = old;
            while a != NONE {
                self.set_state(a, FOCUS_WITHIN, false);
                a = self.els[a as usize].parent;
            }
            if !self.els[old as usize].dead {
                self.fire(old, OpEvent::Blur, 0.0, 0.0);
            }
            let mut a = self.els[old as usize].parent;
            while a != NONE {
                if !self.els[a as usize].dead && !self.holds(a, e) {
                    self.fire(a, OpEvent::Blur, 0.0, 0.0);
                }
                a = self.els[a as usize].parent;
            }
        }
        self.input.focus = e;
        if e != NONE {
            self.input.focus_lost = None;
        }
        // An `Input`'s caret shows while it has the focus.
        self.paint = true;
        if e != NONE && visible {
            self.reveal(e);
        }
        if e != NONE {
            // Each group around it remembers it.
            let mut g = self.group_of(e);
            while g != NONE {
                self.input.per[g as usize].last = Some(e);
                g = self.group_of(g);
            }
            if let Some(p) = self.input.per.get_mut(e as usize)
                && p.input
            {
                p.caret_at = self.time;
                p.goal_x = None;
            }
            self.set_state(e, FOCUSED, true);
            self.set_state(e, FOCUS_VISIBLE, visible);
            let mut a = e;
            while a != NONE {
                self.set_state(a, FOCUS_WITHIN, true);
                a = self.els[a as usize].parent;
            }
            self.fire(e, OpEvent::Focus, 0.0, 0.0);
            let mut a = self.els[e as usize].parent;
            while a != NONE {
                if !self.holds(a, old) {
                    self.fire(a, OpEvent::Focus, 0.0, 0.0);
                }
                a = self.els[a as usize].parent;
            }
            if self.input.drag.is_some_and(|d| d.live && d.keys) {
                let t = self.drop_up(e);
                let (cx, cy) = self.centre(e);
                self.drag_over(t, cx, cy);
            }
        }
    }

    /// The keys or a pad move the focus to `e`: it takes it and, where it
    /// moved, sounds `focus`, as the control the pointer comes over sounds
    /// `hover`.
    fn move_focus(&mut self, e: u32) {
        let old = self.input.focus;
        self.focus(e);
        if e != NONE && e != old {
            let rise = self.advance_streak();
            self.sound_with(e, "focus", rise);
        }
        // What the pointer rests on is lit no longer: the focus is.
        if !self.input.asleep {
            self.input.asleep = true;
            let (x, y, _) = self.last_pointer;
            self.hover_to(x, y);
        }
    }

    /// Restores focus state bits for checkpoint restore without firing JS
    /// `focus` or `blur` events or mutating focus-memory groups.
    pub(in crate::tree) fn set_focus_silent(&mut self, e: u32, visible: bool) {
        let old = self.input.focus;
        if old != NONE {
            self.set_state(old, FOCUSED, false);
            self.set_state(old, FOCUS_VISIBLE, false);
            let mut a = old;
            while a != NONE {
                self.set_state(a, FOCUS_WITHIN, false);
                a = self.els[a as usize].parent;
            }
        }
        self.input.focus = e;
        if e != NONE {
            self.input.focus_lost = None;
        }
        if e != NONE {
            self.set_state(e, FOCUSED, true);
            self.set_state(e, FOCUS_VISIBLE, visible);
            let mut a = e;
            while a != NONE {
                self.set_state(a, FOCUS_WITHIN, true);
                a = self.els[a as usize].parent;
            }
        }
        self.paint = true;
    }

    /// The Tab stops in Tab order (Rune's `tab_order`): positive
    /// `tabIndex` first by value, then the others in tree order; inside
    /// the top modal while one is open.
    pub(super) fn tab_stops(&mut self) {
        self.order();
        let mut stops = std::mem::take(&mut self.input.stops);
        stops.clear();
        let tab = |t: &Tree, e: u32| t.input.per(e).map_or(NO_TAB, |p| p.tab);
        // Positive `tabIndex` first, sorted (equal ones in tree order: a
        // stable sort, which allocates nothing for the few there are),
        // then the rest in tree order.
        for &e in &self.order {
            if tab(self, e) > 0 && self.focusable(e) {
                stops.push(e);
            }
        }
        stops.sort_by_key(|&e| tab(self, e));
        for &e in &self.order {
            let t = tab(self, e);
            if (t == NO_TAB || t == 0) && self.focusable(e) {
                stops.push(e);
            }
        }
        self.input.stops = stops;
    }

    /// Tab (Shift+Tab with `back`) moves the focus to the next stop,
    /// wrapping (NSH's `tab_stop`), and shows it.
    fn tab(&mut self, back: bool) {
        self.tab_stops();
        self.rove();
        let stops = &self.input.stops;
        let current = stops.iter().position(|&e| e == self.input.focus);
        let next = nsh::tab_stop(current, stops.len(), back, true);
        let e = next.map_or(NONE, |i| stops[i]);
        self.input.modality = Modality::Keyboard;
        self.move_focus(e);
    }

    /// Keeps one stop of each roving group (`focusRoving`) among the Tab
    /// stops, as NSH base's `Roving` makes only one item focusable: the
    /// member with the focus, else its selected, checked or pressed member
    /// (a tab list's, a radio group's), else the one it last had (a
    /// toolbar's), else its first. The arrows still move
    /// among all of them.
    fn rove(&mut self) {
        let mut stops = std::mem::take(&mut self.input.stops);
        let mut keep: Vec<(u32, u32)> = Vec::new();
        let outer = |t: &Tree, e: u32| {
            let (mut g, mut top) = (t.group_of(e), NONE);
            while g != NONE {
                if t.input.per(g).is_some_and(|p| p.roving) {
                    top = g;
                }
                g = t.group_of(g);
            }
            top
        };
        for &e in &stops {
            let g = outer(self, e);
            if g == NONE || keep.iter().any(|k| k.0 == g) {
                continue;
            }
            let members = || stops.iter().copied().filter(|&m| outer(self, m) == g);
            let current = crate::classes::state::SELECTED
                | crate::classes::state::CHECKED
                | crate::classes::state::ARIA_PRESSED;
            let focus = self.input.focus;
            let last = self.input.per(g).and_then(|p| p.last);
            let pick = members()
                .find(|&m| m == focus)
                .or_else(|| {
                    members().find(|&m| self.input.per(m).is_some_and(|p| p.states & current != 0))
                })
                .or_else(|| members().find(|&m| Some(m) == last))
                .unwrap_or(e);
            keep.push((g, pick));
        }
        stops.retain(|&e| {
            let g = outer(self, e);
            g == NONE || keep.iter().any(|k| k.1 == e)
        });
        self.input.stops = stops;
    }

    /// The element's box on screen, as og-ui's navigation reads it.
    pub(super) fn rect(&self, e: u32) -> og_ui_model::Rect {
        let (x, y, _, _) = self.abs[e as usize];
        let node = self.els[e as usize].node;
        let b = self.arena.box_of(node);
        let [x0, y0, x1, y1] = self.screen_bounds(e, x, y, b.w, b.h);
        og_ui_model::Rect {
            x: x0,
            y: y0,
            width: x1 - x0,
            height: y1 - y0,
        }
    }

    /// Whether element `e` hears key `code` with `onKey`: it listens, and
    /// its `keys` list is empty or names the code.
    fn takes_key(&self, e: u32, code: &str) -> bool {
        self.els[e as usize].listens & OpEvent::Key.bit() != 0
            && self
                .input
                .per(e)
                .is_none_or(|p| p.keys.is_empty() || p.keys.split(' ').any(|k| k == code))
    }

    /// Whether element `e` is a range control (`slider` / `spinbutton`), and
    /// if so whether its orientation is vertical (`Some(true)`) or horizontal
    /// (`Some(false)`).
    fn range_control_vertical(&self, e: u32) -> Option<bool> {
        if e == NONE || self.disabled(e) {
            return None;
        }
        if !matches!(
            self.sem.get(self.els[e as usize].node).role,
            Some(Some(accesskit::Role::Slider | accesskit::Role::SpinButton))
        ) {
            return None;
        }
        let vertical = self.els[e as usize]
            .attrs
            .iter()
            .any(|a| &**a == "[orientation=vertical]");
        let key = if vertical { "ArrowUp" } else { "ArrowLeft" };
        self.takes_key(e, key).then_some(vertical)
    }

    /// A d-pad, stick or arrow move (`Up`, `Down`, `Left`, `Right`): the
    /// focus goes to the nearest Tab stop that way, wrapping to the far
    /// end of its row or column (og-ui's FocusFinder rule), and shows.
    /// When a `slider` or `spinbutton` is focused, its primary axis adjusts
    /// its value via `key` so gamepad players can operate horizontal and
    /// vertical sliders and steppers. With nothing focused it lands on the
    /// first stop. Whether a stop took it.
    pub fn nav(&mut self, dir: og_ui_model::UiNav) -> bool {
        self.set_gamepad(true);
        let moved = self.nav_step(dir);
        if moved {
            self.snap_vcursor_to_focus();
        }
        moved
    }

    fn nav_step(&mut self, dir: og_ui_model::UiNav) -> bool {
        self.sync_modals();
        self.settle_autofocus();
        self.tab_stops();
        let Some(&first) = self.input.stops.first() else {
            return false;
        };
        self.input.modality = Modality::Keyboard;
        let f = self.input.focus;
        if f == NONE || !self.input.stops.contains(&f) {
            self.move_focus(first);
            return true;
        }
        if let Some(vertical) = self.range_control_vertical(f) {
            let code = match (vertical, dir) {
                (false, og_ui_model::UiNav::Left) => Some("ArrowLeft"),
                (false, og_ui_model::UiNav::Right) => Some("ArrowRight"),
                (true, og_ui_model::UiNav::Up) => Some("ArrowUp"),
                (true, og_ui_model::UiNav::Down) => Some("ArrowDown"),
                _ => None,
            };
            if let Some(code) = code {
                self.set_state(f, FOCUS_VISIBLE, true);
                let mut ev = Fired::at(self.els[f as usize].js, OpEvent::Key, 0.0, 0.0);
                ev.key = code.into();
                self.events.push(ev);
                return true;
            }
        }
        let to = self.step(f, dir);
        match to {
            Some(e) => self.move_focus(e),
            None => self.set_state(f, FOCUS_VISIBLE, true),
        }
        true
    }

    /// The focus group `e` is in (its nearest `focusGroup` ancestor; NONE
    /// none).
    pub(super) fn group_of(&self, e: u32) -> u32 {
        let mut g = self.els[e as usize].parent;
        while g != NONE {
            if self.input.per(g).is_some_and(|p| p.group.is_some()) {
                return g;
            }
            g = self.els[g as usize].parent;
        }
        NONE
    }

    /// Where a move `dir` from stop `f` lands (og-ui's focus groups): in a
    /// group, among its members first; at its edge a wrapping group goes
    /// round inside itself, any other leaves for the group around it (the
    /// whole surface last, which does not wrap). Outside any group the
    /// move wraps to the far end of its row or column. Coming into a group
    /// that remembers lands on its last member.
    fn step(&mut self, f: u32, dir: og_ui_model::UiNav) -> Option<u32> {
        let dir_idx = match dir {
            og_ui_model::UiNav::Up => Some(0),
            og_ui_model::UiNav::Down => Some(1),
            og_ui_model::UiNav::Left => Some(2),
            og_ui_model::UiNav::Right => Some(3),
            _ => None,
        };
        if let (Some(idx), Some(p)) = (dir_idx, self.input.per(f)) {
            let link = &*p.focus_next[idx];
            if !link.is_empty()
                && let Some(&target) = self.input.stops.iter().find(|&&e| {
                    e != f
                        && self
                            .input
                            .per(e)
                            .is_some_and(|tp| &*tp.name == link || &*tp.agent_id == link)
                })
            {
                return Some(self.enter_groups(target, f));
            }
        }
        let from = self.rect(f);
        let (fx, fy) = from.center();
        // A move that went back the other way is a wrap.
        let ahead = |r: &og_ui_model::Rect| {
            let (cx, cy) = r.center();
            match dir {
                og_ui_model::UiNav::Down => cy > fy,
                og_ui_model::UiNav::Up => cy < fy,
                og_ui_model::UiNav::Right => cx > fx,
                _ => cx < fx,
            }
        };
        let mut level = self.group_of(f);
        let grouped = level != NONE;
        let mut cands = std::mem::take(&mut self.input.cands);
        let to = loop {
            cands.clear();
            for &e in &self.input.stops {
                if e != f && (level == NONE || self.within(e, level)) {
                    cands.push((u64::from(e), self.rect(e)));
                }
            }
            let hit = crate::nav::neighbour(&from, &cands, dir).map(|k| k as u32);
            let rect = |e: u32| cands.iter().find(|c| c.0 == u64::from(e)).map(|c| c.1);
            match hit {
                Some(e) if rect(e).is_some_and(|r| ahead(&r)) => break Some(e),
                Some(e) if level == NONE && !grouped => break Some(e),
                Some(e)
                    if level != NONE
                        && self.input.per(level).is_some_and(|p| p.group == Some(true)) =>
                {
                    break Some(e);
                }
                _ if level == NONE => break None,
                _ => level = self.group_of(level),
            }
        };
        self.input.cands = cands;
        to.map(|k| self.enter_groups(k, f))
    }

    /// A move's landing `k` from `f`: coming into a group that remembers
    /// (the outermost one entered) goes to its last member instead.
    fn enter_groups(&self, k: u32, f: u32) -> u32 {
        let mut pick = k;
        let mut g = self.group_of(k);
        while g != NONE && !self.within(f, g) {
            if let Some(p) = self.input.per(g)
                && p.memory
                && let Some(last) = p.last
                && self.input.stops.contains(&last)
                && self.within(last, g)
            {
                pick = last;
            }
            g = self.group_of(g);
        }
        pick
    }

    /// A key went down (its `KeyboardEvent.code`): Tab moves the focus,
    /// Enter or Space presses the focused control (NSH's
    /// `presses_focused_control`), and the focused element, or the
    /// nearest around it that listens, hears `key` with the code. Whether
    /// an op node took it.
    pub fn key(&mut self, code: &str, shift: bool, ctrl: bool, alt: bool, meta: bool) -> bool {
        self.set_gamepad(false);
        self.sync_modals();
        self.settle_autofocus();
        if code == "Tab" && !(ctrl || alt || meta) {
            self.tab(shift);
            return true;
        }
        if ((code == "F10" && shift) || code == "ContextMenu")
            && !(ctrl || alt || meta)
            && self.context_menu_key()
        {
            return true;
        }
        // A selected text copies, or selects all of itself.
        if self.editing().is_none() && self.select_key(code, (ctrl || meta) && !alt) {
            return true;
        }
        // The focused `Input` edits with its keys (arrows across its text
        // included); the game's shortcuts with Control, Alt or Command
        // pass on.
        if let Some(e) = self.editing() {
            let cmd = (ctrl || meta) && !alt;
            if cmd && code == "KeyA" {
                let p = &mut self.input.per[e as usize];
                p.anchor = 0;
                p.caret = p.value.len();
                self.paint = true;
                return true;
            }
            if cmd && matches!(code, "KeyC" | "KeyX") {
                let p = &mut self.input.per[e as usize];
                let (start, end) = p.selection_range();
                if start < end {
                    if !p.secret {
                        self.input.copied = Some(p.value[start..end].to_owned());
                    }
                    if code == "KeyX" && !p.read_only {
                        p.composing.clear();
                        self.remember(e, Edit::Other);
                        let p = &mut self.input.per[e as usize];
                        p.value.replace_range(start..end, "");
                        p.caret = start;
                        p.anchor = start;
                        self.edited(e);
                    }
                }
                return true;
            }
            // Undo, and redo with Shift (or Ctrl+Y); the text's own.
            if cmd && (code == "KeyZ" || code == "KeyY" && ctrl) {
                self.undo(e, shift || code == "KeyY");
                return true;
            }
            if !(ctrl || alt || meta)
                && matches!(code, "ArrowUp" | "ArrowDown")
                && self.input.per[e as usize].multiline
            {
                self.line_key(e, code == "ArrowDown", shift);
                return true;
            }
            if !(ctrl || alt || meta)
                && matches!(code, "Enter" | "NumpadEnter")
                && self.input.per[e as usize].multiline
            {
                self.type_text("\n");
                return true;
            }
            let word = (ctrl || alt) && !meta;
            if (!ctrl && !alt && !meta || word) && self.edit_key(e, code, shift, word) {
                return true;
            }
        }
        let dir = match code {
            "ArrowUp" => Some(og_ui_model::UiNav::Up),
            "ArrowDown" => Some(og_ui_model::UiNav::Down),
            "ArrowLeft" => Some(og_ui_model::UiNav::Left),
            "ArrowRight" => Some(og_ui_model::UiNav::Right),
            _ => None,
        };
        // An arrow moves the focus, unless the focused node takes keys
        // itself (a slider, a list): then it hears the arrow instead. For
        // range controls (`slider` / `spinbutton`), the cross axis still
        // moves focus between controls while the primary axis adjusts value.
        let cross_axis = self
            .range_control_vertical(self.input.focus)
            .is_some_and(|vert| {
                if vert {
                    matches!(
                        dir,
                        Some(og_ui_model::UiNav::Left | og_ui_model::UiNav::Right)
                    )
                } else {
                    matches!(dir, Some(og_ui_model::UiNav::Up | og_ui_model::UiNav::Down))
                }
            });
        let own = self.input.focus != NONE && self.takes_key(self.input.focus, code) && !cross_axis;
        if let Some(dir) = dir
            && !own
            && !(shift || ctrl || alt || meta)
        {
            return self.nav_step(dir);
        }
        let f = self.input.focus;
        if f == NONE {
            return false;
        }
        let mods = nsh_input::keymap::Modifiers {
            shift,
            ctrl,
            alt,
            cmd: meta,
        };
        // A carried node: Escape puts it back, Enter or Space puts it down
        // (or picks the focused one up).
        let plain = !(shift || ctrl || alt || meta);
        if plain && code == "Escape" && self.a11y_release(self.els[f as usize].node) {
            return true;
        }
        if plain && code == "Escape" && self.input.drag.is_some_and(|d| d.live) {
            self.put_down(NONE, 0.0, 0.0);
            return true;
        }
        if shift
            && !(ctrl || alt || meta)
            && matches!(code, "Enter" | "NumpadEnter" | "Space")
            && self.carry_or_grab(f, true)
        {
            self.input.keyed = true;
            return true;
        }
        if plain && matches!(code, "Enter" | "NumpadEnter" | "Space") && self.carry(f) {
            self.input.keyed = true;
            return true;
        }
        let press = match code {
            "Enter" | "NumpadEnter" => Some(nsh_input::keymap::Key::Enter),
            "Space" => Some(nsh_input::keymap::Key::Char(' ')),
            _ => None,
        };
        if let Some(k) = press
            && nsh::presses_focused_control(k, mods)
            && self.els[f as usize].clickable
            && !self.input.per(f).is_some_and(|p| p.input)
        {
            if self.input.modality != Modality::Keyboard {
                self.input.modality = Modality::Keyboard;
                self.set_state(f, FOCUS_VISIBLE, true);
            }
            self.press_or_hold(f, HoldSource::Key(code.into()));
            self.input.keyed = true;
            return true;
        }
        let mut l = f;
        while l != NONE {
            let el = &self.els[l as usize];
            if !el.dead && el.js != NONE && self.takes_key(l, code) {
                break;
            }
            l = el.parent;
        }
        if l == NONE {
            return false;
        }
        let mut ev = Fired::at(self.els[l as usize].js, OpEvent::Key, 0.0, 0.0);
        ev.key = code.into();
        self.events.push(ev);
        true
    }

    /// A key was released: ends any active keyboard hold started by `code`.
    pub fn key_up(&mut self, code: &str) {
        if let Some(h) = &self.input.holding
            && matches!(&h.source, HoldSource::Key(k) if &**k == code)
        {
            let e = h.e;
            let done = h.done;
            self.input.holding = None;
            if !self.els[e as usize].dead {
                self.set_state(e, PRESSED, false);
                if !done {
                    self.fire_value(e, OpEvent::Hold, "0");
                }
            }
        }
    }

    /// An input action fired (`confirm`, `back`, a game's own): the
    /// focused element, or the nearest around it whose `actions` list it,
    /// hears `action` with its name; else, inside the top modal, the
    /// modal or what in it lists it. `confirm` on a focused control that
    /// no one around lists presses it, unless its key did this frame.
    /// Whether an op node took it.
    pub fn action(&mut self, name: &str) -> bool {
        self.action_from(name, !self.input.keyed)
    }

    /// Like [`Tree::action`], with an explicit `from_gamepad` flag so keyboard
    /// UI actions (`Escape`, `Q`/`E`, `X`) never spuriously switch the tree
    /// into gamepad mode.
    pub fn action_from(&mut self, name: &str, from_gamepad: bool) -> bool {
        if from_gamepad {
            self.set_gamepad(true);
        }
        self.sync_modals();
        self.settle_autofocus();
        // `confirm` picks a non-clickable focused draggable up or puts a
        // carried node down; `grab`/`pickUp` explicitly picks up a draggable
        // ancestor even when the focused child is clickable; `back` puts it back.
        let f = self.input.focus;
        if name == "back" && f != NONE && self.a11y_release(self.els[f as usize].node) {
            return true;
        }
        if matches!(name, "grab" | "pickUp")
            && f != NONE
            && !self.input.keyed
            && self.carry_or_grab(f, true)
        {
            return true;
        }
        if name == "confirm" && f != NONE && !self.input.keyed && self.carry(f) {
            return true;
        }
        if name == "back" && self.input.drag.is_some_and(|d| d.live) {
            self.put_down(NONE, 0.0, 0.0);
            return true;
        }
        // An element with `hold > 0` and matching `holdAction` claims the action
        // and runs its timed hold progress (focus chain first, then visible tree).
        let matches_hold = |p: Option<&Per>| {
            p.is_some_and(|p| p.hold > 0.0 && !p.hold_action.is_empty() && &*p.hold_action == name)
        };
        let mut he = match self.input.focus {
            NONE => self.input.modals.last().map_or(NONE, |m| m.0),
            f => f,
        };
        while he != NONE {
            let el = &self.els[he as usize];
            if !el.dead
                && el.js != NONE
                && !self.disabled(he)
                && self.reachable(he)
                && matches_hold(self.input.per(he))
            {
                self.press_or_hold(he, HoldSource::Action(name.into()));
                return true;
            }
            he = el.parent;
        }
        self.order();
        if let Some(target) = self.order.iter().copied().find(|&e| {
            let el = &self.els[e as usize];
            !el.dead
                && el.js != NONE
                && !self.disabled(e)
                && self.reachable(e)
                && !self.shown.get(e as usize).is_some_and(|s| s.out)
                && matches_hold(self.input.per(e))
        }) {
            self.press_or_hold(target, HoldSource::Action(name.into()));
            return true;
        }
        let lists = |p: Option<&Per>| p.is_some_and(|p| p.actions.split(' ').any(|a| a == name));
        let from = match self.input.focus {
            NONE => self.input.modals.last().map_or(NONE, |m| m.0),
            f => f,
        };
        let mut e = from;
        while e != NONE {
            let el = &self.els[e as usize];
            if !el.dead && el.js != NONE && lists(self.input.per(e)) {
                let mut ev = Fired::at(el.js, OpEvent::Action, 0.0, 0.0);
                ev.key = name.into();
                self.events.push(ev);
                if matches!(name, "confirm" | "back") {
                    self.sound(e, name);
                }
                return true;
            }
            e = el.parent;
        }
        let f = self.input.focus;
        if name == "confirm" && f != NONE && self.els[f as usize].clickable {
            if !self.input.keyed {
                self.input.modality = Modality::Keyboard;
                self.set_state(f, FOCUS_VISIBLE, true);
                self.input.confirming = self.input.per(f).is_none_or(|p| p.hold <= 0.0);
                self.press_or_hold(f, HoldSource::Confirm);
            }
            return true;
        }
        // No one around the focus lists it and it pressed nothing: the
        // first in the top modal that lists it hears it, so a screen's own
        // `back` holds wherever the focus is in it, or with none.
        if let Some(&(m, _)) = self.input.modals.last() {
            self.order();
            let heard = self.order.iter().copied().find(|&e| {
                let el = &self.els[e as usize];
                !el.dead
                    && el.js != NONE
                    && !self.shown.get(e as usize).is_some_and(|s| s.out)
                    && lists(self.input.per(e))
                    && self.within(e, m)
            });
            if let Some(e) = heard {
                let mut ev = Fired::at(self.els[e as usize].js, OpEvent::Action, 0.0, 0.0);
                ev.key = name.into();
                self.events.push(ev);
                if matches!(name, "confirm" | "back") {
                    self.sound(e, name);
                }
                return true;
            }
        }
        false
    }

    /// The stop modal `m` first focuses, of the stops just made: the one it
    /// last held where it remembers (`focusMemory`: a screen shown again
    /// after the one over it closed returns to the row it was left on),
    /// else its first.
    fn modal_first(&self, m: u32) -> Option<u32> {
        let stops = &self.input.stops;
        self.input
            .per(m)
            .filter(|p| p.memory)
            .and_then(|p| p.last)
            .filter(|l| stops.contains(l) && self.within(*l, m))
            .or_else(|| stops.first().copied())
    }

    /// An `autofocus` node takes the focus once it shows, or gives it to
    /// its first stop where it takes none itself. Run before a
    /// frame's keys, actions and moves as well as at its end, so a focus a
    /// handler asked for at one tick boundary (a list's Home) holds for the
    /// next frame's Enter, not the frame after.
    fn settle_autofocus(&mut self) {
        let mut k = 0;
        while k < self.input.autofocus.len() {
            let e = self.input.autofocus[k];
            if self.els[e as usize].dead {
                self.input.autofocus.swap_remove(k);
            } else if let Some(to) = self.autofocus_target(e) {
                self.input.autofocus.swap_remove(k);
                if self.input.pad {
                    self.input.modality = Modality::Keyboard;
                }
                self.focus(to);
            } else {
                k += 1;
            }
        }
    }

    /// What an `autofocus` node `e` gives the focus to: itself where it
    /// takes it, else the first stop inside it (a menu page's list asks for
    /// its first row, whichever that is), `None` while neither shows.
    fn autofocus_target(&mut self, e: u32) -> Option<u32> {
        if self.focusable(e) {
            return Some(e);
        }
        self.tab_stops();
        let stops = &self.input.stops;
        stops.iter().copied().find(|&s| s != e && self.within(s, e))
    }

    /// The frame's input ended: what a key consumed is forgotten.
    ///
    /// `confirm`: the `confirm` action is down (a hold it began goes on
    /// while it is). Here a still finger's long press comes due, a hold
    /// moves on, completes or lets go, and a fling coasts.
    pub fn input_done(&mut self, confirm: bool) {
        self.input_done_with(&|a| a == "confirm" && confirm, None);
    }

    /// Like [`Tree::input_done`], with arbitrary held-action lookup and the
    /// currently held keyboard key codes so keyboard holds (`Enter`/`Space`)
    /// and custom `holdAction` controls stay alive without requiring `"confirm"`.
    pub fn input_done_with(
        &mut self,
        action_down: &dyn Fn(&str) -> bool,
        keys_held: Option<&[&str]>,
    ) {
        self.input.keyed = false;
        let now = self.time;
        self.settle_autofocus();
        // A long press: the finger stayed within the slop.
        if let Some(f) = &self.input.finger
            && f.mode == Touch::Pending
            && now >= f.due
        {
            let (x, y) = f.origin;
            self.chain_at(x, y);
            let l = self
                .input
                .chain
                .iter()
                .copied()
                .find(|&e| self.els[e as usize].listens & OpEvent::LongPress.bit() != 0);
            if let Some(l) = l {
                self.fire(l, OpEvent::LongPress, x, y);
                self.cancel_press();
                if let Some(f) = &mut self.input.finger {
                    f.mode = Touch::Long;
                }
            }
        }
        // All input sources use the same hold timer. Assistive activation
        // keeps it alive until release, focus loss or completion.
        if let Some(h) = &self.input.holding {
            let (e, start, source, done) = (h.e, h.start, h.source.clone(), h.done);
            let held = match &source {
                HoldSource::Confirm => action_down("confirm") && self.input.focus == e,
                HoldSource::Key(code) => {
                    self.input.focus == e
                        && match keys_held {
                            Some(held) => held.contains(&&**code),
                            None => action_down("confirm"),
                        }
                }
                HoldSource::Action(act) => action_down(act),
                HoldSource::Pointer => {
                    self.input.held.as_ref().is_some_and(|p| p.e == e)
                        && self.input.per(e).is_some_and(|p| p.states & PRESSED != 0)
                }
                HoldSource::Assistive => self.input.focus == e && self.focusable(e),
            };
            let owns_pressed = matches!(
                source,
                HoldSource::Key(_) | HoldSource::Action(_) | HoldSource::Assistive
            );
            let dur = self.input.per(e).map_or(0.0, |p| p.hold);
            if !held
                || self.els[e as usize].dead
                || self.disabled(e)
                || !self.reachable(e)
                || dur <= 0.0
            {
                self.input.holding = None;
                if owns_pressed && !self.els[e as usize].dead {
                    self.set_state(e, PRESSED, false);
                }
                if !done && !self.els[e as usize].dead {
                    self.fire_value(e, OpEvent::Hold, "0");
                }
            } else if !done {
                let t = ((now - start) as f32 / dur.max(f32::EPSILON)).min(1.0);
                if t >= 1.0 {
                    self.fire_value(e, OpEvent::Hold, "1");
                    self.click(e, 0.0, 0.0, false);
                    if source == HoldSource::Assistive {
                        self.input.holding = None;
                        self.set_state(e, PRESSED, false);
                    } else if let Some(h) = &mut self.input.holding {
                        h.done = true;
                        if owns_pressed {
                            self.set_state(e, PRESSED, false);
                        }
                    }
                } else {
                    let mut buf = [0u8; 8];
                    let text = progress(t, &mut buf);
                    self.fire_value(e, OpEvent::Hold, text);
                }
            }
        }
        // A fling coasts (Rune's exact exponential decay) until it stops
        // or meets its scroller's end.
        if let Some((e, v, last)) = self.input.fling {
            let dt = (now - last) as f32;
            if dt > 0.0 {
                let decay = og_core::math::exp(-SCROLL_DECAY * dt);
                let mut next = [0.0; 2];
                for k in 0..2 {
                    let h = k == 0;
                    let by = v[k] * (1.0 - decay) / SCROLL_DECAY;
                    if self.scroller(e) && self.scroll_to(e, h, self.scroll_at(e, h) + by) {
                        next[k] = v[k] * decay;
                    }
                }
                self.input.fling = next.iter().any(|v| v.abs() > 1.0).then_some((e, next, now));
            }
        }
    }

    /// Whether a hold, a fling or a finger's long press is under way:
    /// the host runs [`Tree::input_done`] each frame while it is.
    pub fn input_busy(&self) -> bool {
        self.input.holding.is_some() || self.input.fling.is_some() || self.input.finger.is_some()
    }

    /// The modals that opened and closed since the last input (Rune's
    /// `sync_modals`): a closed top hands focus back to what had it
    /// before it opened; one that opened takes the focus to its first
    /// Tab stop, else itself, and drops the press the pointer held.
    pub(in crate::tree) fn sync_modals(&mut self) {
        let live = |t: &Tree, m: u32| {
            let el = &t.els[m as usize];
            !el.dead
                && t.abs.get(m as usize).is_some_and(|a| a.2)
                && !t.shown.get(m as usize).is_some_and(|s| s.out)
                && t.input.per(m).is_some_and(|p| p.modal)
        };
        while let Some(&(m, restore)) = self.input.modals.last() {
            if live(self, m) {
                break;
            }
            self.input.modals.pop();
            let inside = self.input.focus != NONE && self.within(self.input.focus, m);
            if inside || self.input.focus == NONE {
                // A modal now showing that has yet to open takes the focus
                // itself as it does (to what it remembers): the focus is
                // not sent to the first stop on the way.
                let opening = self
                    .input
                    .modal_els
                    .iter()
                    .any(|&o| live(self, o) && !self.input.modals.iter().any(|l| l.0 == o));
                let back = if restore != NONE && self.focusable(restore) {
                    restore
                } else if self.input.modality == Modality::Keyboard && !opening {
                    self.tab_stops();
                    match self.input.modals.last() {
                        Some(&(top, _)) => self.modal_first(top),
                        None => self.input.stops.first().copied(),
                    }
                    .unwrap_or(NONE)
                } else {
                    NONE
                };
                self.focus(back);
            }
        }
        // A focus that went (released, hidden, disabled, behind a modal)
        // recovers to the nearest surviving stop (preferring its focusGroup)
        // when navigating by keyboard or gamepad, rather than dropping to NONE.
        let lost_info = if self.input.focus != NONE && !self.focusable(self.input.focus) {
            let lost = self.input.focus;
            let (lx, ly) = self.rect(lost).center();
            let lost_group = self.group_of(lost);
            Some((lost, lx, ly, lost_group))
        } else if self.input.focus == NONE
            && let Some(([lx, ly], lost_group)) = self.input.focus_lost.take()
        {
            Some((NONE, lx, ly, lost_group))
        } else {
            None
        };
        if let Some((lost, lx, ly, lost_group)) = lost_info {
            let recover = if self.input.modality == Modality::Keyboard || self.input.pad {
                self.tab_stops();
                let nearest_in = |only_group: u32| -> Option<u32> {
                    let mut best: Option<(f32, u32)> = None;
                    for &e in &self.input.stops {
                        if e == lost {
                            continue;
                        }
                        if only_group != NONE && !self.within(e, only_group) {
                            continue;
                        }
                        let (cx, cy) = self.rect(e).center();
                        let d2 = (cx - lx) * (cx - lx) + (cy - ly) * (cy - ly);
                        if best.is_none_or(|(bd, _)| d2 < bd) {
                            best = Some((d2, e));
                        }
                    }
                    best.map(|(_, e)| e)
                };
                (if lost_group != NONE && !self.els[lost_group as usize].dead {
                    nearest_in(lost_group)
                } else {
                    None
                })
                .or_else(|| nearest_in(NONE))
                .unwrap_or(NONE)
            } else {
                NONE
            };
            self.focus(recover);
        }
        // Inner modals left under the top one's close are dropped too; pass
        // their return-focus target upward so closing the top modal still
        // restores focus to what preceded the dropped inner modal.
        let mut k = 0;
        while k < self.input.modals.len() {
            if live(self, self.input.modals[k].0) {
                k += 1;
            } else {
                let (dead_m, dead_restore) = self.input.modals.remove(k);
                if let Some(&(_, next_restore)) = self.input.modals.get(k)
                    && (next_restore == NONE || self.within(next_restore, dead_m))
                {
                    self.input.modals[k].1 = dead_restore;
                }
            }
        }
        for i in 0..self.input.modal_els.len() {
            let m = self.input.modal_els[i];
            if !live(self, m) || self.input.modals.iter().any(|l| l.0 == m) {
                continue;
            }
            self.input.modals.push((m, self.input.focus));
            if let Some(h) = self.input.held.take() {
                self.set_state(h.e, PRESSED, false);
            }
            self.input.capture = NONE;
            self.tab_stops();
            let first = self.modal_first(m).unwrap_or(m);
            if self.input.pad {
                self.input.modality = Modality::Keyboard;
            }
            // An `autofocus` node in it waits to take it instead.
            let wants = self.input.autofocus.iter().any(|&a| self.within(a, m));
            if !wants {
                self.focus(first);
            }
            self.input.modal_wait = m;
        }
        // The top modal's first focus: owed until a stop in it holds the
        // focus. Its content may not have shown when it opened (a screen
        // enters after the one it replaces has left), and a modal with no
        // focus leaves a pad and the keys with nothing to act on.
        let m = self.input.modal_wait;
        if m != NONE {
            let f = self.input.focus;
            if self.input.modals.last().is_none_or(|l| l.0 != m)
                || (f != NONE && f != m && self.within(f, m))
            {
                self.input.modal_wait = NONE;
            } else if !self.input.autofocus.iter().any(|&a| self.within(a, m)) {
                self.tab_stops();
                if let Some(first) = self.modal_first(m) {
                    self.input.modal_wait = NONE;
                    self.focus(first);
                }
            }
        }
    }
}
