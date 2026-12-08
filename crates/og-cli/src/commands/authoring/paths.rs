//! Project-relative content path resolution, reference-rewriting move, and
//! reference-checked removal. Works inside an explicit [`Plan`] with no global CWD.

use og_author::source_transaction::{self as transaction, Plan};
use og_cook::cook::{source_index, source_project, ts_refs};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

pub(crate) fn content_file(project: &source_project::Project, id: &str) -> Result<String, String> {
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

pub(crate) fn typescript(root: &Path) -> Result<Vec<String>, String> {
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

pub(crate) fn relative(from: &Path, to: &Path) -> String {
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

pub(crate) fn owner<'p, 'f>(
    project: &'p source_project::Project,
    file: &'f str,
) -> (&'p str, &'f str) {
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

/// Stage a move of an asset path or content ID into `plan`, rewriting static TS references.
pub(crate) fn stage_move(
    root: &Path,
    project: &source_project::Project,
    plan: &mut Plan,
    from: &str,
    to: &str,
) -> Result<(Vec<String>, Vec<String>), String> {
    if from == to {
        return Err("source and destination are the same".into());
    }
    let index = source_index::Index::open(root, project).map_err(|e| e.to_string())?;
    let (from_module, from_local) = owner(project, from);
    let (to_module, to_local) = owner(project, to);
    let raw = from_local.starts_with("assets/");
    let (old, new) = if raw {
        if !to_local.starts_with("assets/") || from_module != to_module {
            return Err(
                "raw asset destinations must stay under their source module's assets/".into(),
            );
        }
        (from.to_string(), to.to_string())
    } else {
        let entry = index
            .entries
            .get(from)
            .ok_or("unknown content ID; raw asset paths start with assets/")?;
        (entry.file.clone(), content_file(project, to)?)
    };
    let bytes = match plan.get(&old) {
        Some(c) => c.after.clone(),
        None => transaction::read(root, &old)?,
    }
    .ok_or("source does not exist")?;
    let dest_exists = match plan.get(&new) {
        Some(c) => c.after.is_some(),
        None => transaction::read(root, &new)?.is_some(),
    };
    if dest_exists {
        return Err(format!("{new}: exists"));
    }
    transaction::put(plan, root, &old, None, true)?;
    transaction::put(plan, root, &new, Some(bytes), false)?;

    let mut wired = Vec::new();
    let mut ts_files: BTreeSet<String> = typescript(root)?.into_iter().collect();
    for (file, change) in plan.iter() {
        if (file.ends_with(".ts") || file.ends_with(".tsx")) && change.after.is_some() {
            ts_files.insert(file.clone());
        }
    }
    for file in ts_files {
        let source_file = if file == new { &old } else { &file };
        let text = if file == new {
            match plan.get(&new).and_then(|c| c.after.as_ref()) {
                Some(b) => String::from_utf8(b.clone()).map_err(|e| format!("{new}: {e}"))?,
                None => continue,
            }
        } else if file == old {
            continue;
        } else {
            match transaction::text(plan, root, &file) {
                Ok(t) => t,
                Err(_) => continue,
            }
        };
        let refs = ts_refs::parse(Path::new(source_file), &text)?;
        let destination = &file;
        let mut replacements = Vec::new();
        for literal in refs.literals {
            let same_module = owner(project, source_file).0 == from_module;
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
                    &Path::new(source_file)
                        .parent()
                        .unwrap_or(Path::new(""))
                        .join(&literal.value),
                );
                if let Some(resolved) = resolved {
                    let matched = resolved == Path::new(&old)
                        || PathBuf::from(format!("{}.ts", resolved.display())) == Path::new(&old);
                    if matched || *source_file == old {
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
        transaction::put(plan, root, destination, Some(text.into_bytes()), true)?;
        wired.push(destination.clone());
    }
    Ok((vec![from.to_string(), to.to_string()], wired))
}

pub(crate) struct StagedRemoval {
    pub ids: BTreeSet<String>,
    pub referenced_by: BTreeSet<String>,
    pub blocked_in_use: bool,
}

/// Stage removal of content IDs, project-owned paths, or installed extensions into `plan`.
pub(crate) fn stage_remove(
    root: &Path,
    project: &source_project::Project,
    plan: &mut Plan,
    targets: &[String],
    force: bool,
) -> Result<StagedRemoval, String> {
    if targets.is_empty() {
        return Err("remove requires at least one target".into());
    }
    let index = source_index::Index::open(root, project).map_err(|e| e.to_string())?;
    let mut paths = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for name in targets {
        if let Some(entry) = index.entries.get(name) {
            paths.insert(entry.file.clone());
            ids.insert(name.clone());
        } else if name.trim_end_matches('/') == "server"
            || [
                "src/", "server/", "content/", "assets/", "sources/", "tests/", "lib/",
            ]
            .iter()
            .any(|p| owner(project, name).1.starts_with(p))
        {
            let name = name.strip_suffix('/').unwrap_or(name);
            let path = transaction::editable_path(root, name)?;
            let meta = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
            if meta.is_dir() {
                paths.extend(transaction::remove_tree(plan, root, name)?);
            } else {
                paths.insert(name.to_owned());
            }
        } else {
            let extension = crate::ui::extensions::discover(root)?
                .into_iter()
                .find(|e| e.installed && e.manifest.name == *name)
                .ok_or("unknown content ID, project-owned path or installed extension")?;
            let family = match extension.manifest.kind.as_str() {
                "materials" => "materials",
                "font" => "fonts",
                _ => "vfx",
            };
            let mut roots = vec![
                extension.directory,
                root.join(format!("content/{family}/{name}")),
            ];
            if extension.manifest.kind == "materials" {
                roots.push(root.join(format!("sources/{family}/{name}")));
            }
            for directory in roots {
                let directory = directory
                    .strip_prefix(root)
                    .map_err(|e| e.to_string())?
                    .to_string_lossy()
                    .replace('\\', "/");
                paths.extend(transaction::remove_tree(plan, root, &directory)?);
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
    for file in typescript(root)? {
        if paths.contains(&file) {
            continue;
        }
        let text = match transaction::text(plan, root, &file) {
            Ok(t) => t,
            Err(_) => continue,
        };
        let refs = ts_refs::parse(Path::new(&file), &text)?;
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
                    let (module, local) = owner(project, p);
                    module == owner(project, &file).0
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
    if !referenced_by.is_empty() && !force {
        return Ok(StagedRemoval {
            ids,
            referenced_by,
            blocked_in_use: true,
        });
    }
    for path in &paths {
        transaction::put(plan, root, path, None, true)?;
    }
    Ok(StagedRemoval {
        ids,
        referenced_by,
        blocked_in_use: false,
    })
}
