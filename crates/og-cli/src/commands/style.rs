//! Checked theme/pack declarations, addressed by canonical content IDs.
use std::path::Path;
use std::process::ExitCode;

mod review;

const USAGE: &str = "usage: og style init <name> [project] [--from <theme>] [--parts]\n       og style review [project] [--styles a,b] [--only TEXT] [--sizes 1280x720,720x1280] [--no-art] [--schemes dark,light] [--out DIR]\n       og style validate <content-id> [project]\n       og style inspect <builtin-id|default> --json\n       og style check-project [project] [art-contract options]\n       og style add <directory> [project]\n       og style list [project] [--json]";

pub fn run(args: &[&str]) -> ExitCode {
    let result = match args {
        ["init", rest @ ..] => init(rest),
        ["review", rest @ ..] => return review::run(rest),
        ["validate", rest @ ..] => validate(rest),
        ["inspect", id, "--json"] => inspect(id),
        ["check-project", rest @ ..] => return crate::style_check::run(rest),
        ["add", rest @ ..] => return crate::ui::extensions::add(rest, "style"),
        ["list", rest @ ..] => return crate::ui::extensions::list(rest, Some("style")),
        ["--help"] | ["help"] => {
            println!("{USAGE}");
            Ok(())
        }
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("og style: {e}");
            ExitCode::FAILURE
        }
    }
}

fn init(args: &[&str]) -> Result<(), String> {
    let mut words = Vec::new();
    let mut from = "candy";
    let mut parts = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match *a {
            "--from" => from = it.next().ok_or("--from takes a theme name")?,
            "--parts" => parts = true,
            a if a.starts_with('-') => return Err(format!("unknown option `{a}`\n{USAGE}")),
            a => words.push(a),
        }
    }
    let [name, rest @ ..] = words.as_slice() else {
        return Err(USAGE.into());
    };
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        || rest.len() > 1
    {
        return Err("a style name is letters, digits, `-` and `_`".into());
    }
    let root = Path::new(rest.first().copied().unwrap_or("."));
    if !root.join("og-project.json").is_file() {
        return Err("no og-project.json".into());
    }
    og_cook::cook::ui_themes::builtin_recipe(from)
        .ok_or_else(|| format!("no engine theme `{from}`"))?;
    let target = root.join("content/styles").join(format!("{name}.ts"));
    if target.exists() {
        return Err(format!("{}: exists", target.display()));
    }
    let parent = serde_json::to_string(&format!("@themes/{from}")).unwrap();
    let images = if parts {
        let lines = write_parts(root, name, from)?;
        format!(
            ",\n  // The parts, drawn from {from}'s: replace an image by a generated one of the same name and\n  // size (its brief kind) and the slice stays; og style validate checks the sizes.\n  pack: {{ images: {{\n{}\n  }} }}",
            lines.join(",\n")
        )
    } else {
        String::new()
    };
    std::fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
        .map_err(|e| format!("{}: {e}", target.display()))?;
    write!(file, "import {{ file{} }} from '@origingame/engine/author';\nexport default file.theme({{\n  extends: {parent}{images}\n}});\n", if parts { ", ref" } else { "" }).map_err(|e| e.to_string())?;
    println!(
        "og style: wrote {}{}; set og-project.json's ui to {{\"pack\": {{\"$ogRef\": \"base/styles/{name}\"}}}}, then og style review",
        target.display(),
        if parts {
            format!(" and its parts under assets/ui/parts/{name}/")
        } else {
            String::new()
        }
    );
    Ok(())
}

/// The art-brief kind a drawn part is (templates/tools/ui-parts.ts's
/// `brief`): a button's states, a cursor or a thumb, or a frame.
fn brief(part: &str) -> &'static str {
    if part.starts_with("button") {
        "styleButton"
    } else if part == "cursor" || part == "thumb" {
        "ornament"
    } else {
        "styleFrame"
    }
}

