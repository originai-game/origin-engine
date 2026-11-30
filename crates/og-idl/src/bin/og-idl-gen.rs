//! Bootstrap the IDL outputs without compiling any generated Rust or host.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let api = og_idl::read(&root.join(og_idl::IDL_PATH))?;
    let files = og_idl::generate_core(&api);
    for path in og_idl::write(&root, &files)? {
        println!("wrote {path}");
    }
    Ok(())
}
