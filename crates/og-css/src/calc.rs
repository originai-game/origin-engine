//! CSS Values 4 math functions: `calc()`, `min()`, `max()` and `clamp()`,
//! reduced once their `var()`s are substituted (at cook for a constant
//! value, when the element resolves for one that reads a variable, such as
//! a bound `style:--fill`).
//!
//! As in browsers, a length reduces to a linear sum of its `%`, `px` and
//! `em` terms: `calc(100% - 12px)` stays `calc(100% - 12px)`, and layout
//! resolves the percentage against the basis it already has. The other
//! functions of CSS Values 4 §10 (stepped
//! values, trigonometry, exponents and signs) evaluate here; `min()`,
//! `max()`, `clamp()`, `round()`, `mod()`, `rem()`, `abs()` and `hypot()`
//! whose length arguments mix `%` with px stay functions for layout.

/// A sum of terms, each a coefficient of a canonical unit: lengths in
/// `%`, `px` and `em`, times in `ms`, angles in `deg`, `""` for a plain
/// number. Terms are kept in [`ORDER`] and are never empty.
#[derive(Clone, Debug, PartialEq)]
enum Dim {
    Sum(Vec<(&'static str, f64)>),
    /// A `min()`, `max()` or `clamp()` of length sums in more than one unit,
    /// left for layout.
    Fn(&'static str, Vec<Vec<(&'static str, f64)>>),
}

const UNITS: &[(&str, &str, f64)] = &[
    ("px", "px", 1.0),
    ("%", "%", 1.0),
    ("em", "em", 1.0),
    // CSS Values 4 §6.2: the physical units at 96px to the inch.
    ("cm", "px", 96.0 / 2.54),
    ("mm", "px", 96.0 / 25.4),
    ("Q", "px", 96.0 / 101.6),
    ("in", "px", 96.0),
    ("pt", "px", 96.0 / 72.0),
    ("pc", "px", 16.0),
    ("ms", "ms", 1.0),
    ("s", "ms", 1000.0),
    ("deg", "deg", 1.0),
    ("grad", "deg", 0.9),
    ("rad", "deg", 180.0 / std::f64::consts::PI),
    ("turn", "deg", 360.0),
    ("x", "dppx", 1.0),
    ("dppx", "dppx", 1.0),
    ("dpi", "dppx", 1.0 / 96.0),
    ("dpcm", "dppx", 2.54 / 96.0),
    ("", "", 1.0),
];

/// What one physical unit is worth in px (`None`: not a physical unit).
pub fn physical(unit: &str) -> Option<f64> {
    UNITS
        .iter()
        .find(|(w, c, _)| *w == unit && *c == "px" && *w != "px")
        .map(|&(_, _, k)| k)
}

/// The order a sum's terms are written in.
const ORDER: [&str; 7] = ["%", "px", "em", "ms", "deg", "dppx", ""];

const FUNCTIONS: [&str; 23] = [
    "calc", "min", "max", "clamp", "round", "mod", "rem", "abs", "sign", "sin", "cos", "tan",
    "asin", "acos", "atan2", "atan", "pow", "sqrt", "hypot", "log", "exp", "progress", "random",
];

/// Math functions over lengths whose result layout can still evaluate
/// when their arguments mix `%` with px (`Size::Calc`).
const LAYOUT_FUNCTIONS: [&str; 11] = [
    "min",
    "max",
    "clamp",
    "round",
    "round-up",
    "round-down",
    "round-to-zero",
    "mod",
    "rem",
    "abs",
    "hypot",
];

fn is_length(unit: &str) -> bool {
    matches!(unit, "%" | "px" | "em" | "size")
}

/// `text` with every math function reduced to its value (`calc(0.5 *
/// 100%)` → `50%`, `calc(100% - 2 * 6px)` → `calc(100% - 12px)`). Other
/// text is unchanged.
pub fn reduce(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((at, name)) = next_function(rest) {
        // A relative colour's channels read its origin's (`calc(h + 180)`
        // in `oklch(from var(--accent) …)`): the colour reduces them.
        if let Some((start, close)) = relative_colour(rest)
            && start < at
        {
            out.push_str(&rest[..=close]);
            rest = &rest[close + 1..];
            continue;
        }
        out.push_str(&rest[..at]);
        let open = at + name.len();
        let close = closing(rest, open).ok_or_else(|| format!("{name}( is not closed"))?;
        let body = &rest[open + 1..close];
        // `anchor()` and `anchor-size()` read other elements' boxes:
        // layout resolves their math (CSS Anchor Positioning 1 §4).
        if body.contains("anchor(") || body.contains("anchor-size(") {
            out.push_str(&rest[at..=close]);
            rest = &rest[close + 1..];
            continue;
        }
        let mut p = Parser {
            s: body.as_bytes(),
            i: 0,
        };
        let value = p.function(name)?;
        out.push_str(&format(&value));
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// The first relative colour in `s` (`oklch(from …)`): where its name
/// starts, and its `)`.
fn relative_colour(s: &str) -> Option<(usize, usize)> {
    const COLOURS: [&str; 11] = [
        "rgb", "rgba", "hsl", "hsla", "hwb", "lab", "lch", "oklab", "oklch", "color", "alpha",
    ];
    let mut from = 0;
    while let Some(open) = s[from..].find('(').map(|i| from + i) {
        let name = s[..open]
            .bytes()
            .rev()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'-')
            .count();
        let start = open - name;
        let origin = s[open + 1..].trim_start().strip_prefix("from");
        if COLOURS
            .iter()
            .any(|c| s[start..open].eq_ignore_ascii_case(c))
            && origin.is_some_and(|r| r.starts_with(char::is_whitespace))
        {
            return Some((start, closing(s, open)?));
        }
        from = open + 1;
    }
    None
}

/// The first math function in `s`: where its name starts, and the name.
fn next_function(s: &str) -> Option<(usize, &'static str)> {
    let b = s.as_bytes();
    // Every value the cascade resolves is asked, each frame it resolves:
    // most hold no call at all, and a name starts only at an ASCII letter.
    if !b.contains(&b'(') {
        return None;
    }
    let mut quote = None;
    let mut escaped = false;
    for (i, &c) in b.iter().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == b'\\' {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            continue;
        }
        if c == b'"' || c == b'\'' {
            quote = Some(c);
            continue;
        }
        if !c.is_ascii_lowercase()
            || (i > 0
                && (b[i - 1].is_ascii_alphanumeric()
                    || matches!(b[i - 1], b'-' | b'_' | 128..=255)))
        {
            continue;
        }
        // The name runs to the first byte that could not continue it; only
        // a name called there can be a math function.
        let end = b[i..]
            .iter()
            .position(|&c| !(c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | 128..=255)))
            .map_or(b.len(), |n| i + n);
        if b.get(end) != Some(&b'(') {
            continue;
        }
        if let Some(f) = FUNCTIONS.iter().find(|f| f.as_bytes() == &b[i..end]) {
            return Some((i, f));
        }
    }
    None
}

