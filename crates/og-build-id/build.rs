// Pure-Rust build identity generator (exact SHA-256 parity with
// scripts/build-identity.ts, zero external crates, zero bun spawn).
// No Git, timestamps, or host paths enter the identity, so native and wasm
// builds agree.

use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::Path;

const SHARED: &[&str] = &[
    "Cargo.lock",
    "Cargo.toml",
    "crates/og-core",
    "crates/og-core-derive",
    "crates/og-blob",
    "crates/og-bundle",
    "crates/og-render-data",
    "crates/og-cook/src/cook/mod.rs",
    "crates/og-cook/src/cook/pipeline",
    "crates/og-cook/src/cook/generator",
    "crates/og-cook/src/cook/generator_value.js",
    "crates/og-generation",
    "crates/og-worldgen",
    "crates/og-cook/src/cook/source_schemas",
    "third_party/glamx",
    "third_party/nsh-jsx",
    "packages/engine/src/author.js",
    "packages/engine/src/schema.ts",
    "packages/engine/src/records.ts",
    "packages/engine/src/server-schema.ts",
    "scripts/build-identity.ts",
];

const AREAS: &[(&str, &[&str])] = &[
    ("blob", SHARED),
    (
        "texture",
        &[
            "crates/og-cook/src/cook/formats/texture",
            "crates/og-cook/src/cook/formats/ktx2_source.rs",
            "crates/og-cook/src/cook/formats/texture_array.rs",
            "crates/og-cook/src/cook/conform/texture2d",
            "crates/og-cook/src/cook/conform/mesh.rs",
            "third_party/basis-universal",
            "third_party/basis-universal-sys",
        ],
    ),
    (
        "model",
        &[
            "crates/og-shape",
            "crates/og-cook/src/cook/formats/model",
            "crates/og-cook/src/cook/conform/mesh",
        ],
    ),
    (
        "anim",
        &[
            "crates/og-anim",
            "crates/og-cook/src/cook/formats/anim",
            "crates/og-cook/src/cook/systems/rig2d.rs",
        ],
    ),
    (
        "fracture",
        &[
            "crates/og-physics-data",
            "crates/og-cook/src/cook/systems/fracture",
        ],
    ),
    (
        "audio",
        &[
            "crates/og-audio/src/synth",
            "crates/og-cook/src/cook/formats/audio.rs",
            "crates/og-cook/src/cook/formats/sfx",
        ],
    ),
    (
        "font",
        &[
            "crates/og-text",
            "crates/og-draw",
            "crates/og-ui-next",
            "crates/og-cook/src/cook/formats/font",
            "crates/og-cook/src/cook/formats/icons.rs",
            "third_party/fdsm",
            "third_party/font-rs",
            "third_party/parley",
            "third_party/parley_engine",
            "third_party/taffy",
            "third_party/tiny-skia",
        ],
    ),
    (
        "video",
        &[
            "crates/og-cook/src/cook/formats/video",
            "crates/og-cook/src/cook/systems/flipbook",
        ],
    ),
    (
        "scene",
        &[
            "crates/og-cook/src/cook/formats/scene",
            "crates/og-cook/src/cook/formats/timeline.rs",
        ],
    ),
    (
        "data",
        &[
            "crates/og-story",
            "crates/og-tilemap",
            "crates/og-cook/src/cook/systems/table",
            "crates/og-cook/src/cook/systems/strings.rs",
            "crates/og-cook/src/cook/systems/story.rs",
            "crates/og-cook/src/cook/systems/tilemap.rs",
            "crates/og-cook/src/cook/systems/behaviour.rs",
        ],
    ),
    (
        "nav",
        &["crates/og-ai", "crates/og-cook/src/cook/systems/navmesh.rs"],
    ),
    (
        "look",
        &["crates/og-cook/src/cook/systems/look", "templates/looks"],
    ),
    (
        "shader",
        &["crates/og-cook/src/cook/systems/shader_check.rs"],
    ),
    (
        "ui",
        &[
            "crates/og-ui-model",
            "crates/og-ui-next",
            "crates/og-cook/src/cook/ui_packs.rs",
            "crates/og-cook/src/cook/ui_layouts.rs",
        ],
    ),
    (
        "effect",
        &[
            "crates/og-cook/src/cook/systems/effect",
            "crates/og-cook/src/cook/systems/vfx2d",
            "crates/og-cook/src/cook/systems/flipbook",
        ],
    ),
    (
        "lighting",
        &[
            "crates/og-bake",
            "crates/og-cook/src/cook/systems/environment.rs",
        ],
    ),
    ("terrain", &["crates/og-cook/src/cook/systems/terrain"]),
    ("hlod", &["crates/og-cook/src/cook/systems/hlod"]),
];

