//! What `og api show` prints unless `--all` asks for the whole entry: an entry
//! that fits [`ROOM`] as it is; of a longer one what is read first, under a
//! head that names every part and field left out and how to ask for one. The
//! head comes first because readers cut pages at the end. A part, or a field
//! for all it says, is asked for as `<entry>/<name>`.

use og_idl::search::first_sentence;
use std::fmt::Write as _;

/// The characters an entry is read in without being cut by its reader.
const ROOM: usize = 6000;
/// Of them, the most what leads the entry takes: what it is, and its steps.
const LEAD: usize = 4000;
/// The most a page takes with its head: the more there is to name, the fewer fields it prints.
const PAGE: usize = 7000;
/// The characters a line of prose is wrapped at.
const WIDTH: usize = 110;

/// One named part of an entry: a type its fields name, a group of fields, a
/// worked example.
struct Part {
    name: String,
    /// The line it opens with, and what each of its fields says.
    head: String,
    /// The same with all a type says of itself, where that is more.
    whole: String,
    fields: Vec<Field>,
    is: Is,
}

#[derive(PartialEq)]
enum Is {
    /// A type of a file's input, read where a field names it.
    Type,
    /// A group of an entry's own fields.
    Fields,
    /// A worked example, printed as it is.
    Example(String),
}

struct Field {
    name: String,
    /// Its name, type, default, unit and range, indented.
    line: String,
    doc: String,
}

/// An entry's body in parts: what leads it, then each part in order.
struct Entry {
    title: String,
    lead: Vec<String>,
    parts: Vec<Part>,
}

/// `body` as it is read first, or whole when that is short. `name` is what the
/// entry is asked for by.
pub fn brief(body: &str, name: &str) -> String {
    let entry = parse(body);
    if body.len() <= ROOM || entry.parts.is_empty() {
        return body.trim_end().to_owned();
    }
    let mut room = ROOM;
    loop {
        let page = page(&entry, name, body.len(), room);
        if page.len() <= PAGE || room == 0 {
            return page;
        }
        room = room.saturating_sub((page.len() - PAGE).max(100));
    }
}

/// The page of an entry of `whole` characters, its fields in `room` of them.
fn page(entry: &Entry, name: &str, whole: usize, room: usize) -> String {
    let mut out = String::new();
    let mut left_out = Vec::new();
    for block in &entry.lead {
        if out.len() + block.len() > LEAD && !out.is_empty() {
            left_out.push("the rest of what it says of itself (--all)".to_owned());
            out.push_str("…\n");
            break;
        }
        let _ = write!(out, "\n{}\n", wrap(block));
    }
    // The worked example stands before the fields: it is what is copied.
    let example = |p: &Part| matches!(p.is, Is::Example(_));
    let mut from: Vec<usize> = entry.parts.iter().position(example).into_iter().collect();
    match entry.parts.iter().position(|p| p.is == Is::Type) {
        Some(input) => from.push(input),
        None => from.extend((0..entry.parts.len()).filter(|&i| !example(&entry.parts[i]))),
    }
    let others: Vec<_> = (0..entry.parts.len())
        .filter(|i| !from.contains(i))
        .collect();
    left_out.extend(parts(&mut out, entry, from, others, room));
    let clipped = format!(
        "Of each field below, its first sentence: `og api show {name}/<field>` says all of it."
    );
    format!(
        "{}\n{}\n{}\n{out}",
        entry.title,
        head(name, &left_out, Some(whole)),
        wrap(&clipped)
    )
    .trim_end()
    .to_owned()
}

/// What a page leaves out, by name, and what prints it. `of` is the length of
/// the whole entry when this is its page.
fn head(name: &str, left_out: &[String], of: Option<usize>) -> String {
    if left_out.is_empty() {
        return String::new();
    }
    let whole = of.map_or_else(String::new, |of| {
        format!(", `og api show {name} --all` the whole entry ({of} characters)")
    });
    let mut out = format!(
        "\n{}\n",
        wrap(&format!(
            "Not on this page; `og api show \"{name}/<name>\"` prints one{whole}:"
        ))
    );
    for line in left_out {
        let _ = writeln!(out, "{}", wrap(&format!("  {line}")));
    }
    out
}

