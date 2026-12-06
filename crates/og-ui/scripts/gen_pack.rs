//! `cargo run -p og-ui --features design-gen --example gen-pack -- <out>`:
//! writes the default pack (`default/pack.json` and sibling `default/pack.ogp`)
//! from the design tokens.

fn main() {
    let Some(out) = std::env::args().nth(1) else {
        eprintln!("usage: gen-pack <default/pack.json>");
        std::process::exit(2);
    };
    let json = og_ui::pack::design::default_pack_json();
    std::fs::write(&out, &json).expect("write the default pack JSON");
    let input: og_ui::pack::input::PackInput =
        serde_json::from_str(&json).expect("valid generated pack JSON");
    let layer =
        og_ui::pack::Layer::from_input(input, Clone::clone).expect("valid generated pack layer");
    let blob = og_ui::pack::PackBlob::from_layer(&layer);
    let blob_path = std::path::Path::new(&out).with_extension("ogp");
    std::fs::write(&blob_path, blob.to_bytes()).expect("write the default pack binary blob");
}
