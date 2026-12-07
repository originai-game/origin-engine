//! Rolling number transitions (`transition-count`): extracts a number from
//! a text node's string and rolls the displayed digits smoothly over time.

use super::{Kind, NONE, Tree};

/// A text rolling to a new number ([`Tree::roll`]).
#[derive(Clone, Debug)]
pub(super) struct Count {
    /// The text node.
    pub(super) e: u32,
    from: f64,
    /// What it draws now.
    now: f64,
    to: Number,
    /// The time it started.
    since: f64,
    /// When it last sounded `tick` (`NEG_INFINITY`: not yet).
    ticked: f64,
}

/// The least time between a rolling number's `tick`s (s): a fast roll
/// ticks at this rate rather than once per drawn value.
const TICK_GAP: f64 = 0.05;

/// The one number in a text (`1,250`, `-3.5`, `x12`, `1.2K`, `$2.5M`), how it
/// is written, and where: what a `transition-count` text rolls.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Number {
    /// Unscaled numeric value (`1.2K` -> `1200.0`).
    value: f64,
    /// Bytes before the number (including `-`) and after it (including any
    /// compact magnitude suffix `K`/`k`/`M`/`B`/`T`).
    at: [usize; 2],
    decimals: usize,
    /// The thousands separator it is grouped by, if any.
    group: Option<char>,
    /// Compact magnitude suffix formatting (`Some(true)` uppercase `K/M/B/T`,
    /// `Some(false)` lowercase `k` with `M/B/T`, `None` plain number).
    compact: Option<bool>,
    /// Decimal places to use while rolling in compact (`>= 1000`) notation.
    compact_decimals: usize,
}

/// Parses a standalone compact magnitude suffix (`K`/`k`/`M`/`B`/`T`) at the
/// start of `rest` when not followed by an ASCII letter (so `10ms`, `5km`,
/// `100px` are never misinterpreted as magnitude multipliers).
fn compact_suffix(rest: &str) -> Option<(f64, bool, usize)> {
    let c = rest.chars().next()?;
    let (scale, upper) = match c {
        'K' => (1e3, true),
        'k' => (1e3, false),
        'M' => (1e6, true),
        'B' => (1e9, true),
        'T' => (1e12, true),
        _ => return None,
    };
    let len = c.len_utf8();
    if rest[len..].starts_with(|next: char| next.is_ascii_alphabetic()) {
        return None;
    }
    Some((scale, upper, len))
}

impl Number {
    /// The text's number, if it holds exactly one.
    fn of(text: &str) -> Option<Number> {
        let start = text.find(|c: char| c.is_ascii_digit())?;
        let neg = text[..start].ends_with('-');
        let mut group = None;
        let mut digits = String::new();
        let mut end = start;
        let mut decimals = None::<usize>;
        let b = text.as_bytes();
        let mut i = start;
        while i < text.len() {
            let c = text[i..].chars().next()?;
            if c.is_ascii_digit() {
                digits.push(c);
                if let Some(d) = decimals.as_mut() {
                    *d += 1;
                }
                i += 1;
                end = i;
            } else if (c == ',' || c == '\u{2009}' || c == '\u{202f}')
                && decimals.is_none()
                && text[i + c.len_utf8()..].starts_with(|d: char| d.is_ascii_digit())
            {
                group = Some(c);
                i += c.len_utf8();
            } else if c == '.' && decimals.is_none() && b.get(i + 1).is_some_and(u8::is_ascii_digit)
            {
                digits.push('.');
                decimals = Some(0);
                i += 1;
            } else {
                break;
            }
        }
        let (scale, compact, suffix_len) = match compact_suffix(&text[end..]) {
            Some((s, upper, len)) => (s, Some(upper), len),
            None => (1.0, None, 0),
        };
        let span_end = end + suffix_len;
        if text[span_end..].contains(|c: char| c.is_ascii_digit()) {
            return None;
        }
        let raw: f64 = digits.parse().ok()?;
        let value = raw * scale;
        let dec = decimals.unwrap_or(0);
        Some(Number {
            value: if neg { -value } else { value },
            at: [if neg { start - 1 } else { start }, span_end],
            decimals: if compact.is_some() { 0 } else { dec },
            group,
            compact,
            compact_decimals: if compact.is_some() { dec } else { 0 },
        })
    }

