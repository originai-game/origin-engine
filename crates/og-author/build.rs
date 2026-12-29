//! Minimal IDL type schema subset (`og_idl::author_type_schema`) for
//! `source_schemas::desc`, read from `crates/og-api/api/` at build time.

const ROOTS: &[&str] = &[
    "TerrainDesc",
    "TerrainGround",
    "TerrainSoftDesc",
    "TerrainTrackLook",
    "BufferGeometryDesc",
    "BoxGeometryDesc",
    "PlaneGeometryDesc",
    "SphereGeometryDesc",
    "CylinderGeometryDesc",
    "ConeGeometryDesc",
    "CapsuleGeometryDesc",
    "TorusGeometryDesc",
    "RingGeometryDesc",
    "CircleGeometryDesc",
    "TubeGeometryDesc",
    "ShapeGeometryDesc",
    "ExtrudeGeometryDesc",
    "LatheGeometryDesc",
    "PolyhedronGeometryDesc",
    "RockGeometryDesc",
    "SolidGeometryDesc",
    "SweepGeometryDesc",
    "CsgGeometryDesc",
    "MergeGeometriesDesc",
    "PlaceBand",
    "PlaceExclusion",
    "PlaceLayer",
    "CurveDesc",
    "MirrorAxis",
    "SplineAlongDesc",
    "BuildingDesc",
    "CorridorSection",
    "CreatureDesc",
    "PropDesc",
    "PlaceEdit",
    "SuccessionSpecies",
    "SuccessionDisturbance",
    "SurfaceDesc",
];

fn main() {
    let idl = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../og-api/api");
    println!("cargo:rerun-if-changed={}", idl.display());
    let api = og_idl::read(&idl).unwrap_or_else(|e| panic!("the IDL: {e}"));
    let out =
        std::path::Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("api.schema.json");
    std::fs::write(out, og_idl::author_type_schema(&api, ROOTS))
        .expect("write the IDL author type schema");
}