const EXCLUDED_ENGINE_FILES: &[&str] = &[
    "packages/engine/src/build-identity.ts",
    "packages/engine/src/node/gallery.ts",
    "packages/engine/src/node/probe-capture.ts",
    "packages/engine/src/node/ui-run.ts",
    "packages/engine/src/node/ui-check.ts",
];

fn has_tracked_ext(path: &str) -> bool {
    let Some((_, ext)) = path.rsplit_once('.') else {
        return false;
    };
    matches!(
        ext,
        "rs" | "toml"
            | "lock"
            | "wgsl"
            | "ts"
            | "tsx"
            | "js"
            | "json"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
            | "cxx"
            | "inc"
            | "inl"
            | "css"
            | "glsl"
            | "html"
    )
}

fn walk(root: &Path, dir: &str, out: &mut Vec<String>) {
    let full = root.join(dir);
    let entries = fs::read_dir(&full)
        .unwrap_or_else(|e| panic!("og-build-id: cannot read {}: {e}", full.display()));
    for entry in entries {
        let entry = entry.expect("og-build-id: read_dir entry");
        let ft = entry.file_type().expect("og-build-id: file_type");
        if ft.is_symlink() {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if matches!(
            name,
            "target"
                | "node_modules"
                | ".git"
                | ".og"
                | "cooked"
                | "og-out"
                | "installs"
                | "references"
        ) {
            continue;
        }
        if dir == "crates" && matches!(name, "og-tests" | "og-tests-web") {
            continue;
        }
        if dir == "packages/engine/src/node" && matches!(name, "gallery-sheets" | "ui-check") {
            continue;
        }
        let rel = format!("{dir}/{name}");
        if ft.is_dir() {
            walk(root, &rel, out);
        } else if has_tracked_ext(&rel)
            && !rel.ends_with("og-assets.json")
            && !EXCLUDED_ENGINE_FILES.contains(&rel.as_str())
        {
            out.push(rel);
        }
    }
}

fn resolve_rel(owner: &str, rel_target: &str) -> String {
    let mut parts: Vec<&str> = match owner.rsplit_once('/') {
        Some((parent, _)) => parent.split('/').filter(|s| !s.is_empty()).collect(),
        None => Vec::new(),
    };
    for seg in rel_target.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn scan_includes(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut results = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let matched = if bytes[i..].starts_with(b"include_str!(") {
            Some(b"include_str!(".len())
        } else if bytes[i..].starts_with(b"include_bytes!(") {
            Some(b"include_bytes!(".len())
        } else {
            None
        };
        if let Some(len) = matched {
            let mut j = i + len;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'"' {
                j += 1;
                let start = j;
                while j < bytes.len() && bytes[j] != b'"' {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'"' {
                    let lit = &text[start..j];
                    j += 1;
                    while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if j < bytes.len() && bytes[j] == b')' {
                        results.push(lit.to_string());
                        i = j + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    results
}

fn matches_input(path: &str, input: &str) -> bool {
    if path == input {
        return true;
    }
    if path.starts_with(input) {
        let rest = &path[input.len()..];
        if rest.starts_with('/') || rest == ".rs" {
            return true;
        }
    }
    false
}

fn digest(root: &Path, paths: &[String]) -> String {
    let mut sha = Sha256::new();
    for path in paths {
        let bytes = fs::read(root.join(path))
            .unwrap_or_else(|e| panic!("og-build-id: cannot read {path}: {e}"));
        sha.update(path.as_bytes());
        sha.update(b"\0");
        sha.update(bytes.len().to_string().as_bytes());
        sha.update(b"\0");
        sha.update(&bytes);
    }
    sha.finish_hex()
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let root_str = root.to_str().expect("UTF-8 root path");

    let mut sources: Vec<String> = vec![
        "Cargo.lock".into(),
        "Cargo.toml".into(),
        "rust-toolchain.toml".into(),
        "scripts/build-identity.ts".into(),
    ];
    walk(root, "crates", &mut sources);
    walk(root, "third_party", &mut sources);
    walk(root, "packages/engine/src", &mut sources);
    walk(root, "packages/engine/shell", &mut sources);

    let mut embedded: Vec<(String, String)> = Vec::new();
    for owner in &sources {
        if owner.starts_with("crates/") && owner.ends_with(".rs") {
            let text = fs::read_to_string(root.join(owner))
                .unwrap_or_else(|e| panic!("og-build-id: cannot read {owner}: {e}"));
            for target in scan_includes(&text) {
                embedded.push((owner.clone(), resolve_rel(owner, &target)));
            }
        }
    }

    let mut file_set = BTreeSet::new();
    for s in &sources {
        file_set.insert(s.clone());
    }
    for (_, path) in &embedded {
        file_set.insert(path.clone());
    }
    let files: Vec<String> = file_set.into_iter().collect();

    println!("cargo:rerun-if-changed={root_str}/crates");
    println!("cargo:rerun-if-changed={root_str}/third_party");
    println!("cargo:rerun-if-changed={root_str}/templates/looks");
    println!("cargo:rerun-if-changed={root_str}/packages/engine/src");
    println!("cargo:rerun-if-changed={root_str}/packages/engine/shell");
    println!("cargo:rerun-if-changed={root_str}/rust-toolchain.toml");
    println!("cargo:rerun-if-changed={root_str}/Cargo.lock");
    println!("cargo:rerun-if-changed={root_str}/Cargo.toml");
    println!("cargo:rerun-if-changed={root_str}/scripts/build-identity.ts");
    for (_, path) in &embedded {
        println!("cargo:rerun-if-changed={root_str}/{path}");
    }

    let identity = digest(root, &files);
    println!("cargo:rustc-env=OG_BUILD_ID={identity}");

    let module = root.join("packages/engine/src/build-identity.ts");
    let ts_source = format!(
        "// Generated by scripts/build-identity.ts during Cargo builds.\nexport const ENGINE_BUILD = \"{identity}\";\n"
    );
    if fs::read_to_string(&module).ok().as_deref() != Some(ts_source.as_str()) {
        fs::write(&module, &ts_source).expect("og-build-id: write build-identity.ts");
    }

    let owned: Vec<&str> = AREAS
        .iter()
        .flat_map(|(_, inputs)| inputs.iter().copied())
        .collect();
    let common_cook: HashSet<&str> = files
        .iter()
        .map(String::as_str)
        .filter(|path| {
            path.starts_with("crates/og-cook/src/")
                && !owned.iter().any(|input| matches_input(path, input))
        })
        .collect();

    for (area, inputs) in AREAS {
        let mut paths = BTreeSet::new();
        for path in &files {
            if common_cook.contains(path.as_str())
                || path.starts_with("crates/og-shape-formats/")
                || SHARED.iter().any(|input| matches_input(path, input))
                || inputs.iter().any(|input| matches_input(path, input))
            {
                paths.insert(path.clone());
            }
        }
        for (owner, target) in &embedded {
            if paths.contains(owner) {
                paths.insert(target.clone());
            }
        }
        let sorted: Vec<String> = paths.into_iter().collect();
        let hash = digest(root, &sorted);
        println!(
            "cargo:rustc-env=OG_BUILD_{}={}",
            area.to_ascii_uppercase(),
            &hash[..16]
        );
    }
}

// Minimal self-contained FIPS 180-4 SHA-256 (zero external build-dependencies).
struct Sha256 {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_bits: u64,
}

impl Sha256 {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0; 64],
            buf_len: 0,
            total_bits: 0,
        }
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_bits = self.total_bits.wrapping_add((data.len() as u64) * 8);
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            if data.len() < need {
                self.buf[self.buf_len..self.buf_len + data.len()].copy_from_slice(data);
                self.buf_len += data.len();
                return;
            }
            self.buf[self.buf_len..64].copy_from_slice(&data[..need]);
            let block = self.buf;
            self.compress(&block);
            self.buf_len = 0;
            data = &data[need..];
        }
        while data.len() >= 64 {
            let block: [u8; 64] = data[..64].try_into().unwrap();
            self.compress(&block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(block[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(Self::K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (s, v) in self.state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }

    fn finish_hex(mut self) -> String {
        let bits = self.total_bits;
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            self.buf[self.buf_len..64].fill(0);
            let block = self.buf;
            self.compress(&block);
            self.buf_len = 0;
        }
        self.buf[self.buf_len..56].fill(0);
        self.buf[56..64].copy_from_slice(&bits.to_be_bytes());
        let block = self.buf;
        self.compress(&block);
        let mut out = String::with_capacity(64);
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for word in self.state {
            for b in word.to_be_bytes() {
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 0xf) as usize] as char);
            }
        }
        out
    }
}