    /// `text`, the one this number was read from, with `v` in its place,
    /// written as it is (stepping cleanly across compact K/M/B/T boundaries).
    fn show(&self, v: f64, text: &str) -> String {
        const SCALES: [f64; 5] = [1.0, 1e3, 1e6, 1e9, 1e12];
        let abs = v.abs();
        let (n, suffix) = if let Some(upper) = self.compact {
            let mut tier = if abs >= 1e12 {
                4
            } else if abs >= 1e9 {
                3
            } else if abs >= 1e6 {
                2
            } else if abs >= 1e3 {
                1
            } else {
                0
            };
            let dec = if tier == 0 {
                self.decimals
            } else {
                self.compact_decimals
            };
            let mut n = format!("{:.*}", dec, abs / SCALES[tier]);
            // Promote to the next magnitude tier when rounding reaches 1000
            // (e.g. `999_990` with 1 decimal formats as `"1.0M"`, never `"1000.0K"`).
            if tier < 4 && n.split_once('.').map_or(n.len(), |(i, _)| i.len()) >= 4 {
                tier += 1;
                let promoted = (abs / SCALES[tier]).max(1.0);
                n = format!("{:.*}", self.compact_decimals, promoted);
            }
            let suffix = match tier {
                4 => "T",
                3 => "B",
                2 => "M",
                1 => {
                    if upper {
                        "K"
                    } else {
                        "k"
                    }
                }
                _ => "",
            };
            (n, suffix)
        } else {
            (format!("{:.*}", self.decimals, abs), "")
        };
        let (int, frac) = n.split_once('.').unwrap_or((&n, ""));
        let mut out = String::with_capacity(text.len() + 6);
        out.push_str(&text[..self.at[0]]);
        if v < 0.0 && n.bytes().any(|d| d != b'0' && d != b'.') {
            out.push('-');
        }
        for (k, d) in int.chars().enumerate() {
            if k > 0
                && (int.len() - k).is_multiple_of(3)
                && suffix.is_empty()
                && let Some(g) = self.group
            {
                out.push(g);
            }
            out.push(d);
        }
        if !frac.is_empty() {
            out.push('.');
            out.push_str(frac);
        }
        out.push_str(suffix);
        out.push_str(&text[self.at[1]..]);
        out
    }
}

