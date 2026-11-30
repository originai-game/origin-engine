use super::{
    Options,
    transaction::{self, Plan},
};
use og_cook::cook::{source_index, source_project, ts_refs};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

pub(super) fn content_file(project: &source_project::Project, id: &str) -> Result<String, String> {
    let (module, stem) = id
        .split_once('/')
        .ok_or("use a canonical content ID, module/path")?;
    if stem.ends_with(".ts") || stem.contains('#') {
        return Err("content IDs have no extension or subresource suffix".into());
    }
    let module = project
        .modules
        .get(module)
        .ok_or("unknown source module; declare it in project.ts first")?;
    Ok(if module.root.is_empty() {
        format!("content/{stem}.ts")
    } else {
        format!("{}/content/{stem}.ts", module.root)
    })
}

pub(super) fn typescript(root: &Path) -> Result<Vec<String>, String> {
    source_project::files(root)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "ts" || e == "tsx"))
        .map(|p| {
            p.strip_prefix(root)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .map_err(|e| e.to_string())
        })
        .collect()
}

fn renamed(value: &str, from: &str, to: &str) -> Option<String> {
    value
        .strip_prefix(from)
        .filter(|s| s.is_empty() || s.starts_with('#'))
        .map(|s| format!("{to}{s}"))
}

fn normalize(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::Normal(p) => out.push(p),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            _ => return None,
        }
    }
    Some(out)
}

pub(super) fn relative(from: &Path, to: &Path) -> String {
    let from: Vec<_> = from.components().collect();
    let to: Vec<_> = to.components().collect();
    let same = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut parts = vec!["..".to_owned(); from.len() - same];
    parts.extend(
        to[same..]
            .iter()
            .map(|p| p.as_os_str().to_string_lossy().into_owned()),
    );
    let out = parts.join("/");
    if out.starts_with('.') {
        out
    } else {
        format!("./{out}")
    }
}

fn owner<'p, 'f>(project: &'p source_project::Project, file: &'f str) -> (&'p str, &'f str) {
    project
        .modules
        .iter()
        .filter_map(|(id, module)| {
            let local = if module.root.is_empty() {
                file
            } else {
                file.strip_prefix(&module.root)?.strip_prefix('/')?
            };
            Some((id.as_str(), local, module.root.len()))
        })
        .max_by_key(|(_, _, length)| *length)
        .map(|(id, local, _)| (id, local))
        .expect("every project has a base module")
}

pub(super) fn move_source(options: Options) -> Result<Value, String> {
    options.allow(&[])?;
    if options.unset || options.force {
        return Err("mv does not take --force or --unset".into());
    }
    let [from, to] = options.words.as_slice() else {
        return Err(
            "use og mv <assets/path|content-id> <destination> [--project DIR] [--json]".into(),
        );
    };
    if from == to {
        return Err("source and destination are the same".into());
    }
    let project = source_project::Project::open(&options.root).map_err(|e| e.to_string())?;
    let index = source_index::Index::open(&options.root, &project).map_err(|e| e.to_string())?;
    let (from_module, from_local) = owner(&project, from);
    let (to_module, to_local) = owner(&project, to);
    let raw = from_local.starts_with("assets/");
    let (old, new) = if raw {
        if !to_local.starts_with("assets/") || from_module != to_module {
            return Err(
                "raw asset destinations must stay under their source module's assets/".into(),
            );
        }
        (from.clone(), to.clone())
    } else {
        let entry = index
            .entries
            .get(from)
            .ok_or("unknown content ID; raw asset paths start with assets/")?;
        (entry.file.clone(), content_file(&project, to)?)
    };
    let bytes = transaction::read(&options.root, &old)?.ok_or("source does not exist")?;
    if transaction::read(&options.root, &new)?.is_some() {
        return Err(format!("{new}: exists"));
    }
    let mut plan = Plan::new();
    transaction::put(&mut plan, &options.root, &old, None, true)?;
    transaction::put(&mut plan, &options.root, &new, Some(bytes), false)?;
    let mut wired = Vec::new();
    for file in typescript(&options.root)? {
        let text = std::fs::read_to_string(transaction::checked(&options.root, &file)?)
            .map_err(|e| e.to_string())?;
        let refs = ts_refs::parse(Path::new(&file), &text)?;
        let destination = if file == old { &new } else { &file };
        let mut replacements = Vec::new();
        for literal in refs.literals {
            let same_module = owner(&project, &file).0 == from_module;
            let mut value = if !raw || same_module {
                renamed(&literal.value, from, to)
            } else {
                None
            };
            if raw && value.is_none() && same_module {
                value = renamed(&literal.value, from_local, to_local).or_else(|| {
                    renamed(
                        &literal.value,
                        from_local.strip_prefix("assets/").unwrap(),
                        to_local.strip_prefix("assets/").unwrap(),
                    )
                });
            }
            if value.is_none() && literal.value.starts_with('.') {
                let resolved = normalize(
                    &Path::new(&file)
                        .parent()
                        .unwrap_or(Path::new(""))
                        .join(&literal.value),
                );
                if let Some(resolved) = resolved {
                    let matched = resolved == Path::new(&old)
                        || PathBuf::from(format!("{}.ts", resolved.display())) == Path::new(&old);
                    if matched || file == old {
                        let target = if matched { Path::new(&new) } else { &resolved };
                        let mut next = relative(
                            Path::new(destination).parent().unwrap_or(Path::new("")),
                            target,
                        );
                        if matched && !literal.value.ends_with(".ts") {
                            next = next.trim_end_matches(".ts").into();
                        }
                        value = Some(next);
                    }
                }
            }
            if let Some(value) = value {
                replacements.push((
                    literal.range,
                    serde_json::to_string(&value).map_err(|e| e.to_string())?,
                ));
            }
        }
        if replacements.is_empty() {
            continue;
        }
        replacements.sort_by_key(|(r, _)| r.start);
        replacements.dedup_by(|a, b| a.0 == b.0);
        let mut text = text;
        for (range, value) in replacements.into_iter().rev() {
            text.replace_range(range, &value);
        }
        transaction::put(
            &mut plan,
            &options.root,
            destination,
            Some(text.into_bytes()),
            true,
        )?;
        wired.push(destination.clone());
    }
    let files = transaction::commit(&options.root, &plan)?;
    Ok(json!({"ok":true,"kind":"mv","ids":[from,to],"files":files,"wired":wired,"cooked":true}))
}

