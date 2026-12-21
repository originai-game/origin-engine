//! Compiles the accessors (`src/shim.c`) against MuJoCo's vendored headers
//! (third_party/mujoco); the library itself is opened at run time.

fn main() {
    let include =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/mujoco/include");
    println!("cargo:rerun-if-changed=src/shim.c");
    println!("cargo:rerun-if-changed={}", include.display());
    // The web build has no MuJoCo yet (og_mujoco::open refuses there).
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        return;
    }
    cc::Build::new()
        .file("src/shim.c")
        .include(&include)
        .warnings(true)
        .compile("og_mujoco_shim");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-link-lib=dylib=dl");
    }
}