impl Tree {
    /// `e`'s text; an image's is its source. In a `transition-count` text
    /// drawn already, a number that changes rolls there on its curve: its
    /// text (what the probe and a screen reader read) is the new one at
    /// once, and what draws counts up or down to it ([`Tree::roll`]).
    pub(super) fn set_text(&mut self, e: u32, text: &str) {
        if self.els[e as usize].kind == Kind::Image {
            return self.set_src(e, text);
        }
        let el = &self.els[e as usize];
        if &*el.text == text {
            return;
        }
        let rolls = el.kind == Kind::Label
            && el.entering.is_none()
            && el.parent != NONE
            && self.els[el.parent as usize].record.count
            && !self.motion.reduced();
        // A number written short (`< 1000`, e.g. `0` or `950`) inherits the
        // previous grouping/compact style while rolling across the 1000
        // threshold; an explicit `>= 1000` target (`1,500` or `1500`) keeps
        // its own format so rolling `"1.2K"` -> `"1,500"` never jumps on rest.
        let active = self
            .counts
            .iter()
            .position(|c| c.e == e)
            .map(|i| self.counts.swap_remove(i));
        let el = &self.els[e as usize];
        let old = Number::of(&el.text);
        let group = old
            .and_then(|n| n.group)
            .or_else(|| active.as_ref().and_then(|c| c.to.group));
        let old_compact = old
            .and_then(|n| n.compact)
            .or_else(|| active.as_ref().and_then(|c| c.to.compact));
        let old_compact_dec = if old.and_then(|n| n.compact).is_some() {
            old.map_or(0, |n| n.compact_decimals)
        } else {
            active.as_ref().map_or(0, |c| c.to.compact_decimals)
        };
        let to = Number::of(text).map(|n| {
            let inherit_fmt = n.value.abs() < 1e3;
            let compact = n
                .compact
                .or(old_compact.filter(|_| inherit_fmt && n.group.is_none()));
            Number {
                group: n.group.or(group.filter(|_| inherit_fmt)),
                compact,
                compact_decimals: if n.compact.is_some() {
                    n.compact_decimals
                } else if compact.is_some() {
                    old_compact_dec
                } else {
                    0
                },
                ..n
            }
        });
        let same = match (old, to) {
            (Some(o), Some(to)) => {
                el.text[..o.at[0]] == text[..to.at[0]] && el.text[o.at[1]..] == text[to.at[1]..]
            }
            _ => false,
        };
        let from = active.map(|c| c.now).or_else(|| old.map(|n| n.value));
        let el = &mut self.els[e as usize];
        el.text.clear();
        el.text.push_str(text);
        match (from, to) {
            (Some(from), Some(to)) if rolls && from != to.value && same => {
                self.counts.push(Count {
                    e,
                    from,
                    now: from,
                    to,
                    since: self.time,
                    ticked: f64::NEG_INFINITY,
                })
            }
            _ => {
                if let Some(leaf) = el.leaf {
                    self.arena.set_text(leaf, text);
                }
            }
        }
        self.para_touch(e);
        self.paint = true;
    }

    /// Draws each rolling number at its place on its text's curve, and
    /// lands it on its text when the curve comes to rest. As the drawn
    /// number changes the text sounds `tick` (its parent's slot's, so
    /// `Count.roll` may restyle it), at most once per [`TICK_GAP`].
    pub(super) fn roll(&mut self) {
        let mut i = 0;
        while i < self.counts.len() {
            let c = &self.counts[i];
            let el = &self.els[c.e as usize];
            let spec = self.els[el.parent as usize].record.motion;
            let (p, rest) = crate::motion::Motion::progress(&spec, (self.time - c.since) as f32);
            let done = rest || el.dead || self.motion.reduced();
            let now = c.from + (c.to.value - c.from) * p as f64;
            let text = if done {
                el.text.clone()
            } else {
                c.to.show(now, &el.text)
            };
            let (parent, leaf) = (el.parent, el.leaf);
            let moved = leaf.is_some_and(|l| self.arena.text_of(l) != Some(&*text));
            if let Some(leaf) = leaf {
                self.arena.set_text(leaf, &text);
            }
            let e = c.e;
            if moved && !done && self.time - c.ticked >= TICK_GAP {
                self.counts[i].ticked = self.time;
                self.sound_with(
                    if parent == NONE { e } else { parent },
                    "tick",
                    Some(p.clamp(0.0, 1.0)),
                );
            }
            self.para_touch(e);
            if done {
                self.counts.swap_remove(i);
            } else {
                self.counts[i].now = now;
                i += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Number;

    #[test]
    fn compact_rounding_promotes_tier_before_showing_1000() {
        let n = Number::of("1.2K").expect("compact");
        assert_eq!(n.show(999_990.0, "1.2K"), "1.0M");
        assert_eq!(n.show(999_940.0, "1.2K"), "999.9K");
        assert_eq!(n.show(999.6, "1.2K"), "1.0K");
        assert_eq!(n.show(999_999_990_000.0, "1.2K"), "1.0T");
    }
}
