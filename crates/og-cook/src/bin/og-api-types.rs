//! Generate author/UI declarations from their authoritative inputs.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let tsrs = std::env::var_os("OG_TSRS")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::split_paths(&std::env::var_os("PATH")?)
                .map(|dir| dir.join(if cfg!(windows) { "tsrs.exe" } else { "tsrs" }))
                .find(|path| path.is_file())
        })
        .ok_or("no tsrs: run scripts/install-tools.sh or set OG_TSRS")?;
    let pack_slots =
        og_cook::cook::ui_packs::slot_declarations([&og_ui_next::pack::Layer::default_pack()]);
    let mut files = og_idl::ui_declarations(&root, &tsrs, &pack_slots)?;
    files.push(og_idl::Generated {
        path: "packages/engine/types/author-inputs.d.ts".into(),
        contents: og_cook::cook::source_schemas::declarations()?,
    });
    for path in og_idl::write(&root, &files)? {
        println!("wrote {path}");
    }
    Ok(())
}
