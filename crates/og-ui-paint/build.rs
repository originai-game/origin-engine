//! Where the WGSL the paint pass compiles is: og-render-data's build step
//! strips og-render's `shaders/` into its own output (its build.rs), and
//! the `wgsl!` macro (src/lib.rs) includes the files from there.

fn main() {
    let out = std::env::var("DEP_OG_RENDER_SHADERS_OUT").expect("og-render-data's build.rs");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=DEP_OG_RENDER_SHADERS_OUT");
    println!("cargo:rustc-env=OG_RENDER_SHADERS={out}");
}
