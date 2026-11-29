//! The IDL's type schema (`og_idl::type_schema`, as
//! `packages/engine/schema/api.schema.json`) for `source_schemas::desc`,
//! read from `crates/og-api/api/` at build time so it is always the IDL's
//! own, without a second `og api gen` pass.

fn main() {
    if std::env::var_os("CARGO_FEATURE_COOK").is_none() {
        return;
    }
    #[cfg(feature = "cook")]
    {
        let idl = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../og-api/api");
        println!("cargo:rerun-if-changed={}", idl.display());
        let api = og_idl::read(&idl).unwrap_or_else(|e| panic!("the IDL: {e}"));
        let out = std::path::Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR"))
            .join("api.schema.json");
        std::fs::write(out, og_idl::type_schema(&api)).expect("write the IDL type schema");
    }
}