/// The index of the `)` closing the `(` at `open`.
fn closing(s: &str, open: usize) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in s.bytes().enumerate().skip(open) {
        match c {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

pub fn number(v: f64) -> String {
    let mut n = format!("{v:.6}");
    while n.ends_with('0') {
        n.pop();
    }
    if n.ends_with('.') {
        n.pop();
    }
    if n == "-0" {
        n = "0".into();
    }
    n
}

/// A sum as CSS: one term bare (`12px`), more in a `calc()`
/// (`calc(100% - 12px)`).
pub(crate) fn sum_text(terms: &[(&str, f64)]) -> String {
    match terms {
        [] => "0".into(),
        [(u, v)] => format!("{}{u}", number(*v)),
        _ => {
            let mut s = String::from("calc(");
            for (k, (u, v)) in terms.iter().enumerate() {
                match k {
                    0 => s.push_str(&format!("{}{u}", number(*v))),
                    _ if *v < 0.0 => s.push_str(&format!(" - {}{u}", number(-v))),
                    _ => s.push_str(&format!(" + {}{u}", number(*v))),
                }
            }
            s.push(')');
            s
        }
    }
}

fn format(d: &Dim) -> String {
    match d {
        Dim::Sum(terms) => sum_text(terms),
        Dim::Fn(name, args) if name.starts_with("progress") => {
            let clamp = if *name == "progress" { "" } else { "no-clamp " };
            let f = format!(
                "progress({clamp}{}, {}, {})",
                sum_text(&args[0]),
                sum_text(&args[1]),
                sum_text(&args[2])
            );
            match args[3].as_slice() {
                [("", k)] if *k == 1.0 => f,
                by => format!("calc({f} * {})", sum_text(by)),
            }
        }
        Dim::Fn(name, args) => {
            let list = args
                .iter()
                .map(|a| sum_text(a))
                .collect::<Vec<_>>()
                .join(", ");
            match name.strip_prefix("round-") {
                Some(strategy) => format!("round({strategy}, {list})"),
                None => format!("{name}({list})"),
            }
        }
    }
}

/// `a + k·b`, term by term: units of one kind add, a bare 0 adds to any.
fn add(
    a: Vec<(&'static str, f64)>,
    b: Vec<(&'static str, f64)>,
    k: f64,
) -> Result<Vec<(&'static str, f64)>, String> {
    let zero = |t: &[(&str, f64)]| matches!(t, [("", v)] if *v == 0.0);
    if zero(&b) {
        return Ok(a);
    }
    if zero(&a) {
        return Ok(b.into_iter().map(|(u, v)| (u, k * v)).collect());
    }
    let kind = |t: &[(&'static str, f64)]| -> &'static str {
        if t.iter().all(|(u, _)| is_length(u)) {
            "length"
        } else {
            t[0].0
        }
    };
    let (ka, kb) = (kind(&a), kind(&b));
    if ka != kb {
        return Err(mixed(a[0].0, b[0].0));
    }
    let mut out = a;
    for (u, v) in b {
        match out.iter_mut().find(|(w, _)| *w == u) {
            Some((_, w)) => *w += k * v,
            None => out.push((u, k * v)),
        }
    }
    out.sort_by_key(|(u, _)| ORDER.iter().position(|o| o == u));
    // Keep one term for a sum that cancels out, so its unit survives.
    if out.len() > 1 {
        let first = out[0];
        out.retain(|(_, v)| *v != 0.0);
        if out.is_empty() {
            out.push((first.0, 0.0));
        }
    }
    Ok(out)
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn space(&mut self) {
        while self.s.get(self.i).is_some_and(u8::is_ascii_whitespace) {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: u8) -> bool {
        self.space();
        if self.s.get(self.i) == Some(&c) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    /// A word at the cursor (`nearest`, `pi`), consumed.
    fn word(&mut self) -> Option<&str> {
        self.space();
        let start = self.i;
        while self
            .s
            .get(self.i)
            .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'-')
        {
            self.i += 1;
        }
        if self.i == start || self.s.get(self.i) == Some(&b'(') {
            self.i = start;
            return None;
        }
        std::str::from_utf8(&self.s[start..self.i]).ok()
    }

    /// A function's arguments up to the end of its body.
    fn function(&mut self, name: &'static str) -> Result<Dim, String> {
        // `round()`'s rounding strategy (CSS Values 4 §10.3).
        let mut name = name;
        if name == "round" {
            let at = self.i;
            match self.word() {
                Some("nearest") => name = "round",
                Some("up") => name = "round-up",
                Some("down") => name = "round-down",
                Some("to-zero") => name = "round-to-zero",
                _ => self.i = at,
            }
            if self.i != at && !self.eat(b',') {
                return Err("round(<strategy>, A, B): a comma follows the strategy".into());
            }
        }
        // `progress(no-clamp? …)` (CSS Values 5 §5); `random(fixed R, …)`
        // (§9.1), the only key it takes.
        if name == "progress" {
            let at = self.i;
            if self.word() == Some("no-clamp") {
                name = "progress-no-clamp";
            } else {
                self.i = at;
            }
        }
        let mut base = None;
        if name == "random" {
            if self.word() != Some("fixed") {
                return Err("random() takes a `fixed <number>` key".into());
            }
            match self.value()? {
                Dim::Sum(t) if matches!(t.as_slice(), [("", r)] if (0.0..=1.0).contains(r)) => {
                    // A base is below 1 (§9.4).
                    base = Some(t[0].1.min(1.0 - f64::EPSILON));
                }
                _ => return Err("random(fixed <number>, …) takes a number from 0 to 1".into()),
            }
            if !self.eat(b',') {
                return Err("random(fixed <number>, A, B): a comma follows the key".into());
            }
        }
        let mut args = vec![self.sum()?];
        while self.eat(b',') {
            args.push(self.sum()?);
        }
        self.space();
        if self.i < self.s.len() {
            return Err(format!(
                "'{}' is not part of {name}()",
                String::from_utf8_lossy(&self.s[self.i..])
            ));
        }
        let (count, how) = match name {
            "calc" => (1..=1, "one expression"),
            "clamp" => (3..=3, "a minimum, a preferred value and a maximum"),
            "mod" | "rem" | "atan2" | "pow" => (2..=2, "two values"),
            n if n.starts_with("round") => (1..=2, "a value and its step"),
            "log" => (1..=2, "a value and its base"),
            n if n.starts_with("progress") => (3..=3, "a value, a start and an end"),
            "random" => (2..=3, "a minimum, a maximum and an optional step"),
            "min" | "max" | "hypot" => (1..=usize::MAX, "one or more values"),
            _ => (1..=1, "one value"),
        };
        if !count.contains(&args.len()) {
            return Err(format!("{name}() takes {how}"));
        }
        if name == "calc" {
            return Ok(match args.remove(0) {
                Dim::Sum(t) => Dim::Sum(t.into_iter().map(|(u, v)| (u, censor(v))).collect()),
                d => d,
            });
        }
        let mut sums: Vec<Vec<(&'static str, f64)>> = args
            .into_iter()
            .map(|a| match a {
                Dim::Sum(t) => Ok(t),
                Dim::Fn(inner, _) => Err(nested(inner)),
            })
            .collect::<Result<_, _>>()?;
        // `round(A)` steps by 1 of A's unit.
        if name.starts_with("round") && sums.len() == 1 {
            let unit = sums[0][0].0;
            sums.push(vec![(unit, 1.0)]);
        }
        if let Some(r) = base {
            return random(r, sums);
        }
        // One unit throughout: the value now.
        let unit = sums[0][0].0;
        if sums.iter().all(|t| t.len() == 1 && t[0].0 == unit) {
            let v: Vec<f64> = sums.iter().map(|t| t[0].1).collect();
            return evaluate(name, unit, &v).map(|(u, v)| Dim::Sum(vec![(u, censor(v))]));
        }
        if let Some(t) = sums.iter().find(|t| t.iter().any(|(u, _)| !is_length(u))) {
            let other = sums
                .iter()
                .find(|s| s[0].0 != t[0].0)
                .map_or("", |s| s[0].0);
            return Err(mixed(t[0].0, other));
        }
        // A progress() of lengths that mix % with px is a number layout
        // knows (`Size::Calc`), here times 1.
        if name.starts_with("progress") {
            sums.push(vec![("", 1.0)]);
            return Ok(Dim::Fn(name, sums));
        }
        if !LAYOUT_FUNCTIONS.contains(&name) {
            return Err(format!(
                "{name}() of lengths in more than one unit ({}) has no value before layout; give it lengths in one unit",
                sums.iter()
                    .map(|s| sum_text(s))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        Ok(Dim::Fn(name, sums))
    }

    fn sum(&mut self) -> Result<Dim, String> {
        let mut a = self.product()?;
        loop {
            // CSS needs spaces around + and -, so `-2px` stays a number.
            self.space();
            let op = match self.s.get(self.i) {
                Some(&c @ (b'+' | b'-'))
                    if self.s.get(self.i + 1).is_some_and(u8::is_ascii_whitespace) =>
                {
                    c
                }
                _ => return Ok(a),
            };
            self.i += 1;
            let b = self.product()?;
            a = Dim::Sum(add(
                terms(a)?,
                terms(b)?,
                if op == b'+' { 1.0 } else { -1.0 },
            )?);
        }
    }

    fn product(&mut self) -> Result<Dim, String> {
        let mut a = self.value()?;
        loop {
            if self.eat(b'*') {
                let b = self.value()?;
                // A progress() that mixes % with px scales by the other side.
                if is_progress(&a) || is_progress(&b) {
                    let (p, by) = if is_progress(&a) { (a, b) } else { (b, a) };
                    a = scale_progress(p, terms(by)?)?;
                    continue;
                }
                let (x, y) = (terms(a)?, terms(b)?);
                let (k, t) = match (x.as_slice(), y.as_slice()) {
                    ([("", k)], _) => (*k, y),
                    (_, [("", k)]) => (*k, x),
                    _ => {
                        return Err(format!(
                            "calc() multiplies a {} by a {}; one side is a plain number",
                            x[0].0, y[0].0
                        ));
                    }
                };
                a = Dim::Sum(t.into_iter().map(|(u, v)| (u, k * v)).collect());
            } else if self.eat(b'/') {
                let b = terms(self.value()?)?;
                let k = match b.as_slice() {
                    [("", k)] => *k,
                    _ => {
                        return Err(format!(
                            "calc() divides by a {}; divide by a plain number",
                            b[0].0
                        ));
                    }
                };
                if k == 0.0 {
                    return Err("calc() divides by zero".into());
                }
                if is_progress(&a) {
                    a = scale_progress(a, vec![("", 1.0 / k)])?;
                    continue;
                }
                a = Dim::Sum(terms(a)?.into_iter().map(|(u, v)| (u, v / k)).collect());
            } else {
                return Ok(a);
            }
        }
    }

    fn value(&mut self) -> Result<Dim, String> {
        self.space();
        if self.eat(b'(') {
            let v = self.sum()?;
            if !self.eat(b')') {
                return Err("a '(' in calc() is not closed".into());
            }
            return Ok(v);
        }
        let rest = std::str::from_utf8(&self.s[self.i..]).unwrap_or("");
        if let Some((_, name)) = next_function(rest).filter(|(at, _)| *at == 0) {
            let open = self.i + name.len();
            let text = std::str::from_utf8(self.s).unwrap_or("");
            let close = closing(text, open).ok_or_else(|| format!("{name}( is not closed"))?;
            let mut inner = Parser {
                s: &self.s[open + 1..close],
                i: 0,
            };
            self.i = close + 1;
            return inner.function(name);
        }
        let at = self.i;
        let negative = self.s.get(self.i) == Some(&b'-');
        if negative {
            self.i += 1;
        }
        if let Some(w) = self.word() {
            // CSS Values 4 §10.7.1's constants.
            let v = match w.to_ascii_lowercase().as_str() {
                "e" => std::f64::consts::E,
                "pi" => std::f64::consts::PI,
                "infinity" => f64::INFINITY,
                "nan" => f64::NAN,
                _ => return Err(format!("calc() does not take '{w}'")),
            };
            return Ok(Dim::Sum(vec![("", if negative { -v } else { v })]));
        }
        self.i = at;
        let start = self.i;
        if matches!(self.s.get(self.i), Some(b'-' | b'+')) {
            self.i += 1;
        }
        while self
            .s
            .get(self.i)
            .is_some_and(|c| c.is_ascii_digit() || *c == b'.')
        {
            self.i += 1;
        }
        let number = std::str::from_utf8(&self.s[start..self.i]).unwrap_or("");
        let v: f64 = number.parse().map_err(|_| {
            format!(
                "'{}' is not a number in calc()",
                rest.chars().take(12).collect::<String>()
            )
        })?;
        let us = self.i;
        while self
            .s
            .get(self.i)
            .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'%')
        {
            self.i += 1;
        }
        let written = std::str::from_utf8(&self.s[us..self.i]).unwrap_or("");
        // Units are ASCII case-insensitive (CSS Values 4 §6).
        let &(_, unit, k) = UNITS
            .iter()
            .find(|(w, ..)| w.eq_ignore_ascii_case(written))
            .ok_or_else(|| format!("calc() does not take {written}"))?;
        Ok(Dim::Sum(vec![(unit, v * k)]))
    }
}

/// `random()`'s value from its base `r` (CSS Values 5 §9.3): `min + r ×
/// (max − min)`, a sum in any units of one type; with a step, in one unit,
/// the `min + N × step` within `max` that `r` picks among them uniformly.
/// A maximum below the minimum is the minimum (§9.1.1), as is a step of 0
/// or less.
fn random(r: f64, sums: Vec<Vec<(&'static str, f64)>>) -> Result<Dim, String> {
    let unit = sums[0][0].0;
    let one: Option<Vec<f64>> = sums
        .iter()
        .map(|t| (t.len() == 1 && t[0].0 == unit).then_some(t[0].1))
        .collect();
    if let Some(v) = one {
        let (min, max) = (v[0], v[1].max(v[0]));
        let x = match v.get(2) {
            Some(&step) if step > 0.0 && ((max - min) / step).is_finite() => {
                // The epsilon is a thousandth of the step.
                let n = ((max - min) / step + 0.001).floor();
                min + (r * (n + 1.0)).floor().min(n) * step
            }
            _ => min + r * (max - min),
        };
        return Ok(Dim::Sum(vec![(unit, censor(x))]));
    }
    if sums.len() == 3 {
        return Err(format!(
            "random() with a step of lengths in more than one unit ({}) has no value before layout; give it lengths in one unit",
            sums.iter()
                .map(|s| sum_text(s))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let mut sums = sums.into_iter();
    let (min, max) = (sums.next().unwrap(), sums.next().unwrap());
    let span = add(max, min.clone(), -1.0)?;
    Ok(Dim::Sum(add(
        min,
        span.into_iter().map(|(u, v)| (u, v * r)).collect(),
        1.0,
    )?))
}

/// A math function of arguments in one `unit`: its unit and its value
/// (CSS Values 4 §10.3 to §10.7).
fn evaluate(name: &str, unit: &'static str, v: &[f64]) -> Result<(&'static str, f64), String> {
    let number = |what: &str| -> Result<(), String> {
        if unit.is_empty() {
            Ok(())
        } else {
            Err(format!("{name}() takes {what}, not a {unit}"))
        }
    };
    let radians = |x: f64| -> Result<f64, String> {
        match unit {
            "" => Ok(x),
            "deg" => Ok(x.to_radians()),
            u => Err(format!("{name}() takes an angle or a number, not a {u}")),
        }
    };
    let (a, b) = (v[0], v.get(1).copied().unwrap_or(0.0));
    Ok(match name {
        "min" => (unit, v.iter().copied().fold(f64::INFINITY, f64::min)),
        "max" => (unit, v.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
        "clamp" => (unit, v[1].min(v[2]).max(v[0])),
        "round" | "round-up" | "round-down" | "round-to-zero" => (unit, round(name, a, b)),
        "mod" => (unit, a - b * (a / b).floor()),
        "rem" => (unit, a - b * (a / b).trunc()),
        "abs" => (unit, a.abs()),
        "sign" => ("", if a == 0.0 { a } else { a.signum() }),
        "hypot" => (unit, v.iter().map(|x| x * x).sum::<f64>().sqrt()),
        "sin" => ("", radians(a)?.sin()),
        "cos" => ("", radians(a)?.cos()),
        "tan" => ("", radians(a)?.tan()),
        "asin" | "acos" | "atan" => {
            number("a number")?;
            let r = match name {
                "asin" => a.asin(),
                "acos" => a.acos(),
                _ => a.atan(),
            };
            ("deg", r.to_degrees())
        }
        "atan2" => ("deg", a.atan2(b).to_degrees()),
        "pow" => {
            number("numbers")?;
            ("", a.powf(b))
        }
        "sqrt" => {
            number("a number")?;
            ("", a.sqrt())
        }
        "exp" => {
            number("a number")?;
            ("", a.exp())
        }
        // CSS Values 5 §5: clamped to [0, 1] unless no-clamp; 0 where the
        // start is the end, and clamped.
        "progress" | "progress-no-clamp" => {
            let (start, end) = (v[1], v[2]);
            let p = (a - start) / (end - start);
            match name {
                "progress" if start == end => ("", 0.0),
                "progress" => ("", p.clamp(0.0, 1.0)),
                _ => ("", p),
            }
        }
        "log" => {
            number("numbers")?;
            (
                "",
                if v.len() == 2 {
                    a.ln() / b.ln()
                } else {
                    a.ln()
                },
            )
        }
        _ => return Err(format!("{name}() is not a math function")),
    })
}

/// `round()`'s nearest multiple of `b` to `a` by its strategy: the
/// nearest (a tie upwards), up, down, or towards zero; a zero step gives
/// NaN, as CSS's does.
pub(crate) fn round(strategy: &str, a: f64, b: f64) -> f64 {
    let b = b.abs();
    if b == 0.0 {
        return f64::NAN;
    }
    let q = a / b;
    b * match strategy {
        "round-up" => q.ceil(),
        "round-down" => q.floor(),
        "round-to-zero" => q.trunc(),
        _ => (q + 0.5).floor(),
    }
}

/// A top-level result as CSS censors it (CSS Values 4 §10.9): NaN is 0
/// and an infinity the largest finite value.
fn censor(v: f64) -> f64 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(-(f32::MAX as f64), f32::MAX as f64)
    }
}

/// A value's terms; a `min()`, `max()` or `clamp()` left for layout takes
/// part in no arithmetic.
fn terms(d: Dim) -> Result<Vec<(&'static str, f64)>, String> {
    match d {
        Dim::Sum(t) => Ok(t),
        Dim::Fn(name, _) => Err(nested(name)),
    }
}

fn is_progress(d: &Dim) -> bool {
    matches!(d, Dim::Fn(name, _) if name.starts_with("progress"))
}

/// A progress() left for layout times `by`: its scale (the last argument,
/// a number until a length multiplies it) times `by`.
fn scale_progress(p: Dim, by: Vec<(&'static str, f64)>) -> Result<Dim, String> {
    let Dim::Fn(name, mut args) = p else {
        unreachable!("a progress()")
    };
    let scale = args.pop().expect("a progress() keeps its scale");
    let scale = match (scale.as_slice(), by.as_slice()) {
        (_, [("", k)]) => scale.iter().map(|&(u, v)| (u, v * k)).collect(),
        ([("", k)], _) if by.iter().all(|(u, _)| is_length(u)) => {
            by.iter().map(|&(u, v)| (u, v * k)).collect()
        }
        _ => {
            return Err(
                "a progress() of lengths in more than one unit scales by one length or number"
                    .into(),
            );
        }
    };
    args.push(scale);
    Ok(Dim::Fn(name, args))
}

fn nested(name: &str) -> String {
    format!(
        "this {name}() mixes units, so layout evaluates it; it stands alone as a value, not inside other math"
    )
}

fn mixed(a: &str, b: &str) -> String {
    let name = |u: &str| {
        if u.is_empty() {
            "a plain number".to_string()
        } else {
            u.to_string()
        }
    };
    format!(
        "calc() mixes {} and {}; only lengths (%, px, em, rem and viewport units) add to each other",
        name(a),
        name(b)
    )
}