pub(super) fn remove(options: Options) -> Result<Value, String> {
    options.allow(&[])?;
    if options.unset {
        return Err("rm does not take --unset".into());
    }
    if options.words.is_empty() {
        return Err(
            "use og rm <content-id|project-owned-path|extension-name> [--force] [--project DIR] [--json]"
                .into(),
        );
    }
    let project = source_project::Project::open(&options.root).map_err(|e| e.to_string())?;
    let index = source_index::Index::open(&options.root, &project).map_err(|e| e.to_string())?;
    let mut paths = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut plan = Plan::new();
    for name in &options.words {
        if let Some(entry) = index.entries.get(name) {
            paths.insert(entry.file.clone());
            ids.insert(name.clone());
        } else if name.trim_end_matches('/') == "server"
            || [
                "src/", "server/", "content/", "assets/", "sources/", "tests/", "lib/",
            ]
            .iter()
            .any(|p| owner(&project, name).1.starts_with(p))
        {
            let name = name.strip_suffix('/').unwrap_or(name);
            let path = transaction::checked(&options.root, name)?;
            let meta = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
            if meta.is_dir() {
                paths.extend(transaction::remove_tree(&mut plan, &options.root, name)?);
            } else {
                paths.insert(name.to_owned());
            }
        } else {
            let extension = crate::ui::extensions::discover(&options.root)?
                .into_iter()
                .find(|e| e.installed && e.manifest.name == *name)
                .ok_or("unknown content ID, project-owned path or installed extension")?;
            let family = match extension.manifest.kind.as_str() {
                "materials" => "materials",
                "style" => "styles",
                "font" => "fonts",
                _ => "vfx",
            };
            let mut roots = vec![
                extension.directory,
                options.root.join(format!("content/{family}/{name}")),
            ];
            if extension.manifest.kind == "materials" {
                roots.push(options.root.join(format!("sources/{family}/{name}")));
            }
            for directory in roots {
                let directory = directory
                    .strip_prefix(&options.root)
                    .map_err(|e| e.to_string())?
                    .to_string_lossy()
                    .replace('\\', "/");
                paths.extend(transaction::remove_tree(
                    &mut plan,
                    &options.root,
                    &directory,
                )?);
            }
        }
    }
    for entry in index.entries.values() {
        if paths.contains(&entry.file) {
            ids.insert(entry.id.clone());
        }
    }
    if paths.is_empty() && plan.is_empty() {
        return Err("no owned files to remove".into());
    }
    let mut referenced_by = BTreeSet::new();
    for file in typescript(&options.root)? {
        if paths.contains(&file) {
            continue;
        }
        let text = std::fs::read_to_string(transaction::checked(&options.root, &file)?)
            .map_err(|e| e.to_string())?;
        let refs = ts_refs::parse(Path::new(&file), &text)?;
        // A computed loader is still a use. Conservatively refuse when its
        // known prefix can address one of these IDs (empty means any ID).
        if refs
            .computed
            .iter()
            .any(|c| ids.iter().any(|id| id.starts_with(&c.prefix)))
        {
            referenced_by.insert(file.clone());
        }
        for literal in refs.literals {
            let value = &literal.value;
            let direct = ids
                .iter()
                .chain(paths.iter())
                .any(|id| renamed(value, id, "").is_some())
                || paths.iter().any(|p| {
                    let (module, local) = owner(&project, p);
                    module == owner(&project, &file).0
                        && local.starts_with("assets/")
                        && (renamed(value, local, "").is_some()
                            || renamed(value, local.strip_prefix("assets/").unwrap(), "").is_some())
                });
            let relative_ref = value.starts_with('.')
                && normalize(
                    &Path::new(&file)
                        .parent()
                        .unwrap_or(Path::new(""))
                        .join(value),
                )
                .is_some_and(|p| {
                    paths.contains(&p.to_string_lossy().replace('\\', "/"))
                        || paths.contains(&format!("{}.ts", p.display()))
                        || paths.contains(&format!("{}.tsx", p.display()))
                });
            if direct || relative_ref {
                referenced_by.insert(file.clone());
            }
        }
    }
    if !referenced_by.is_empty() && !options.force {
        return Ok(json!({"ok":false,"code":"in_use","referencedBy":referenced_by}));
    }
    for path in &paths {
        transaction::put(&mut plan, &options.root, path, None, true)?;
    }
    if options.force {
        let result = transaction::remove(&options.root, &plan)?;
        return Ok(json!({
            "ok":true,"kind":"rm","ids":ids,"files":result.files,"wired":[],
            "cooked":result.cooked,"validated":result.validated,"diagnostics":result.diagnostics,
            "referencedBy":referenced_by
        }));
    }
    let files = transaction::commit(&options.root, &plan)?;
    Ok(json!({"ok":true,"kind":"rm","ids":ids,"files":files,"wired":[],"cooked":true}))
}