/// Copies the drawn nine-slice parts of theme `from` (its pinned
/// `@styles/shared/ui/<theme>/` images; the material generator's art stays
/// procedural and follows the new recipe's colours) into the project as `assets/ui/parts/<name>/<part>.png`
/// with a texture declaration each (`content/ui/parts/<name>/<part>.ts`), as
/// the shell's key art is declared. Answers each part's `images` entry.
fn write_parts(root: &Path, name: &str, from: &str) -> Result<Vec<String>, String> {
    let style = og_cook::cook::ui_packs::builtin(
        &format!("@themes/{from}"),
        &std::env::temp_dir().join("og-ui-art"),
    )?;
    let styles = og_cook::cook::look::styles_dir().ok_or("the engine's styles were not found")?;
    let (assets, content) = (
        root.join("assets/ui/parts").join(name),
        root.join("content/ui/parts").join(name),
    );
    for d in [&assets, &content] {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let mut lines = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (part, image) in style.layer.images.iter().flat_map(|m| m.iter()) {
        if !seen.insert(part.clone()) {
            continue;
        }
        let Some(rel) = image.src.strip_prefix("@styles/shared/ui/") else {
            continue;
        };
        let bytes = std::fs::read(styles.join("shared/ui").join(rel))
            .map_err(|e| format!("{part}: {}: {e}", image.src))?;
        let (w, h) = {
            use image::GenericImageView;
            image::load_from_memory(&bytes)
                .map_err(|e| format!("{part}: {e}"))?
                .dimensions()
        };
        std::fs::write(assets.join(format!("{part}.png")), &bytes).map_err(|e| e.to_string())?;
        std::fs::write(
            content.join(format!("{part}.ts")),
            format!("import {{ file }} from '@origingame/engine/author';\nexport default file.import({{ kind: \"texture\", source: \"assets/ui/parts/{name}/{part}.png\" }});\n"),
        )
        .map_err(|e| e.to_string())?;
        let list = |v: [f32; 4]| format!("[{}]", v.map(|n| n.to_string()).join(", "));
        let mut fields = vec![
            format!("src: ref(\"base/ui/parts/{name}/{part}\")"),
            format!("size: [{w}, {h}]"),
            format!("brief: \"{}\"", brief(part)),
            format!("slice: {}", list(image.slice)),
        ];
        fields.extend(image.width.map(|v| format!("width: {}", list(v))));
        if !image.fill {
            fields.push("fill: false".into());
        }
        if image.tile {
            fields.push("repeat: \"tile\"".into());
        }
        if image.tint {
            fields.push("tint: true".into());
        }
        lines.push(format!("    \"{part}\": {{ {} }}", fields.join(", ")));
    }
    if lines.is_empty() {
        for d in [&assets, &content] {
            let _ = std::fs::remove_dir(d);
        }
        return Err(format!(
            "{from} draws no parts of its own: its frames are its material's, drawn from the recipe (pick a material, or extend a theme with parts)"
        ));
    }
    Ok(lines)
}

/// Each image of `layer` that declares its size, against its file: an
/// image put in a part's place keeps the size its slice is measured in.
fn sizes(root: &Path, layer: &og_ui_next::pack::Layer) -> Vec<String> {
    let mut problems = Vec::new();
    let styles = og_cook::cook::look::styles_dir();
    for (part, image) in layer.images.iter().flat_map(|m| m.iter()) {
        let Some([w, h]) = image.size else { continue };
        let file = match image.src.strip_prefix("@styles/") {
            Some(rel) => styles.map(|d| d.join(rel)),
            // A content ID: its declaration's source.
            None => std::fs::read_to_string(
                root.join("content")
                    .join(image.src.strip_prefix("base/").unwrap_or(&image.src))
                    .with_extension("ts"),
            )
            .ok()
            .and_then(|t| Some(root.join(t.split("source").nth(1)?.split('"').nth(1)?))),
        };
        let Some(file) = file else { continue };
        match image::image_dimensions(&file) {
            Ok((fw, fh)) if (fw, fh) != (w, h) => problems.push(format!(
                "images.{part}: {} is {fw}x{fh}; the part is {w}x{h}, its slice measured on that: draw it at {w}x{h}",
                file.display()
            )),
            Ok(_) => {}
            Err(e) => problems.push(format!("images.{part}: {}: {e}", file.display())),
        }
    }
    problems.sort();
    problems.dedup();
    problems
}

fn validate(args: &[&str]) -> Result<(), String> {
    use og_ui_next::pack::{Layer, grounds_without_ink};
    let [id, rest @ ..] = args else {
        return Err(USAGE.into());
    };
    if rest.len() > 1 {
        return Err(USAGE.into());
    }
    let root = Path::new(rest.first().copied().unwrap_or("."));
    let styles = og_cook::cook::ui_packs::project_styles(root)?;
    let style = styles
        .get(*id)
        .ok_or_else(|| format!("{id}: no checked theme/pack declaration"))?;
    // The theme compiler solves its own inks. Standalone packs can instead
    // paint a new ground without the text ink that belongs on it.
    let mut problems = sizes(root, &style.layer);
    if style.theme.is_none() {
        problems.extend(grounds_without_ink(&[Layer::default_pack()], &style.layer));
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    println!("og style: {id} is valid");
    Ok(())
}

/// Built-in native tables for release tooling; never evaluate author TS in Bun.
fn inspect(id: &str) -> Result<(), String> {
    use og_ui_next::pack::{Layer, Pack, Scheme};
    let mut layers = vec![Layer::default_pack()];
    if id != "default" {
        layers.push(
            og_cook::cook::ui_packs::builtin(id, &std::env::temp_dir().join("og-ui-art"))?.layer,
        );
    }
    let pack = Pack::new(&layers);
    let light: serde_json::Value =
        serde_json::from_str(&pack.theme_json(Scheme::Light)).map_err(|e| e.to_string())?;
    let dark: serde_json::Value =
        serde_json::from_str(&pack.theme_json(Scheme::Dark)).map_err(|e| e.to_string())?;
    println!(
        "{}",
        serde_json::json!({"light":light,"dark":dark,"fonts":pack.fonts,"variants":pack.variants()})
    );
    Ok(())
}