/// The part or the field of `body` that `path` names (any case, with or
/// without `og.`): `Plant`, `variants`, or `Plant/variants`.
pub fn part(body: &str, name: &str, path: &str) -> Option<String> {
    use og_idl::search::bare;
    let entry = parse(body);
    let (within, want) = path
        .split_once('/')
        .map_or((None, path), |(p, f)| (Some(p), f));
    let title = |of: &str| format!("### `{name}/{of}`\n");
    let found = |want: &str| entry.parts.iter().position(|p| bare(&p.name) == bare(want));
    if within.is_none()
        && let Some(at) = found(want)
    {
        let mut out = String::new();
        let left_out = parts(&mut out, &entry, vec![at], Vec::new(), ROOM);
        let of = &entry.parts[at];
        // `Name = "a" | "b"` that says nothing of itself: the fields that take it say what each is.
        if of.is == Is::Type
            && of
                .fields
                .iter()
                .all(|f| f.name == of.name && f.doc.is_empty())
        {
            let takes = (entry.parts.iter().flat_map(|p| &p.fields))
                .filter(|f| !f.doc.is_empty() && words(&f.line).any(|w| w == of.name));
            for field in takes {
                let _ = write!(
                    out,
                    "\n{}\n",
                    wrap(&format!("{} — {}", field.line.trim(), field.doc))
                );
            }
        }
        let head = head(name, &left_out, None);
        return Some(format!(
            "{}{head}{}",
            title(&entry.parts[at].name),
            out.trim_end()
        ));
    }
    let inside = match within {
        Some(part) => std::slice::from_ref(&entry.parts[found(part)?]),
        None => &entry.parts[..],
    };
    let fields = inside
        .iter()
        .flat_map(|p| p.fields.iter().map(move |f| (p, f)));
    let mut out = title(path);
    let before = out.len();
    for (part, field) in fields.filter(|(_, f)| f.name.eq_ignore_ascii_case(want)) {
        let of = if part.is == Is::Type {
            format!(" (of {})", part.name)
        } else {
            String::new()
        };
        let said = if field.doc.is_empty() {
            String::new()
        } else {
            format!(" — {}", field.doc)
        };
        let _ = write!(
            out,
            "\n{}\n",
            wrap(&format!("{}{of}{said}", field.line.trim()))
        );
    }
    (out.len() > before).then(|| out.trim_end().to_owned())
}

/// Prints the parts `from`, then those they name, while `out` is within `room`, and
/// answers what of them and of `others` it left out: a line a part, with its
/// fields. The first one is always printed, and of the first with fields a quarter of `room`.
fn parts(
    out: &mut String,
    entry: &Entry,
    from: Vec<usize>,
    others: Vec<usize>,
    room: usize,
) -> Vec<String> {
    let mut order = from;
    let mut next = 0;
    while next < order.len() {
        let part = &entry.parts[order[next]];
        next += 1;
        for field in &part.fields {
            for word in words(&field.line) {
                let named = |p: &Part| p.is == Is::Type && p.name == word;
                if let Some(i) = entry.parts.iter().position(named)
                    && !order.contains(&i)
                {
                    order.push(i);
                }
            }
        }
    }
    let mut rest: Vec<usize> = Vec::new();
    let mut fields = false;
    let mut left_out = Vec::new();
    for (nth, &at) in order.iter().enumerate() {
        let part = &entry.parts[at];
        let must = nth == 0 || !fields && !matches!(part.is, Is::Example(_));
        fields |= !matches!(part.is, Is::Example(_));
        let left = room.saturating_sub(out.len());
        // Types are read in the order they are named: none is skipped for a shorter one.
        let full = part.is == Is::Type && rest.iter().any(|&i| entry.parts[i].is == Is::Type);
        match written(part, if must { left.max(room / 4) } else { left }, must) {
            Some((text, shown)) if !full => {
                let _ = write!(out, "\n{text}");
                if shown < part.fields.len() {
                    left_out.push(format!(
                        "{}, further: {}",
                        part.name,
                        names(&part.fields[shown..])
                    ));
                }
            }
            _ => rest.push(at),
        }
    }
    // With all that fits in place, the types say the rest of what they say.
    for part in order.iter().map(|&i| &entry.parts[i]) {
        let (short, long) = (format!("\n{}\n", part.head), format!("\n{}\n", part.whole));
        if !part.whole.is_empty()
            && out.len() + long.len() <= room + short.len()
            && let Some(at) = out.find(&short)
        {
            out.replace_range(at..at + short.len(), &long);
        }
    }
    rest.extend(others.into_iter().filter(|i| !order.contains(i)));
    left_out.extend(rest.into_iter().map(|at| {
        let part = &entry.parts[at];
        match part.is {
            Is::Example(_) => format!("{} (an example)", part.name),
            // `Name = A | B` has no field but itself.
            _ if part.fields.iter().all(|f| f.name == part.name) => part.name.clone(),
            _ => format!("{}: {}", part.name, names(&part.fields)),
        }
    }));
    left_out
}

