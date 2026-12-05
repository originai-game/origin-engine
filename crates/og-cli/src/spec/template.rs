//! The project template's AGENTS.md is guidance the platform mounts into
//! every game (AGENTS.md §Ownership): every `og …` command, `--flag`,
//! `og add` kind and `--kind` value it names is one this `og` takes.

use super::{CommandSpec, Scope, commands};

const TEMPLATE: &str = include_str!("../../../../packages/create/template/AGENTS.md");

/// Each backticked span with its 1-based line.
fn spans(text: &str) -> Vec<(usize, &str)> {
    let mut line = 1;
    let mut out = Vec::new();
    for (i, part) in text.split('`').enumerate() {
        if i % 2 == 1 {
            out.push((line, part));
        }
        line += part.matches('\n').count();
    }
    out
}

fn has_field(spec: &CommandSpec, name: &str) -> bool {
    spec.fields().iter().any(|(field, _, _)| *field == name)
}

#[test]
fn template_agents_md_names_only_commands_og_takes() {
    let specs: Vec<CommandSpec> = commands()
        .into_iter()
        .filter(|s| s.scope != Scope::EngineRepo)
        .collect();
    let group = |p: &str| {
        specs
            .iter()
            .filter(|s| s.path == p || s.path.starts_with(&format!("{p} ")))
            .collect::<Vec<_>>()
    };
    let kinds = crate::api_lookup::KINDS;
    let mut add_kinds: Vec<&str> = specs
        .iter()
        .filter_map(|s| s.path.strip_prefix("add "))
        .collect();
    add_kinds.sort_unstable();
    let mut failures = Vec::new();
    for (line, span) in spans(TEMPLATE) {
        let at = format!("packages/create/template/AGENTS.md:{line}: `{span}`");
        let tokens: Vec<&str> = span.split_whitespace().collect();
        if tokens.first() == Some(&"og") {
            let words: Vec<&str> = tokens[1..]
                .iter()
                .take_while(|t| !t.starts_with('-') && !t.starts_with('<'))
                .copied()
                .collect();
            // The longest leading words that name a command or a group of them;
            // what follows is a positional argument.
            let mut n = words.len();
            while n > 0 && group(&words[..n].join(" ")).is_empty() {
                n -= 1;
            }
            let path = words[..n].join(" ");
            let members = group(&path);
            let exact = members.iter().find(|s| s.path == path);
            if !words.is_empty() && n == 0 {
                failures.push(format!("{at}: `og {}` is no command", words[0]));
                continue;
            }
            if exact.is_none() && n < words.len() {
                failures.push(format!("{at}: `og {path}` has no `{}`", words[n]));
            }
            for (i, token) in tokens.iter().enumerate() {
                let Some(flag) = token.strip_prefix("--") else {
                    continue;
                };
                let flag = flag.split('=').next().unwrap();
                let known = flag == "help"
                    || match exact {
                        Some(spec) => has_field(spec, flag),
                        None => members.iter().any(|s| has_field(s, flag)),
                    };
                if !known {
                    failures.push(format!("{at}: `og {path}` takes no --{flag}"));
                }
                if flag == "kind"
                    && let Some(value) = tokens.get(i + 1).filter(|v| !v.starts_with('<'))
                    && !kinds.contains(value)
                {
                    failures.push(format!("{at}: --kind {value} is not one of {kinds:?}"));
                }
            }
        } else if let Some(flag) = span.strip_prefix("--") {
            let flag = flag.split([' ', '=']).next().unwrap();
            if !specs.iter().any(|s| has_field(s, flag)) {
                failures.push(format!("{at}: no command takes --{flag}"));
            }
        }
    }
    // Lists of values: `--kind` kinds and the whole set of `og add` kinds.
    for (i, text) in TEMPLATE.lines().enumerate() {
        let at = format!("packages/create/template/AGENTS.md:{}", i + 1);
        let words: Vec<&str> = spans(text)
            .into_iter()
            .map(|(_, s)| s)
            .filter(|s| !s.contains(' '))
            .collect();
        if text.contains("--kind") && text.contains("kinds") {
            for w in words.iter().filter(|w| !kinds.contains(w)) {
                failures.push(format!("{at}: `{w}` is no --kind"));
            }
        }
        if text.contains("Add kinds are") {
            let mut listed = words.clone();
            listed.sort_unstable();
            if listed != add_kinds {
                failures.push(format!(
                    "{at}: lists og add kinds {listed:?}; og takes {add_kinds:?}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
