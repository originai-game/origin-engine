//! What is wrong with a value its schema refuses, at the field at fault and
//! with what to write there.

use super::Diagnostic;
use jsonschema::ValidationError;
use jsonschema::error::ValidationErrorKind as Kind;
use serde_json::Value;

/// Names shown of a long list.
const LISTED: usize = 40;

pub(super) fn diagnostic(document: &Value, e: &ValidationError<'_>) -> Diagnostic {
    let at = |message| Diagnostic {
        path: e.instance_path().to_string(),
        message,
    };
    match e.kind() {
        Kind::AnyOf { context } | Kind::OneOfNotValid { context } => {
            // An unknown discriminator, when every branch has one: the words it takes.
            if let Some((path, words)) = discriminators(document, e, context) {
                let given = e
                    .instance()
                    .pointer(&path[e.instance_path().as_str().len()..]);
                return Diagnostic {
                    message: wrong_word(given, &words, &path),
                    path,
                };
            }
            if let Some([one, other]) = apart(document, e, context.len()) {
                return at(format!(
                    "{one} and {other} do not go together. It takes one of {}",
                    alternatives(document, e, context.len())
                ));
            }
            match meant(e, context) {
                Some(error) => diagnostic(document, error),
                None => at(format!(
                    "{} is none of what this takes: {}",
                    brief(e.instance()),
                    alternatives(document, e, context.len())
                )),
            }
        }
        Kind::AdditionalProperties { unexpected } => {
            let mut fields = names(holder(document, e).and_then(|s| s.get("properties")));
            let given = e.instance().as_object();
            let first = unexpected.first().map_or("", String::as_str);
            let near = nearest(first, fields.iter().map(String::as_str));
            let fix = near.map_or(String::new(), |n| format!(": write {n}"));
            fields.retain(|f| given.is_none_or(|g| !g.contains_key(f)));
            let more = match fields.len() {
                0 => ". It takes nothing more".to_owned(),
                _ => format!(". It also takes {}", listed(&fields)),
            };
            at(format!(
                "{} is no field here{fix}{more}",
                unexpected.join(", ")
            ))
        }
        Kind::Enum { options } => {
            let words: Vec<String> = options
                .as_array()
                .into_iter()
                .flatten()
                .map(brief)
                .collect();
            at(wrong_word(Some(e.instance()), &words, ""))
        }
        Kind::Type { .. } => match holder(document, e).and_then(|s| takes(document, s)) {
            Some(takes) => at(format!(
                "{} is not what this takes: {takes}",
                brief(e.instance())
            )),
            None => at(e.masked_with(brief(e.instance())).to_string()),
        },
        Kind::Required { property } => at(format!(
            "{} is missing",
            property.as_str().unwrap_or_default()
        )),
        _ => at(e.masked_with(brief(e.instance())).to_string()),
    }
}

/// The branch of a union the value was meant as: of those whose discriminator
/// and type it has, the one alone it misfits least, by its telling error.
fn meant<'a, 'v>(
    union: &ValidationError<'v>,
    context: &'a [Vec<ValidationError<'v>>],
) -> Option<&'a ValidationError<'v>> {
    let own = |e: &&ValidationError<'v>| e.instance_path() == union.instance_path();
    let misfit = |errors: &[ValidationError<'v>]| -> Option<usize> {
        let mut n = 0;
        for e in errors {
            n += match e.kind() {
                Kind::Constant { .. } => return None,
                Kind::Type { .. } if own(&e) => return None,
                Kind::AdditionalProperties { unexpected } if own(&e) => unexpected.len(),
                _ => usize::from(own(&e)),
            };
        }
        Some(n)
    };
    let mut ranked: Vec<_> = (context.iter())
        .filter_map(|errors| Some((misfit(errors)?, errors)))
        .collect();
    ranked.sort_by_key(|(n, _)| *n);
    if let [(a, _), (b, _), ..] = ranked[..]
        && a == b
    {
        return None;
    }
    let (_, errors) = ranked.first()?;
    // A misspelt field says more than the missing one it stood for.
    (errors.iter())
        .find(|e| matches!(e.kind(), Kind::AdditionalProperties { .. }))
        .or_else(|| errors.first())
}

/// Two of the fields given that no one of a union's `n` branches takes together, when each field
/// given is some branch's.
fn apart<'v>(document: &Value, union: &'v ValidationError<'_>, n: usize) -> Option<[&'v str; 2]> {
    let given = union.instance().as_object()?;
    let branches: Vec<_> = (0..n)
        .filter_map(|i| {
            let schema = document.pointer(&format!("{}/{i}", union.schema_path()))?;
            resolved(document, schema)?.get("properties")?.as_object()
        })
        .collect();
    let known = |key: &String| branches.iter().any(|b| b.contains_key(key));
    if !given.keys().all(known) {
        return None;
    }
    let most =
        (branches.iter()).max_by_key(|b| given.keys().filter(|k| b.contains_key(*k)).count())?;
    let other = given.keys().find(|k| !most.contains_key(*k))?;
    let one = (given.keys())
        .find(|k| !(branches.iter()).any(|b| b.contains_key(*k) && b.contains_key(other)))?;
    Some([one, other])
}