/// A line of the outline that is no field, such as where a union's kinds are
/// read, has words for a name.
fn names(fields: &[Field]) -> String {
    let named = fields
        .iter()
        .map(|f| f.name.as_str())
        .filter(|n| !n.contains(' '));
    named.collect::<Vec<_>>().join(", ")
}

/// A part within `room` characters, each field with the first sentence of what
/// it says, and how many of its fields that is: all, unless `must` leaves no
/// choice.
fn written(part: &Part, room: usize, must: bool) -> Option<(String, usize)> {
    if let Is::Example(code) = &part.is {
        return (must || code.len() <= room).then(|| (code.clone(), 0));
    }
    let mut out = part.head.clone();
    if !out.is_empty() {
        out.push('\n');
    }
    for (i, field) in part.fields.iter().enumerate() {
        let mut line = field.line.clone();
        if !field.doc.is_empty() {
            let _ = write!(line, " — {}", first_sentence(&field.doc));
        }
        if out.len() + line.len() > room {
            if !must {
                return None;
            }
            return Some((out, i));
        }
        let _ = writeln!(out, "{line}");
    }
    Some((out, part.fields.len()))
}

/// The fields of `body` that `is` takes by their names, each with the first
/// sentence of what it says.
pub fn fields_named(body: &str, is: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    let parts = parse(body).parts.into_iter().flat_map(|p| p.fields);
    parts
        .filter(|f| is(&f.name))
        .map(|f| (f.name, first_sentence(&f.doc)))
        .collect()
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.' | ':')))
        .map(|w| w.trim_end_matches(':'))
}

