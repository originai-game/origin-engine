const HELP: &str = "Usage: og-flipbook PROJECT MODULE/EFFECT
Bake smoke, fire or explosion. Replaces assets/effect-textures/<id>.ogfx.
Keep that file with its effect-texture declaration and rebake after edits.";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    use og_author::{source_content, source_index, source_project};
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["--help"] || args == ["-h"] {
        println!("{HELP}");
        return Ok(());
    }
    let [project, id] = args.as_slice() else {
        return Err(HELP.into());
    };
    let root = std::path::Path::new(project);
    let project = source_project::Project::open(root)?;
    let index = source_index::Index::open(root, &project)?;
    let entry = index
        .entries
        .get(id)
        .filter(|e| e.factory == "effect-texture")
        .ok_or_else(|| format!("unknown effect-texture: {id}"))?;
    let content = source_content::Evaluator::default().evaluate(
        root,
        &project,
        entry,
        &Default::default(),
        None,
    )?;
    let path = og_cook::cook::bake_flipbook(root, id, content.data().decode_file_value()?)?;
    println!("{}", path.display());
    Ok(())
}