/// `schema`, or what its references lead to.
fn resolved<'a>(document: &'a Value, mut schema: &'a Value) -> Option<&'a Value> {
    while let Some(to) = schema.get("$ref").and_then(Value::as_str) {
        schema = document.pointer(to.strip_prefix('#')?)?;
    }
    Some(schema)
}

/// Where the branches of a union keep their discriminator and the words they
/// want there, if every branch that is an object fails on it.
fn discriminators(
    document: &Value,
    union: &ValidationError<'_>,
    context: &[Vec<ValidationError<'_>>],
) -> Option<(String, Vec<String>)> {
    let mut at: Option<String> = None;
    let mut words = Vec::new();
    for errors in context {
        if errors.iter().any(|e| {
            matches!(e.kind(), Kind::Type { .. }) && e.instance_path() == union.instance_path()
        }) {
            continue;
        }
        let (path, word) = errors.iter().find_map(|e| match e.kind() {
            Kind::Constant { expected_value } => {
                Some((e.instance_path().to_string(), brief(expected_value)))
            }
            Kind::Required { property } => {
                let name = property.as_str()?;
                let word = holder(document, e)?.get("properties")?.get(name)?;
                Some((
                    format!("{}/{name}", e.instance_path()),
                    brief(word.get("const")?),
                ))
            }
            _ => None,
        })?;
        if at.get_or_insert_with(|| path.clone()) != &path {
            return None;
        }
        words.push(word);
    }
    Some((at?, words))
}

/// The schema a keyword's error comes from.
fn holder<'a>(document: &'a Value, e: &ValidationError<'_>) -> Option<&'a Value> {
    let path = e.schema_path().to_string();
    document.pointer(path.rsplit_once('/')?.0)
}

fn wrong_word(given: Option<&Value>, words: &[String], path: &str) -> String {
    let all = listed(words);
    let Some(given) = given else {
        let name = path.rsplit('/').next().unwrap_or_default();
        return format!("{name} is missing: one of {all}");
    };
    let given = brief(given);
    match nearest(&given, words.iter().map(String::as_str)) {
        Some(near) => format!("{given} is not known here: write {near}. It takes {all}"),
        None => format!("{given} is not known here: write one of {all}"),
    }
}

/// What the `n` branches of a union take, in a few words each.
fn alternatives(document: &Value, union: &ValidationError<'_>, n: usize) -> String {
    let mut said: Vec<String> = Vec::new();
    for i in 0..n {
        let schema = document.pointer(&format!("{}/{i}", union.schema_path()));
        if let Some(word) = schema.and_then(|s| takes(document, s))
            && !said.contains(&word)
        {
            said.push(word);
        }
    }
    listed(&said)
}

/// What a schema takes, in a few words; `None` if that is nothing to write.
fn takes<'a>(document: &'a Value, schema: &'a Value) -> Option<String> {
    let schema = resolved(document, schema)?;
    if let Some(word) = schema.get("const") {
        return Some(brief(word));
    }
    let kind = match schema.get("type")? {
        Value::Array(kinds) => kinds.iter().find(|k| *k != "null")?,
        kind => kind,
    };
    let count = |key: &str| schema.get(key).and_then(Value::as_u64);
    Some(match kind.as_str()? {
        "object" => {
            let fields = schema.get("properties").and_then(Value::as_object);
            match fields.and_then(|f| f.get("kind")?.get("const")) {
                Some(kind) => format!("{{ kind: {}, … }}", brief(kind)),
                None => format!("{{ {} }}", listed(&names(schema.get("properties")))),
            }
        }
        "array" => match count("minItems") {
            Some(n) if count("maxItems") == Some(n) => format!("a list of {n}"),
            _ => "a list".to_owned(),
        },
        "null" => return None,
        "integer" => "a whole number".to_owned(),
        "boolean" => "true or false".to_owned(),
        kind => format!("a {kind}"),
    })
}

fn names(fields: Option<&Value>) -> Vec<String> {
    let fields = fields.and_then(Value::as_object);
    fields.map_or(Vec::new(), |f| f.keys().cloned().collect())
}

fn listed(words: &[String]) -> String {
    let shown = words[..words.len().min(LISTED)].join(", ");
    match words.len().saturating_sub(LISTED) {
        0 => shown,
        more => format!("{shown} and {more} more"),
    }
}

/// A value in a line, its first characters if it is longer.
fn brief(value: &Value) -> String {
    let text = value.to_string();
    match text.char_indices().nth(60) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

/// The word `given` was meant as: one it begins or ends, or one a letter or two away.
fn nearest<'a>(given: &str, words: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let plain = |s: &str| s.trim_matches('"').to_lowercase().replace(['-', '_'], "");
    let given = plain(given);
    if given.len() < 2 {
        return None;
    }
    words
        .filter_map(|word| {
            let to = plain(word);
            let away = distance(&given, &to);
            let part = given.len() > 2
                && (to.starts_with(&given) || to.ends_with(&given) || given.starts_with(&to));
            let near = away <= 1 + given.len().min(to.len()) / 4;
            (part || near).then_some((away, word))
        })
        .min_by_key(|(away, _)| *away)
        .map(|(_, word)| word)
}

/// How many letters to add, drop or change to turn `a` into `b`.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let change = corner + usize::from(x != *y);
            corner = row[j + 1];
            row[j + 1] = change.min(corner + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}