/// Prose of long lines at [`WIDTH`]; a table, code or a list keeps its lines.
fn wrap(text: &str) -> String {
    let mut out = String::new();
    let mut code = false;
    for line in text.lines() {
        let fence = line.starts_with("```");
        if code || fence {
            code ^= fence;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        let mut width = indent;
        out.push_str(&line[..indent]);
        for word in line[indent..].split(' ') {
            let long = word.chars().count();
            if width > indent && width + 1 + long > WIDTH {
                let _ = write!(out, "\n{:indent$}", "");
                width = indent;
            } else if width > indent {
                out.push(' ');
                width += 1;
            }
            out.push_str(word);
            width += long;
        }
        out.push('\n');
    }
    out.trim_end().to_owned()
}

/// The parts of an entry as its generators write one: prose, worked examples
/// under `#### Example`, tables of fields under a heading or a type's name, and
/// a file's input as an outline.
fn parse(body: &str) -> Entry {
    let mut lines = body.trim().lines().peekable();
    let title = lines.next().unwrap_or_default().to_owned();
    let mut entry = Entry {
        title,
        lead: Vec::new(),
        parts: Vec::new(),
    };
    // What a table is of: the heading over it.
    let mut heading: Option<String> = None;
    let mut about: Vec<String> = Vec::new();
    let mut block: Vec<&str> = Vec::new();
    while let Some(line) = lines.next() {
        if let Some(example) = line.strip_prefix("#### Example: ") {
            let file = example.trim_matches('`');
            let stem = file.rsplit('/').next().unwrap_or(file);
            let code: Vec<_> = (lines.by_ref())
                .skip_while(|l| !l.starts_with("```"))
                .skip(1)
                .take_while(|l| *l != "```")
                .collect();
            entry.parts.push(Part {
                name: stem.trim_end_matches(".ts").to_owned(),
                head: String::new(),
                whole: String::new(),
                fields: Vec::new(),
                is: Is::Example(format!("`{file}`:\n\n```ts\n{}\n```\n", code.join("\n"))),
            });
        } else if let Some(over) = line.strip_prefix("#### ") {
            heading = Some(over.to_owned());
        } else if line == "```text" {
            outline(&mut entry.parts, lines.by_ref().take_while(|l| *l != "```"));
        } else if line == "```json" {
            let data: Vec<_> = lines.by_ref().take_while(|l| *l != "```").collect();
            listed(&mut entry.parts, &data.join("\n"));
        } else if line.starts_with("```") {
            // A signature.
            block.push(line);
            block.extend(lines.by_ref().take_while(|l| *l != "```"));
            block.push("```");
        } else if line.starts_with("| ") {
            let mut fields = Vec::new();
            let columns = cells(line);
            for row in std::iter::from_fn(|| lines.next_if(|l| l.starts_with('|'))).skip(1) {
                fields.extend(row_field(&columns, &cells(row)));
            }
            let name = heading.take().unwrap_or_else(|| "Fields".to_owned());
            let mut head = name.clone();
            if !about.is_empty() {
                let _ = write!(head, " — {}", first_sentence(&about.join(" ")));
                about.clear();
            }
            entry.parts.push(Part {
                name,
                head,
                whole: String::new(),
                fields,
                is: Is::Fields,
            });
            continue;
        } else if !line.trim().is_empty() {
            block.push(line);
        }
        // A paragraph ends with a blank line.
        let ends = lines
            .peek()
            .is_none_or(|l| l.trim().is_empty() || l.starts_with("| "));
        if !ends || block.is_empty() {
            continue;
        }
        let text = std::mem::take(&mut block).join("\n");
        // The words it is searched by, and how its file is checked, tell a reader nothing.
        let known = [
            "Also known as: ",
            "Token `",
            "Checked `",
            "Part of a `file.",
        ];
        if known.iter().any(|k| text.starts_with(k)) {
            continue;
        }
        match text.strip_prefix('`').and_then(|t| t.strip_suffix("`:")) {
            Some(of) => heading = Some(of.to_owned()),
            None if heading.is_some() => about.push(text),
            None if entry.parts.is_empty() => entry.lead.push(text),
            None => {}
        }
    }
    entry
}

/// The creator's choices and a command's steps, from their full catalogues.
fn listed(parts: &mut Vec<Part>, json: &str) {
    let Ok(serde_json::Value::Object(lists)) = serde_json::from_str(json) else {
        return;
    };
    if let Some(options) = lists.get("options").and_then(|v| v.as_object()) {
        for (name, rows) in options {
            let Some(rows) = rows.as_array() else {
                continue;
            };
            let fields = rows
                .iter()
                .filter_map(|row| {
                    let id = row["id"].as_str()?;
                    let label = row["label"]["en"].as_str()?;
                    Some(Field {
                        name: id.to_owned(),
                        line: format!("  {id}: {label}"),
                        doc: row["description"]["en"]
                            .as_str()
                            .unwrap_or_default()
                            .to_owned(),
                    })
                })
                .collect::<Vec<_>>();
            if !fields.is_empty() {
                parts.push(Part {
                    name: name.clone(),
                    head: format!("--{name}"),
                    whole: String::new(),
                    fields,
                    is: Is::Fields,
                });
            }
        }
    }
    for (name, rows) in lists {
        let fields: Option<Vec<_>> = rows.as_array().and_then(|rows| {
            let field = |row: &serde_json::Value| {
                let text = |key: &str| Some(row.get(key)?.as_str()?.to_owned());
                let name = text("name")?;
                let line = format!("  {}", text("usage").unwrap_or_else(|| name.clone()));
                Some(Field {
                    name,
                    line,
                    doc: text("description")?,
                })
            };
            rows.iter().map(field).collect()
        });
        if let Some(fields) = fields.filter(|f| !f.is_empty()) {
            parts.push(Part {
                head: name.clone(),
                name,
                whole: String::new(),
                fields,
                is: Is::Fields,
            });
        }
    }
}

/// The parts of a file's input: each type of the outline.
fn outline<'a>(parts: &mut Vec<Part>, lines: impl Iterator<Item = &'a str>) {
    let mut open: Option<Part> = None;
    let mut lines = lines.peekable();
    while let Some(line) = lines.next() {
        // More of what the line over it says.
        let more = |l: &str| l.starts_with("    ");
        let blank = line.is_empty() && lines.peek().is_some_and(|l| more(l));
        if blank || more(line) {
            if let Some(part) = &mut open
                && part.fields.is_empty()
            {
                let _ = write!(part.whole, "\n{line}");
            }
            continue;
        }
        if line.is_empty() {
            parts.extend(open.take());
            continue;
        }
        let (what, doc) = line.split_once(" — ").unwrap_or((line, ""));
        let Some(part) = &mut open else {
            let name = what.split([' ', ':']).next().unwrap_or(what).to_owned();
            let mut head = what.to_owned();
            if !doc.is_empty() {
                let _ = write!(head, " — {}", first_sentence(doc));
            }
            let mut fields = Vec::new();
            // `Name = A | B` names types on its own line.
            if what.contains(" = ") {
                head.clear();
                fields.push(Field {
                    name: name.clone(),
                    line: what.to_owned(),
                    doc: doc.to_owned(),
                });
            }
            open = Some(Part {
                name,
                whole: if head.is_empty() {
                    String::new()
                } else {
                    line.to_owned()
                },
                head,
                fields,
                is: Is::Type,
            });
            continue;
        };
        // `{ kind: "strata" }` opens one kind of a union, which goes by that word.
        let kind = (what.trim_start().strip_prefix("{ kind: \""))
            .and_then(|rest| rest.split_once('"'))
            .map(|(kind, _)| kind);
        let name = kind.unwrap_or_else(|| {
            what.trim_start()
                .split([':', '?'])
                .next()
                .unwrap_or_default()
        });
        part.fields.push(Field {
            name: name.to_owned(),
            line: what.to_owned(),
            doc: doc.to_owned(),
        });
    }
    parts.extend(open);
}

