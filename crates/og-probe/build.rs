//! `cfg(iterate)`: this is Cargo's profile of that name, which a script sees
//! only as the directory it builds in.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(iterate)");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    // <target>/[<triple>/]<profile>/build/og-probe-<hash>/out
    if out
        .ancestors()
        .nth(3)
        .is_some_and(|p| p.ends_with("iterate"))
    {
        println!("cargo::rustc-cfg=iterate");
    }
}
