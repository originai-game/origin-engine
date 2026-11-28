// Cargo glue only. Build identity policy and hashing live in TypeScript.
fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let output = std::process::Command::new("bun")
        .arg(root.join("scripts/build-identity.ts"))
        .arg(root)
        .output()
        .expect("build identities require the pinned bun toolchain");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    print!(
        "{}",
        String::from_utf8(output.stdout).expect("UTF-8 build identities")
    );
}