/// A table row's cells, `\|` within one kept as the bar it is.
fn cells(row: &str) -> Vec<String> {
    let row = row.trim().trim_start_matches('|').replace("\\|", "\u{1}");
    let row = row.trim_end_matches('|');
    row.split('|')
        .map(|c| c.trim().replace('\u{1}', "|"))
        .collect()
}

/// A field from its row: `name: type = default (range, unit)`, then its doc.
fn row_field(columns: &[String], row: &[String]) -> Option<Field> {
    let said = |column: &str| {
        let at = columns.iter().position(|c| c == column)?;
        let text = row.get(at)?.as_str();
        (!matches!(text, "" | "—")).then_some(text)
    };
    let cell = |column: &str| said(column).map(|text| text.trim_matches('`'));
    let written = cell("Field").or_else(|| cell("Name"))?;
    // `actions?` is asked for as `actions`.
    let name = written.trim_end_matches('?').to_owned();
    let mut line = format!("  {written}");
    if let Some(kind) = cell("Type").or_else(|| cell("Value")) {
        let _ = write!(line, ": {kind}");
    }
    if let Some(default) = cell("Default") {
        let _ = write!(line, " = {default}");
    }
    let read = cell("Notes")
        .filter(|n| n.contains("read only"))
        .map(|_| "read only");
    let limits: Vec<_> = [cell("Range"), cell("Unit"), read]
        .into_iter()
        .flatten()
        .collect();
    if !limits.is_empty() {
        let _ = write!(line, " ({})", limits.join(", "));
    }
    let doc = said("Doc")
        .or_else(|| said("What"))
        .unwrap_or_default()
        .to_owned();
    Some(Field { name, line, doc })
}
